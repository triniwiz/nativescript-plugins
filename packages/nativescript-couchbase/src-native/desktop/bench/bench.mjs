// node bench/bench.mjs [count] [rounds]   (COUCHBASE_NODE / COUCHBASE_PROFILE pick the build)
import { CB, uniqueName } from '../__test__/load.mjs';

const { CouchBase, MutableDocument } = CB;
const COUNT = Number(process.argv[2] ?? 1000);
const ROUNDS = Number(process.argv[3] ?? 5);
const LOREM = 'Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor incididunt ut labore.';

function makeDoc(i) {
  return {
    type: 'user',
    index: i,
    name: `User ${i}`,
    email: `user${i}@example.com`,
    active: i % 2 === 0,
    score: i * 1.5,
    balance: 1234567.891 + i,
    age: 20 + (i % 50),
    createdAt: new Date(Date.UTC(2024, 0, 1) + i * 60000),
    tags: ['alpha', 'beta', 'gamma'],
    address: { street: `${i} Main St`, city: i % 2 ? 'Lagos' : 'Accra', zip: '100001', geo: { lat: 6.5 + i / 1000, lng: 3.4 } },
    phones: [
      { type: 'home', number: '555-0100' },
      { type: 'work', number: '555-0101' },
    ],
    scores: [1, 2, 3, 4, 5],
    notes: null,
    rating: 4.5,
    visits: 1000 + i,
    big: 2 ** 40 + i,
    flags: { verified: true, beta: false },
    matrix: [
      [1, 2],
      [3, 4],
    ],
    description: LOREM,
  };
}

const ids = Array.from({ length: COUNT }, (_, i) => `user::${i}`);
const sources = ids.map((_, i) => makeDoc(i));

function time(fn) {
  const start = process.hrtime.bigint();
  fn();
  return Number(process.hrtime.bigint() - start) / 1e6;
}

const results = new Map();
function record(name, ms) {
  if (!results.has(name)) results.set(name, []);
  results.get(name).push(ms);
}

let sink = 0;
for (let round = 0; round < ROUNDS; round++) {
  const db = new CouchBase(uniqueName('bench'));
  const c = db.defaultCollection;

  record('save (one transaction each)', time(() => {
    for (let i = 0; i < COUNT; i++) c.save(new MutableDocument(ids[i], sources[i]));
  }));

  const db2 = new CouchBase(uniqueName('bench'));
  const c2 = db2.defaultCollection;
  record('save (inBatch)', time(() => {
    db2.inBatch(() => {
      for (let i = 0; i < COUNT; i++) c2.save(new MutableDocument(ids[i], sources[i]));
    });
  }));
  db2.destroyDatabase();

  record('getDocument + toJSON', time(() => {
    for (let i = 0; i < COUNT; i++) sink += c.getDocument(ids[i]).toJSON().index;
  }));

  record('getDocument + 4 getters', time(() => {
    for (let i = 0; i < COUNT; i++) {
      const doc = c.getDocument(ids[i]);
      sink += doc.getString('name').length + doc.getLong('visits') + doc.getDictionary('address').getString('city').length + (doc.getBoolean('active') ? 1 : 0);
    }
  }));

  const query = db.createQuery('SELECT META().id AS id, * FROM _');
  record('query all + ResultSet.toJSON', time(() => {
    sink += query.execute().toJSON().length;
  }));

  record('query all + allResults + Result.toJSON', time(() => {
    for (const r of query.execute().allResults()) sink += r.toJSON().id.length;
  }));

  record('query all + iterate + getters', time(() => {
    for (const r of query.execute()) sink += r.getString('id').length + r.getDictionary('_').getLong('visits');
  }));

  record('update loop (get, toMutable, set, save)', time(() => {
    for (let i = 0; i < COUNT; i++) {
      const doc = c.getDocument(ids[i]).toMutable();
      doc.setLong('visits', doc.getLong('visits') + 1);
      c.save(doc);
    }
  }));

  record('update loop (inBatch)', time(() => {
    db.inBatch(() => {
      for (let i = 0; i < COUNT; i++) {
        const doc = c.getDocument(ids[i]).toMutable();
        doc.setLong('visits', doc.getLong('visits') + 1);
        c.save(doc);
      }
    });
  }));

  if (c.getDocument(ids[0]).getLong('visits') !== 1000 + 2) throw new Error('update loop lost writes');
  db.destroyDatabase();
}

const median = (values) => values.slice().sort((a, b) => a - b)[Math.floor(values.length / 2)];
console.log(`${COUNT} documents (${JSON.stringify(sources[0]).length} bytes of JSON each), median of ${ROUNDS} rounds, ${process.platform}-${process.arch}, Node ${process.version}`);
for (const [name, values] of results) {
  const ms = median(values);
  console.log(`${name.padEnd(42)} ${ms.toFixed(1).padStart(8)} ms  ${((ms * 1000) / COUNT).toFixed(1).padStart(7)} µs/doc`);
}
if (sink === 0) console.log('');
