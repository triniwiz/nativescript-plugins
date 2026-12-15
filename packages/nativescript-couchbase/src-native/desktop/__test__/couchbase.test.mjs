// node --test __test__/*.test.mjs   (COUCHBASE_NODE overrides the debug build)
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { CB, app, documents, uniqueName, withTimeout } from './load.mjs';

const { CouchBase, MutableDocument, Document, MutableDictionary, Dictionary, MutableArray, Blob, QueryBuilder, QueryMeta, QueryLogicalOperator, ConcurrencyMode, ValueIndexConfiguration, FullTextIndexConfiguration, ReplicatorConfiguration, Replicator, Result, ResultSet } = CB;

function openDb() {
  return new CouchBase(uniqueName());
}

test('database lives in the documents folder; scopes and collections', () => {
  const db = openDb();
  assert.ok(db.native.path.startsWith(documents));
  assert.equal(db.defaultCollection.name, '_default');
  assert.equal(db.defaultCollection, db.defaultCollection);
  assert.equal(db.defaultScope.name, '_default');
  assert.equal(db.defaultCollection.scope.name, '_default');

  const people = db.createCollection('people', 'app');
  assert.equal(people.name, 'people');
  assert.equal(people.scope.name, 'app');
  assert.deepEqual(people.scope.collections.map((c) => c.name), ['people']);
  assert.equal(db.getCollection('people', 'app').name, 'people');
  assert.equal(db.getCollection('nope', 'app'), null);
  assert.equal(db.getCollection('nope'), null);
  assert.equal(people.scope.getCollection('people').name, 'people');
  db.deleteCollection('people', 'app');
  assert.equal(db.getCollection('people', 'app'), null);

  const plain = db.createCollection('plain');
  assert.equal(plain.scope.name, '_default');
  assert.equal(db.getCollection('plain').name, 'plain');
  db.deleteCollection('plain');
  assert.equal(db.getCollection('plain'), null);
  db.close();
});

test('CRUD with ids, generated ids, counts and purge', () => {
  const db = openDb();
  const c = db.defaultCollection;
  const doc = new MutableDocument('one');
  doc.setString('name', 'Ada').setLong('age', 36.9).setBoolean('admin', true);
  assert.equal(doc.id, 'one');
  c.save(doc);
  assert.equal(c.count, 1);

  const read = c.getDocument('one');
  assert.ok(read instanceof Document);
  assert.ok(!(read instanceof MutableDocument));
  assert.equal(read.id, 'one');
  assert.equal(read.getString('name'), 'Ada');
  assert.equal(read.getLong('age'), 36);
  assert.equal(read.getBoolean('admin'), true);
  assert.deepEqual(read.getKeys().sort(), ['admin', 'age', 'name']);
  assert.deepEqual(read.toJSON(), { admin: true, age: 36, name: 'Ada' });
  assert.equal(c.getDocument('missing'), null);

  const generated = new MutableDocument({ a: 1 });
  assert.ok(typeof generated.id === 'string' && generated.id.length > 10);
  assert.equal(generated.id, generated.id);
  c.save(generated);
  assert.equal(c.getDocument(generated.id).getLong('a'), 1);

  const both = new MutableDocument('both', { x: 'y' });
  c.save(both);
  assert.equal(c.getDocument('both').getString('x'), 'y');

  const update = read.toMutable();
  assert.ok(update instanceof MutableDocument);
  update.setString('name', 'Grace');
  c.save(update);
  assert.equal(c.getDocument('one').getString('name'), 'Grace');
  assert.equal(read.getString('name'), 'Ada', 'the read copy is unchanged');

  assert.equal(c.delete(c.getDocument('both')), true);
  assert.equal(c.getDocument('both'), null);
  c.purge(generated.id);
  assert.equal(c.getDocument(generated.id), null);
  c.purge(c.getDocument('one'));
  assert.equal(c.count, 0);
  assert.throws(() => c.purge('one'), (e) => e.code === 'CouchbaseLite.7');
  db.close();
});

test('concurrency control', () => {
  const db = openDb();
  const c = db.defaultCollection;
  c.save(new MutableDocument('doc', { v: 1 }));
  const a = c.getDocument('doc').toMutable();
  const b = c.getDocument('doc').toMutable();
  a.setLong('v', 2);
  c.save(a, ConcurrencyMode.FailOnConflict);
  b.setLong('v', 3);
  assert.throws(() => c.save(b, ConcurrencyMode.FailOnConflict), (e) => e.code === 'CouchbaseLite.8');
  assert.equal(c.getDocument('doc').getLong('v'), 2);
  c.save(b, ConcurrencyMode.LastWriteWins);
  assert.equal(c.getDocument('doc').getLong('v'), 3);

  assert.throws(() => c.save(new MutableDocument('doc', { v: 4 }), ConcurrencyMode.FailOnConflict), (e) => e.code === 'CouchbaseLite.8');
  c.save(new MutableDocument('doc', { v: 5 }));
  assert.equal(c.getDocument('doc').getLong('v'), 5);

  a.setLong('v', 6);
  c.save(a, ConcurrencyMode.LastWriteWins);
  const again = a;
  again.setLong('v', 7);
  c.save(again, ConcurrencyMode.FailOnConflict);
  assert.equal(c.getDocument('doc').getLong('v'), 7);

  const stale = c.getDocument('doc');
  c.save(c.getDocument('doc').toMutable().setLong('v', 8));
  assert.equal(c.delete(stale, ConcurrencyMode.FailOnConflict), false);
  assert.equal(c.delete(stale, ConcurrencyMode.LastWriteWins), true);
  db.close();
});

test('nested values, numbers, nulls and type coercion', () => {
  const db = openDb();
  const c = db.defaultCollection;
  const data = {
    str: 'text',
    int: 42,
    neg: -7,
    big: 2 ** 40,
    maxSafe: Number.MAX_SAFE_INTEGER,
    dbl: 3.25,
    tiny: 1e-300,
    t: true,
    f: false,
    nil: null,
    undef: undefined,
    fn: () => 1,
    nested: { a: { b: { c: [1, { d: 'deep' }] } } },
    list: [1, 'two', 3.5, null, true, { k: 'v' }, [9]],
    empty: {},
    emptyList: [],
  };
  const doc = new MutableDocument('n', data);
  assert.equal(doc.getValue('undef'), null);
  assert.deepEqual(doc.getKeys().includes('fn'), false);
  c.save(doc);
  const r = c.getDocument('n');
  assert.equal(r.getLong('big'), 2 ** 40);
  assert.equal(r.getLong('maxSafe'), Number.MAX_SAFE_INTEGER);
  assert.equal(r.getDouble('dbl'), 3.25);
  assert.equal(r.getDouble('tiny'), 1e-300);
  assert.equal(r.getLong('neg'), -7);
  assert.equal(r.getLong('dbl'), 3);
  assert.equal(r.getFloat('dbl'), 3.25);
  assert.equal(r.getDouble('t'), 1);
  assert.equal(r.getLong('str'), 0);
  assert.equal(r.getString('int'), null);
  assert.equal(r.getString('missing'), null);
  assert.equal(r.getLong('missing'), 0);
  assert.equal(r.getBoolean('missing'), false);
  assert.equal(r.getBoolean('f'), false);
  assert.equal(r.getBoolean('int'), true);
  assert.equal(r.getBoolean('str'), true);
  assert.equal(r.getValue('nil'), null);
  assert.equal(r.getValue('undef'), null);
  assert.equal(r.getValue('missing'), null);
  assert.equal(r.getValue('toString'), null);
  assert.equal(r.getString('constructor'), null);
  assert.equal(r.getDictionary('str'), null);
  assert.equal(r.getArray('nested'), null);

  const nested = r.getDictionary('nested');
  assert.ok(nested instanceof Dictionary && !(nested instanceof MutableDictionary));
  assert.equal(nested.getDictionary('a').getDictionary('b').getArray('c').getDictionary(1).getString('d'), 'deep');
  assert.deepEqual(nested.toJSON(), data.nested);
  const list = r.getArray('list');
  assert.equal(list.count, 7);
  assert.equal(list.getInt(0), 1);
  assert.equal(list.getString(1), 'two');
  assert.equal(list.getDouble(2), 3.5);
  assert.equal(list.getValue(3), null);
  assert.equal(list.getBoolean(4), true);
  assert.equal(list.getDictionary(5).getString('k'), 'v');
  assert.equal(list.getArray(6).getInt(0), 9);
  assert.equal(list.getValue(99), null);
  assert.ok(r.getValue('nested') instanceof Dictionary);
  assert.ok(r.getValue('list') instanceof CB.Array);
  assert.deepEqual(r.toJSON().list, [1, 'two', 3.5, null, true, { k: 'v' }, [9]]);
  assert.equal(r.getDictionary('empty').isEmpty(), true);
  assert.equal(r.getDictionary('empty').count, 0);
  assert.equal(nested.isEmpty(), false);
  assert.equal(nested.contains('a'), true);
  assert.equal(nested.contains('toString'), false);

  const m = r.toMutable();
  const mnested = m.getDictionary('nested');
  assert.ok(mnested instanceof MutableDictionary);
  mnested.getDictionary('a').setString('added', 'yes');
  m.getArray('list').addString('appended').setInt(0, 100);
  assert.ok(m.getArray('list') instanceof MutableArray);
  c.save(m);
  const r2 = c.getDocument('n');
  assert.equal(r2.getDictionary('nested').getDictionary('a').getString('added'), 'yes');
  assert.equal(r2.getArray('list').getString(7), 'appended');
  assert.equal(r2.getArray('list').getInt(0), 100);
  assert.equal(r.getArray('list').count, 7, 'the read copy is unchanged');
  db.close();
});

test('mutable dictionaries and arrays', () => {
  const db = openDb();
  const c = db.defaultCollection;
  const dict = new MutableDictionary({ a: 1, when: new Date(Date.UTC(2020, 0, 2, 3, 4, 5, 6)) });
  dict.setString('s', 'x').setDouble('d', 1.5).setFloat('f', 1.1).setLong('l', 2 ** 50).setBoolean('b', 1).setDate('date', new Date(0));
  dict.setData(new Map([['m', 'map']]));
  dict.setJSON({ j: [1, 2] });
  dict.setValue('v', { deep: true });
  dict.remove('a');
  assert.equal(dict.getString('when'), '2020-01-02T03:04:05.006Z');
  assert.equal(dict.getDate('when').getTime(), Date.UTC(2020, 0, 2, 3, 4, 5, 6));
  assert.equal(dict.getFloat('f'), Math.fround(1.1));
  assert.equal(dict.getDouble('f'), Math.fround(1.1));
  assert.equal(dict.contains('a'), false);

  const arr = new MutableArray([1, 'a']);
  arr.addInt(2).addDouble(2.5).addBoolean(false).addDate(new Date(0)).addString('s').addLong(5).addFloat(0.5).addValue({ x: 1 });
  arr.insertString(0, 'first').setString(1, 'one').remove(2);
  arr.addDictionary(new MutableDictionary({ inner: 1 })).addArray(new MutableArray([7]));
  assert.throws(() => arr.setInt(100, 1), RangeError);
  assert.throws(() => arr.insertInt(100, 1), RangeError);
  assert.throws(() => arr.remove(-1), RangeError);
  assert.equal(arr.getString(0), 'first');
  assert.equal(arr.getString(1), 'one');
  assert.equal(arr.getInt(2), 2);
  assert.equal(arr.getDate(5).getTime(), 0);

  const shared = new MutableDictionary({ count: 1 });
  const doc = new MutableDocument('wrappers');
  doc.setDictionary('dict', dict).setArray('arr', arr).setDictionary('shared', shared);
  shared.setInt('count', 2);
  assert.equal(doc.getDictionary('shared').getInt('count'), 2, 'mutable wrappers are shared, as on iOS');
  c.save(doc);
  const r = c.getDocument('wrappers');
  assert.equal(r.getDictionary('dict').getString('m'), 'map');
  assert.deepEqual(r.getDictionary('dict').getArray('j').toJSON(), [1, 2]);
  assert.equal(r.getDictionary('dict').getDictionary('v').getBoolean('deep'), true);
  assert.equal(r.getDictionary('shared').getInt('count'), 2);
  assert.equal(r.getArray('arr').getDictionary(10).getInt('inner'), 1);
  assert.equal(r.getArray('arr').getArray(11).getInt(0), 7);

  const copy = new MutableDocument('copy');
  copy.setDictionary('fromImmutable', r.getDictionary('dict'));
  copy.getDictionary('fromImmutable').setString('m', 'changed');
  assert.equal(r.getDictionary('dict').getString('m'), 'map', 'immutable data is copied when set');

  arr.setData([3, 2, 1]);
  assert.deepEqual(arr.toJSON(), [3, 2, 1]);
  db.close();
});

test('dates are stored as ISO-8601 strings', () => {
  const db = openDb();
  const c = db.defaultCollection;
  const when = new Date(Date.UTC(2024, 1, 29, 12, 30, 15, 250));
  const doc = new MutableDocument('dates', { created: when, list: [when], nested: { at: when } });
  doc.setDate('updated', when);
  assert.equal(doc.getValue('updated'), '2024-02-29T12:30:15.250Z');
  c.save(doc);
  const r = c.getDocument('dates');
  assert.equal(r.getString('created'), '2024-02-29T12:30:15.250Z');
  assert.equal(r.getValue('updated'), '2024-02-29T12:30:15.250Z');
  assert.equal(r.getDictionary('nested').getDate('at').getTime(), when.getTime());
  assert.equal(r.getArray('list').getDate(0).getTime(), when.getTime());
  assert.equal(r.getDictionary('nested').getDate('missing'), null);
  assert.equal(r.toMutable().getDictionary('nested').getDate('at').getTime(), when.getTime());
  db.close();
});

test('blobs: bytes, files, nested, content, streams and copies between databases', () => {
  const db = openDb();
  const c = db.defaultCollection;
  const bytes = new TextEncoder().encode('hello blob');
  const blob = Blob.fromBytes('text/plain', bytes);
  assert.equal(blob.contentType, 'text/plain');
  assert.equal(blob.length, bytes.length);
  assert.ok(blob.digest.startsWith('sha1-'));
  assert.equal(Buffer.from(blob.content).toString(), 'hello blob');
  assert.equal(blob.properties.get('@type'), 'blob');

  const file = path.join(app, 'data.bin');
  writeFileSync(file, Buffer.alloc(200000, 7));
  const fromFile = Blob.fromFile('application/octet-stream', file);
  assert.equal(fromFile.length, 200000);
  assert.equal(fromFile.digest, null, 'a file blob is digested when saved');
  assert.equal(Blob.fromFile('application/octet-stream', '~/data.bin').length, 200000);
  assert.equal(Blob.fromFile('application/octet-stream', 'file://' + file).length, 200000);
  assert.equal(Blob.fromFile('application/octet-stream', 'res://data.bin').length, 200000);
  assert.equal(Blob.fromFile('text/plain', '/nonexistent/file.txt'), null);
  assert.equal(Blob.fromBytes('text/plain', 'not bytes'), null);

  const doc = new MutableDocument('blobs');
  doc.setBlob('text', blob).setBlob('file', fromFile).setValue('nested', { list: [blob] });
  c.save(doc);
  assert.ok(fromFile.digest.startsWith('sha1-'));
  assert.equal(doc.getBlob('text'), blob);

  const r = c.getDocument('blobs');
  const text = r.getBlob('text');
  assert.ok(text instanceof Blob);
  assert.equal(text.digest, blob.digest);
  assert.equal(text.contentType, 'text/plain');
  assert.equal(Buffer.from(text.content).toString(), 'hello blob');
  assert.ok(r.getValue('text') instanceof Blob);
  assert.equal(r.getDictionary('text'), null);
  assert.equal(Buffer.from(r.getDictionary('nested').getArray('list').getBlob(0).content).toString(), 'hello blob');
  assert.deepEqual(r.toJSON().text, { '@type': 'blob', content_type: 'text/plain', digest: blob.digest, length: bytes.length });

  const stream = r.getBlob('file').contentStream;
  let total = 0;
  for (let chunk; (chunk = stream.read(65536)) !== null; ) {
    total += chunk.byteLength;
    assert.ok(new Uint8Array(chunk).every((b) => b === 7));
  }
  stream.close();
  assert.equal(total, 200000);

  const memStream = Blob.fromBytes('text/plain', bytes).contentStream;
  assert.equal(Buffer.from(memStream.read(5)).toString(), 'hello');
  assert.equal(Buffer.from(memStream.read()).toString(), ' blob');
  assert.equal(memStream.read(), null);

  const resave = r.toMutable();
  resave.setString('touched', 'yes');
  c.save(resave);
  assert.equal(Buffer.from(c.getDocument('blobs').getBlob('text').content).toString(), 'hello blob');

  const other = openDb();
  const copy = new MutableDocument('copied');
  copy.setBlob('text', r.getBlob('text'));
  other.defaultCollection.save(copy);
  assert.equal(Buffer.from(other.defaultCollection.getDocument('copied').getBlob('text').content).toString(), 'hello blob');
  other.close();
  db.close();
});

function seed(c, n = 20) {
  for (let i = 0; i < n; i++) {
    c.save(new MutableDocument(`p${String(i).padStart(2, '0')}`, { name: `person ${i}`, age: 20 + i, group: i % 3, tags: i % 2 ? ['odd'] : ['even'], address: { city: i < 10 ? 'Lagos' : 'Accra' }, born: new Date(Date.UTC(1990 + i, 0, 1)) }));
  }
}

test('QueryBuilder: select, where, order, group, limit, offset', () => {
  const db = openDb();
  const c = db.createCollection('people', 'app');
  seed(c);

  const all = new QueryBuilder().setFrom(c).build().execute();
  assert.ok(all instanceof ResultSet);
  const rows = all.allResults();
  assert.equal(rows.length, 20);
  assert.ok(rows[0] instanceof Result);
  assert.deepEqual(rows[0].getKeys(), ['people', 'id']);
  assert.equal(rows[0].count, 2);
  assert.ok(rows[0].getString('id').startsWith('p'));
  assert.equal(rows[0].getString(1), rows[0].getString('id'));
  assert.equal(rows[0].getDictionary('people').getString('name').startsWith('person'), true);
  assert.equal(rows[0].getDictionary(0).getDictionary('address').getString('city').length > 0, true);
  assert.equal(all.allResults(), rows, 'allResults is cached');

  const q = new QueryBuilder()
    .setSelect([QueryMeta.ID, 'name', 'age', 'address.city'])
    .setFrom(c)
    .setWhere([
      { property: 'age', comparison: 'greaterThanOrEqualTo', value: 25 },
      { logical: QueryLogicalOperator.AND, property: 'address.city', comparison: 'equalTo', value: 'Lagos' },
      { logical: QueryLogicalOperator.OR, property: 'name', comparison: 'equalTo', value: 'person 19' },
    ])
    .setOrder([{ property: 'age', direction: 'desc' }])
    .setLimit(3)
    .setOffset(1)
    .build();
  const res = q.execute().allResults();
  assert.deepEqual(res.map((r) => r.getInt('age')), [29, 28, 27]);
  assert.deepEqual(res[0].getKeys(), ['id', 'name', 'age', 'city']);
  assert.equal(res[1].getString('city'), 'Lagos');

  const run = (where) => new QueryBuilder().setSelect([QueryMeta.ID]).setFrom(c).setWhere(where).setOrder([{ property: 'age', direction: 'asc' }]).build().execute().allResults().map((r) => r.getString('id'));
  assert.deepEqual(run([{ property: 'age', comparison: 'between', value: [20, 22] }]), ['p00', 'p01', 'p02']);
  assert.deepEqual(run([{ property: 'age', comparison: 'in', value: [21, 23] }]), ['p01', 'p03']);
  assert.equal(run([{ property: 'tags', comparison: 'contains', value: 'odd' }]).length, 10);
  assert.deepEqual(run([{ property: 'name', comparison: 'like', value: 'person 1_' }]).length, 10);
  assert.deepEqual(run([{ property: 'name', comparison: 'regex', value: '^person 1[0-1]$' }]), ['p10', 'p11']);
  assert.equal(run([{ property: 'missing', comparison: 'isNotValued', value: null }]).length, 20);
  assert.equal(run([{ property: 'name', comparison: 'isValued', value: null }]).length, 20);
  assert.deepEqual(run([{ property: 'age', comparison: 'lessThan', value: 21 }]), ['p00']);
  assert.deepEqual(run([{ property: 'age', comparison: 'notEqualTo', value: 20 }]).length, 19);
  assert.deepEqual(run([{ property: 'born', comparison: 'greaterThan', value: new Date(Date.UTC(2008, 0, 1)) }]), ['p19']);
  assert.deepEqual(run([{ property: 'name', comparison: 'is', value: 'person 3' }]), ['p03']);
  assert.throws(() => run([{ property: 'age', comparison: 'between', value: 1 }]));

  const grouped = new QueryBuilder().setSelect(['group']).setFrom(c).setGroupBy(['group']).setOrder([{ property: 'group', direction: 'asc' }]).build().execute();
  assert.deepEqual(grouped.toJSON(), [{ group: 0 }, { group: 1 }, { group: 2 }]);
  assert.throws(() => new QueryBuilder().build(), /from/);
  db.close();
});

test('SQL++ queries, iterators, async iterator, toJSON and parameters', async () => {
  const db = openDb();
  const c = db.defaultCollection;
  seed(c);
  const q = db.createQuery('SELECT META().id AS id, name, age FROM _ WHERE age < 25 ORDER BY age');
  const set = q.execute();
  const ids = [];
  for (const r of set) ids.push(r.getString('id'));
  assert.deepEqual(ids, ['p00', 'p01', 'p02', 'p03', 'p04']);
  assert.deepEqual(set.allResults(), [], 'iteration consumes the set');

  const asyncIds = [];
  for await (const r of q.execute()) asyncIds.push(r.getInt('age'));
  assert.deepEqual(asyncIds, [20, 21, 22, 23, 24]);

  const json = q.execute().toJSON();
  assert.deepEqual(json[0], { id: 'p00', name: 'person 0', age: 20 });
  const viaAll = q.execute();
  viaAll.allResults();
  assert.equal(viaAll.toJSON().length, 5);

  const agg = db.createQuery('SELECT COUNT(*) AS n, AVG(age) AS avg, MAX(born) AS last FROM _').execute().allResults()[0];
  assert.equal(agg.getInt('n'), 20);
  assert.equal(agg.getDouble('avg'), 29.5);
  assert.equal(agg.getDate('last').getUTCFullYear(), 2009);

  const missing = db.createQuery('SELECT name, nothing FROM _ LIMIT 1').execute().allResults()[0];
  assert.deepEqual(missing.getKeys(), ['name']);
  assert.equal(missing.getValue('nothing'), null);
  assert.equal(missing.getValue(1), null);
  assert.equal(missing.count, 2);

  assert.throws(() => db.createQuery('SELEC nonsense'), (e) => e.code === 'CouchbaseLite.23');
  assert.ok(q.explain().length > 0);
  db.close();
});

test('indexes', () => {
  const db = openDb();
  const c = db.defaultCollection;
  seed(c);
  c.createIndex('byAge', new ValueIndexConfiguration(['age', 'name']));
  const fts = new FullTextIndexConfiguration(['name']).ignoreAccents(true).setLanguage('english');
  assert.equal(fts.isIgnoringAccents(), true);
  assert.equal(fts.getLanguage(), 'english');
  c.createIndex('nameFts', fts);
  assert.deepEqual([...c.indexes].sort(), ['byAge', 'nameFts']);
  assert.match(db.createQuery('SELECT name FROM _ WHERE age > 30').explain(), /byAge/);
  const hits = db.createQuery("SELECT META().id FROM _ WHERE MATCH(nameFts, 'person')").execute().allResults();
  assert.equal(hits.length, 20);
  c.deleteIndex('byAge');
  assert.deepEqual([...c.indexes], ['nameFts']);
  db.close();
});

test('inBatch commits, and rolls back when the batch throws', () => {
  const db = openDb();
  const c = db.defaultCollection;
  db.inBatch(() => {
    for (let i = 0; i < 50; i++) c.save(new MutableDocument(`b${i}`, { i }));
  });
  assert.equal(c.count, 50);
  assert.throws(() =>
    db.inBatch(() => {
      c.save(new MutableDocument('rolled-back'));
      throw new Error('boom');
    }),
  /boom/);
  assert.equal(c.getDocument('rolled-back'), null);
  assert.equal(c.count, 50);
  db.close();
});

test('document expiration', () => {
  const db = openDb();
  const c = db.defaultCollection;
  c.save(new MutableDocument('exp'));
  assert.equal(c.getDocumentExpiration('exp'), null);
  const when = new Date(Date.now() + 3600_000);
  c.setDocumentExpiration('exp', when);
  assert.equal(c.getDocumentExpiration('exp').getTime(), when.getTime());
  c.setDocumentExpiration('exp', null);
  assert.equal(c.getDocumentExpiration('exp'), null);
  db.close();
});

test('collection, document and query change listeners', async () => {
  const db = openDb();
  const c = db.defaultCollection;
  const changes = [];
  const docChanges = [];
  let gotChange;
  const changed = new Promise((r) => (gotChange = r));
  const listener = c.addChangeListener((collection, ids) => {
    assert.equal(collection, c);
    changes.push(...ids);
    if (changes.includes('watched')) gotChange();
  });
  const docListener = c.addDocumentChangeListener('watched', (id, collection) => {
    assert.equal(collection, c);
    docChanges.push(id);
  });
  const q = db.createQuery('SELECT META().id AS id FROM _ WHERE kind = "live"');
  const liveResults = [];
  let gotLive;
  const live = new Promise((r) => (gotLive = r));
  const queryListener = q.addChangeListener((query, results, error) => {
    assert.equal(query, q);
    assert.equal(error, null);
    liveResults.push(results.allResults().map((r) => r.getString('id')));
    if (liveResults.some((ids) => ids.includes('l1'))) gotLive();
  });

  c.save(new MutableDocument('other', {}));
  c.save(new MutableDocument('watched', { kind: 'live' }));
  c.save(new MutableDocument('l1', { kind: 'live' }));
  await withTimeout(changed, 5000, 'collection change');
  await withTimeout(live, 5000, 'query change');
  await new Promise((r) => setTimeout(r, 100));
  assert.ok(changes.includes('other'));
  assert.deepEqual(docChanges, ['watched']);

  listener.remove();
  docListener.remove();
  queryListener.remove();
  listener.remove();
  const before = changes.length;
  const liveBefore = liveResults.length;
  c.save(new MutableDocument('watched', { kind: 'live', v: 2 }));
  c.save(new MutableDocument('l2', { kind: 'live' }));
  await new Promise((r) => setTimeout(r, 300));
  assert.equal(changes.length, before);
  assert.deepEqual(docChanges, ['watched']);
  assert.equal(liveResults.length, liveBefore);
  db.close();
});

test('listeners stop when the database closes', async () => {
  const db = openDb();
  const c = db.defaultCollection;
  const listener = c.addChangeListener(() => {});
  assert.equal(listener.native.active, true);
  db.close();
  assert.equal(listener.native.active, false);
  listener.remove();
});

test('replicator: configuration, start/stop and status events against an unreachable server', async () => {
  const db = openDb();
  const c = db.defaultCollection;
  const people = db.createCollection('people', 'app');
  const config = new ReplicatorConfiguration('ws://127.0.0.1:9/db', 'pull');
  config.continuous = true;
  config.collections = [c, people];
  config.channels.set(people, ['a', 'b']);
  config.username = 'user';
  config.password = 'pass';
  config.headers.set('X-Test', '1');
  config.autoPurge = false;
  const replicator = new Replicator(config);
  assert.equal(replicator.isRunning(), false);
  assert.equal(replicator.status.activity, 0);

  const statuses = [];
  let stopped;
  const done = new Promise((r) => (stopped = r));
  const listener = replicator.addChangeListener((r, status) => {
    assert.equal(r, replicator);
    statuses.push(status);
    if (status.activity === 0) stopped();
  });
  replicator.start();
  await new Promise((r) => setTimeout(r, 300));
  replicator.stop();
  await withTimeout(done, 10000, 'replicator stopped');
  assert.ok(statuses.length >= 1);
  assert.ok(statuses.some((s) => s.activity !== 0), 'reported activity before stopping');
  const last = statuses[statuses.length - 1];
  assert.equal(last.activity, 0);
  assert.equal(typeof last.progress.complete, 'number');
  listener.remove();

  const session = new ReplicatorConfiguration('wss://example.invalid/db');
  session.collections = [c];
  session.sessionId = 'abc';
  session.cookieName = 'SyncGatewaySession';
  new Replicator(session);

  assert.throws(() => new Replicator(new ReplicatorConfiguration('not a url')));
  const noCollections = new ReplicatorConfiguration('ws://127.0.0.1:9/db');
  assert.throws(() => new Replicator(noCollections));
  db.close();
});

test('destroyDatabase removes the files', () => {
  const db = openDb();
  const dir = db.native.path;
  db.defaultCollection.save(new MutableDocument('x'));
  assert.ok(existsSync(dir));
  db.destroyDatabase();
  assert.ok(!existsSync(dir));
});
