// Loads couchbase.node (COUCHBASE_NODE overrides the debug build) and the desktop JS layer,
// transpiled from src/desktop with NativeScript's file-system helpers replaced by Node's.
import { createRequire } from 'node:module';
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import os from 'node:os';
import path from 'node:path';

const here = path.dirname(fileURLToPath(import.meta.url));
const crate = path.join(here, '..');
const pkg = path.join(crate, '..', '..');
const require = createRequire(import.meta.url);

function addonPath() {
  if (process.env.COUCHBASE_NODE) return path.resolve(process.env.COUCHBASE_NODE);
  const ext = process.platform === 'darwin' ? 'dylib' : process.platform === 'win32' ? 'dll' : 'so';
  const prefix = process.platform === 'win32' ? '' : 'lib';
  const profile = process.env.COUCHBASE_PROFILE || 'debug';
  const built = path.join(crate, 'target', profile, `${prefix}couchbase_napi.${ext}`);
  const node = path.join(crate, 'target', profile, 'couchbase.node');
  if (existsSync(built)) copyFileSync(built, node);
  return node;
}

export const nodePath = addonPath();
export const Native = require(nodePath);

export const tmp = mkdtempSync(path.join(os.tmpdir(), 'cbl-desktop-'));

function loadLayer() {
  const ts = require(require.resolve('typescript', { paths: [pkg] }));
  const out = mkdtempSync(path.join(os.tmpdir(), 'cbl-layer-'));
  const files = ['common.ts', 'src/desktop/couchbase.ts', 'src/desktop/index.ts'];
  // The workspace's patched TypeScript reads the tsconfig in the working directory.
  const cwd = process.cwd();
  process.chdir(out);
  for (const file of files) {
    const source = readFileSync(path.join(pkg, file), 'utf8');
    const { outputText } = ts.transpileModule(source, {
      compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2020 },
      fileName: file,
    });
    const target = path.join(out, file.replace(/\.ts$/, '.js'));
    mkdirSync(path.dirname(target), { recursive: true });
    writeFileSync(target, outputText);
  }
  process.chdir(cwd);
  writeFileSync(path.join(out, 'native-module.js'), `exports.Native = require(${JSON.stringify(nodePath)});\n`);
  const documents = path.join(tmp, 'documents');
  const app = path.join(tmp, 'app');
  mkdirSync(app, { recursive: true });
  writeFileSync(
    path.join(out, 'src/desktop/paths.js'),
    `const path = require('path');
exports.documentsPath = () => ${JSON.stringify(documents)};
exports.appPath = () => ${JSON.stringify(app)};
exports.joinPath = (...parts) => path.join(...parts);
`,
  );
  return { CB: { ...require(path.join(out, 'common.js')), ...require(path.join(out, 'src/desktop/index.js')) }, documents, app };
}

export const { CB, documents, app } = loadLayer();

let counter = 0;
export function uniqueName(prefix = 'db') {
  return `${prefix}_${process.pid}_${counter++}`;
}

export function withTimeout(promise, ms, what) {
  let timer;
  const timeout = new Promise((_, reject) => (timer = setTimeout(() => reject(new Error(`timed out: ${what}`)), ms)));
  return Promise.race([promise, timeout]).finally(() => clearTimeout(timer));
}
