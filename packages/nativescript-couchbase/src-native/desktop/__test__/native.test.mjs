// couchbase.node directly: error shapes, listener lifetime and process exit.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import path from 'node:path';
import { Native, nodePath, tmp, uniqueName } from './load.mjs';

function runChild(source, args = []) {
  const started = Date.now();
  const result = spawnSync(process.execPath, [...args, '-e', source], {
    env: { ...process.env, COUCHBASE_NODE: nodePath, DB_DIR: path.join(tmp, 'child') },
    encoding: 'utf8',
    timeout: 20000,
  });
  return { ...result, elapsed: Date.now() - started };
}

test('errors carry the Couchbase Lite domain and code', () => {
  const db = new Native.NSCDatabase(uniqueName(), tmp);
  const c = db.defaultCollection();
  assert.throws(() => c.purge('missing'), (e) => e.code === 'CouchbaseLite.7' && /not found/i.test(e.message));
  assert.throws(() => c.save('bad', '{not json', 0, null), (e) => e.code.startsWith('CouchbaseLite.') || e.code.startsWith('Fleece.'));
  assert.throws(() => db.createQuery('SELECT FROM'), (e) => e.code === 'CouchbaseLite.23');
  assert.throws(() => new Native.NSCReplicator('http://x', 0, false), (e) => e.code === 'CouchbaseLite.9');
  assert.equal(c.getDocument('missing'), null);
  assert.equal(typeof Native.newDocumentId(), 'string');
  assert.notEqual(Native.newDocumentId(), Native.newDocumentId());
  db.close();
  assert.throws(() => c.getDocument('x'), (e) => e.code === 'CouchbaseLite.6');
});

test('save returns null on a FailOnConflict conflict and the new revision otherwise', () => {
  const db = new Native.NSCDatabase(uniqueName(), tmp);
  const c = db.defaultCollection();
  const rev1 = c.save('d', '{"v":1}', 1, null);
  assert.equal(typeof rev1, 'string');
  assert.equal(c.save('d', '{"v":2}', 1, null), null);
  const rev2 = c.save('d', '{"v":2}', 1, rev1);
  assert.notEqual(rev2, rev1);
  assert.equal(c.save('d', '{"v":3}', 1, rev1), null);
  const raw = c.getDocument('d');
  assert.equal(raw, `${rev2}\n{"v":2}`);
  assert.equal(c.delete('d', 1, rev1), false);
  assert.equal(c.delete('d', 1, rev2), true);
  assert.equal(c.save('d', '{"v":4}', 1, rev2), null, 'a deleted document conflicts');
  db.close();
});

test('listeners, live queries and replicators do not keep the process alive', () => {
  const { status, elapsed, stderr } = runChild(`
    const C = require(process.env.COUCHBASE_NODE);
    const db = new C.NSCDatabase('alive', process.env.DB_DIR);
    const c = db.defaultCollection();
    c.addChangeListener(() => {});
    c.addDocumentChangeListener('x', () => {});
    const q = db.createQuery('SELECT META().id FROM _');
    q.addChangeListener(() => {});
    const r = new C.NSCReplicator('ws://127.0.0.1:9/db', 0, true);
    r.addCollection(c, null, null);
    r.create();
    r.addChangeListener(() => {});
    c.save('x', '{}', 0, null);
    setTimeout(() => {}, 200);
  `);
  assert.equal(status, 0, stderr);
  assert.ok(elapsed < 5000, `exited after ${elapsed}ms`);
});

test('removed listeners release their callbacks', () => {
  const { status, stdout, stderr } = runChild(
    `
    const C = require(process.env.COUCHBASE_NODE);
    const db = new C.NSCDatabase('gc', process.env.DB_DIR);
    const c = db.defaultCollection();
    const q = db.createQuery('SELECT META().id FROM _');
    let collected = 0;
    const registry = new FinalizationRegistry(() => collected++);
    const tokens = [];
    (() => {
      for (let i = 0; i < 3; i++) {
        const big = new Array(1e5).fill(i);
        const cb = () => big.length;
        registry.register(cb, i);
        tokens.push(i === 0 ? c.addChangeListener(cb) : i === 1 ? c.addDocumentChangeListener('x', cb) : q.addChangeListener(cb));
      }
    })();
    c.save('x', '{}', 0, null);
    setTimeout(async () => {
      for (const t of tokens) t.remove();
      for (let i = 0; i < 20 && collected < 3; i++) {
        await new Promise((r) => setTimeout(r, 20));
        gc();
      }
      console.log(JSON.stringify({ collected, active: tokens.map((t) => t.active) }));
      db.close();
    }, 200);
  `,
    ['--expose-gc'],
  );
  assert.equal(status, 0, stderr);
  const result = JSON.parse(stdout.trim().split('\n').pop());
  assert.equal(result.collected, 3);
  assert.deepEqual(result.active, [false, false, false]);
});
