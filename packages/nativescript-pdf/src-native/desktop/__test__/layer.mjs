// The desktop JS layer (src/desktop), transpiled with a minimal @nativescript/core stand-in.
import { createRequire } from 'node:module';
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const pkg = join(here, '..', '..', '..');
const require = createRequire(import.meta.url);

const CORE = `
const fs = require('fs');
const path = require('path');
const os = require('os');
class Observable {
	constructor() { this._listeners = new Map(); }
	on(name, fn) { (this._listeners.get(name) ?? this._listeners.set(name, []).get(name)).push(fn); }
	off(name) { this._listeners.delete(name); }
	hasListeners(name) { return (this._listeners.get(name)?.length ?? 0) > 0; }
	notify(data) { for (const fn of this._listeners.get(data.eventName) ?? []) fn(data); }
}
class Style {}
class View extends Observable { constructor() { super(); this.style = new Style(); } initNativeView() {} disposeNativeView() {} }
class Property {
	constructor(options) { this.options = options; this.setNative = Symbol(options.name + ':setNative'); }
	register(cls) {
		const { name, defaultValue, valueConverter, valueChanged } = this.options;
		const key = '_' + name;
		const setNative = this.setNative;
		Object.defineProperty(cls.prototype, name, {
			configurable: true,
			get() { return this[key] ?? defaultValue; },
			set(v) {
				const old = this[name];
				this[key] = valueConverter ? valueConverter(v) : v;
				if (valueChanged) valueChanged(this, old, this[key]);
				if (this[setNative] && this._view) this[setNative](this[key]);
			},
		});
	}
}
class Color {
	constructor(value, r, g, b) {
		if (arguments.length === 4) { this.a = value; this.r = r; this.g = g; this.b = b; return; }
		const n = typeof value === 'number' ? value : parseInt(String(value).replace('#', 'ff'), 16);
		this.a = (n >>> 24) & 255; this.r = (n >> 16) & 255; this.g = (n >> 8) & 255; this.b = n & 255;
	}
	static equals(a, b) { return a?.r === b?.r && a?.g === b?.g && a?.b === b?.b && a?.a === b?.a; }
}
class File { constructor(p) { this.path = p; } }
class Image {}
class ImageSource {
	constructor(base64) { this._base64 = base64; }
	toBase64String() { return this._base64; }
	async toBase64StringAsync() { return this._base64; }
	static fromDataSync(data) { const s = new ImageSource(Buffer.from(data).toString('base64')); s.bytes = data; return s; }
	static async fromData(data) { return ImageSource.fromDataSync(data); }
}
const opened = [];
const temp = fs.mkdtempSync(path.join(os.tmpdir(), 'nsc-pdf-layer-'));
module.exports = {
	Color, File, Image, ImageSource, View, Style, Property, CssProperty: Property,
	booleanConverter: (v) => v === true || v === 'true',
	knownFolders: { currentApp: () => ({ path: temp }), temp: () => ({ path: temp }) },
	path: { join: (...p) => path.join(...p) },
	Http: { getFile: async () => { throw new Error('offline'); } },
	Utils: { opened, openUrl: (url) => (opened.push(url), true) },
};
`;

export function loadLayer(nodePath) {
	const ts = require(require.resolve('typescript', { paths: [pkg, process.cwd(), ...(process.env.NODE_PATH ?? '').split(':').filter(Boolean)] }));
	const out = mkdtempSync(join(tmpdir(), 'nsc-pdf-js-'));
	for (const file of ['common.ts', 'src/desktop/document.ts', 'src/desktop/view.ts', 'src/desktop/index.ts']) {
		const { outputText } = ts.transpileModule(readFileSync(join(pkg, file), 'utf8'), {
			compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2020 },
			fileName: file,
		});
		const target = join(out, file.replace(/\.ts$/, '.js'));
		mkdirSync(dirname(target), { recursive: true });
		writeFileSync(target, outputText);
	}
	writeFileSync(join(out, 'native-module.js'), `exports.Native = require(${JSON.stringify(nodePath)});\n`);
	mkdirSync(join(out, 'node_modules', '@nativescript', 'core'), { recursive: true });
	writeFileSync(join(out, 'node_modules', '@nativescript', 'core', 'index.js'), CORE);
	return { ...require(join(out, 'common.js')), ...require(join(out, 'src/desktop/index.js')), core: require(join(out, 'node_modules', '@nativescript', 'core', 'index.js')) };
}
