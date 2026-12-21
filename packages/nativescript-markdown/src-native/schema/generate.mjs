// Generates the op stream layout and shared codes for every language from markdown.schema.
//
//   node src-native/schema/generate.mjs                 rewrite the generated files
//   node src-native/schema/generate.mjs --check         exit 1 when one is stale
//   node src-native/schema/generate.mjs --only rust,ts  limit to some languages
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const native = resolve(here, '..');
const pkg = resolve(native, '..');
const SCHEMA = resolve(here, 'markdown.schema');

const SIZES = { u8: 1, u16: 2, u32: 4, i32: 4, f32: 4 };
const TYPES = {
	rust: { u8: 'u8', u16: 'u16', u32: 'u32', i32: 'i32' },
	kotlin: { u8: 'Int', u16: 'Int', u32: 'Int', i32: 'Int' },
};

export function parse(text) {
	const records = [];
	const enums = [];
	const consts = [];
	const palettes = [];
	let current = null;
	let pending = [];
	const fail = (line, msg) => {
		throw new Error(`markdown.schema:${line}: ${msg}`);
	};
	text.split('\n').forEach((raw, i) => {
		const line = i + 1;
		const hash = raw.indexOf('#');
		const body = (hash >= 0 ? raw.slice(0, hash) : raw).trim();
		const comment = hash >= 0 ? raw.slice(hash + 1).trim() : '';
		const section = /^\[(record|enum|const|palette)\b([^\]]*)\]$/.exec(body);
		if (section) {
			const [name, ...rest] = section[2].trim().split(/\s+/).filter(Boolean);
			const type = rest[0]?.includes('=') ? undefined : rest.shift();
			const names = Object.fromEntries(rest.map((k) => k.split('=')));
			if (section[1] === 'record') {
				current = { kind: 'record', name, fields: [], size: 0, doc: [] };
				records.push(current);
			} else if (section[1] === 'enum') {
				if (!TYPES.rust[type]) fail(line, `enum ${name}: unknown type "${type}"`);
				current = { kind: 'enum', name, type, names, values: [], doc: [] };
				enums.push(current);
			} else if (section[1] === 'palette') {
				if (!names.enum) fail(line, `palette ${name}: needs enum=NAME`);
				current = { kind: 'palette', name, names, colors: [], doc: [] };
				palettes.push(current);
			} else {
				current = { kind: 'const' };
			}
			pending = [];
			return;
		}
		if (!current) return;
		if (!body) {
			if (comment && current.kind !== 'const') {
				(current.fields ?? current.values ?? current.colors).length ? pending.push(comment) : current.doc.push(comment);
			}
			return;
		}
		const tokens = body.split(/\s+/);
		const name = tokens.shift();
		if (!/^[A-Z][A-Z0-9_]*$/.test(name)) fail(line, `bad name "${name}"`);
		const doc = [...pending, ...(comment ? [comment] : [])];
		pending = [];
		if (current.kind === 'record') {
			if (name === 'SIZE') fail(line, 'SIZE is reserved for the record size');
			const bytes = /^bytes\((\d+)\)$/.exec(tokens[0]);
			const size = bytes ? Number(bytes[1]) : SIZES[tokens[0]];
			if (!size) fail(line, `${name}: unknown type "${tokens[0]}"`);
			if (!bytes && current.size % size) fail(line, `${name}: misaligned at ${current.size}`);
			current.fields.push({ name, type: tokens[0], offset: current.size, doc, pad: !!bytes });
			current.size += size;
		} else if (current.kind === 'enum') {
			let value;
			if (tokens[0] === '=') {
				const parts = tokens.slice(1).filter((t) => t !== '|');
				value = 0;
				for (const p of parts) {
					const v = current.values.find((e) => e.name === p);
					if (!v) fail(line, `${name}: unknown "${p}"`);
					value |= v.value;
				}
				value >>>= 0;
			} else {
				const m = /^@([0-9<()+\- ]+)$/.exec(tokens.join(' '));
				if (!m) fail(line, `${name}: expected @value or = A | B`);
				value = Function(`return (${m[1]})`)() >>> 0;
			}
			const dup = current.values.find((e) => e.value === value);
			if (dup) fail(line, `${name}: same value as ${dup.name}`);
			current.values.push({ name, value, doc });
		} else if (current.kind === 'palette') {
			const m = /^0x([0-9a-fA-F]{6})$/.exec(tokens[0] ?? '');
			if (!m) fail(line, `${name}: expected 0xRRGGBB`);
			current.colors.push({ name, value: parseInt(m[1], 16), line });
		} else {
			const [type, value] = tokens;
			if (!TYPES.rust[type]) fail(line, `${name}: unknown type "${type}"`);
			consts.push({ name, type, value: Number(value), doc });
		}
	});
	for (const r of records) {
		if (r.size % 4) throw new Error(`record ${r.name} is ${r.size} bytes, not 4-byte aligned`);
	}
	for (const p of palettes) {
		const e = enums.find((x) => x.name === p.names.enum);
		if (!e) throw new Error(`palette ${p.name}: unknown enum ${p.names.enum}`);
		p.values = new Array(Math.max(...e.values.map((v) => v.value)) + 1).fill(0);
		for (const c of p.colors) {
			const v = e.values.find((x) => x.name === c.name);
			if (!v) fail(c.line, `${c.name}: not in enum ${e.name}`);
			p.values[v.value] = c.value;
		}
	}
	return { records, enums, consts, palettes };
}

const pascal = (s) => s.toLowerCase().replace(/(^|_)([a-z0-9])/g, (_, __, c) => c.toUpperCase());
const camel = (s) => {
	const p = pascal(s);
	return p[0].toLowerCase() + p.slice(1);
};
const rgb = (v) => `0x${v.toString(16).padStart(6, '0').toUpperCase()}`;
const hex = (v) => (v >= 256 && (v & (v - 1)) === 0 ? `1 << ${Math.log2(v)}` : String(v));
const BANNER = '// Generated from src-native/schema/markdown.schema by generate.mjs; do not edit.';

function docLines(doc, indent, prefix) {
	return doc.map((d) => `${indent}${prefix} ${d}`);
}

function rust(s) {
	const out = [BANNER.replace('//', '//!'), ''];
	out.push('pub mod layout {');
	for (const r of s.records) {
		out.push(...docLines(r.doc, '    ', '///'), `    pub mod ${r.name} {`, `        pub const SIZE: usize = ${r.size};`);
		for (const f of r.fields) {
			if (f.pad) continue;
			out.push(...docLines(f.doc, '        ', '///'), `        pub const ${f.name}: usize = ${f.offset};`);
		}
		out.push('    }');
	}
	out.push('}');
	for (const e of s.enums) {
		const ty = TYPES.rust[e.type];
		const impl = e.names.rust_impl;
		out.push('', ...docLines(e.doc, '', '///'));
		out.push(impl ? `impl ${impl} {` : `pub mod ${e.names.rust ?? e.name} {`);
		for (const v of e.values) {
			out.push(...docLines(v.doc, '    ', '///'), `    pub const ${v.name}: ${ty} = ${hex(v.value)};`);
		}
		out.push('}');
	}
	out.push('');
	for (const c of s.consts) {
		out.push(...docLines(c.doc, '', '///'), `pub const ${c.name}: ${TYPES.rust[c.type]} = ${c.value};`);
	}
	for (const p of s.palettes) {
		out.push('', ...docLines(p.doc, '', '///'), `pub const ${p.name.toUpperCase()}: [u32; ${p.values.length}] = [${p.values.map(rgb).join(', ')}];`);
	}
	return out.join('\n') + '\n';
}

function kotlin(s) {
	const out = [BANNER, '', 'package io.github.triniwiz.plugins.markdown', '', 'object Layout {'];
	s.records.forEach((r, i) => {
		if (i) out.push('');
		out.push(...docLines(r.doc, '  ', '//'), `  object ${pascal(r.name)} {`, `    const val SIZE = ${r.size}`);
		for (const f of r.fields) if (!f.pad) out.push(...docLines(f.doc, '    ', '//'), `    const val ${f.name} = ${f.offset}`);
		out.push('  }');
	});
	out.push('}');
	for (const e of s.enums) {
		out.push('', ...docLines(e.doc, '', '//'), `object ${e.names.kotlin ?? pascal(e.name)} {`);
		for (const v of e.values) {
			const lit = v.value > 0x7fffffff ? `${v.value - 0x100000000}` : hex(v.value).replace(/1 << (\d+)/, '1 shl $1');
			out.push(...docLines(v.doc, '  ', '//'), `  const val ${v.name} = ${lit}`);
		}
		out.push('}');
	}
	out.push('', 'object SchemaConst {');
	for (const c of s.consts) out.push(...docLines(c.doc, '  ', '//'), `  const val ${c.name} = ${c.value}`);
	out.push('}');
	out.push('', 'object Palette {');
	for (const p of s.palettes) out.push(...docLines(p.doc, '  ', '//'), `  @JvmField val ${p.name.toUpperCase()} = intArrayOf(${p.values.map(rgb).join(', ')})`);
	out.push('}');
	return out.join('\n') + '\n';
}

const SWIFT_RESERVED = new Set(['default', 'none', 'case', 'return', 'subscript']);
const swiftCase = (name) => {
	const c = camel(name);
	return SWIFT_RESERVED.has(c) ? `\`${c}\`` : c;
};

function swift(s) {
	const out = [BANNER, '', 'import Foundation', '', 'public enum NSCMarkdownLayout {'];
	s.records.forEach((r, i) => {
		if (i) out.push('');
		out.push(...docLines(r.doc, '  ', '///'), `  public enum ${pascal(r.name)} {`, `    public static let size = ${r.size}`);
		for (const f of r.fields) if (!f.pad) out.push(...docLines(f.doc, '    ', '///'), `    public static let ${camel(f.name)} = ${f.offset}`);
		out.push('  }');
	});
	out.push('}');
	for (const e of s.enums) {
		const name = e.names.swift ?? `NSCMarkdown${pascal(e.name)}`;
		out.push('', ...docLines(e.doc, '', '///'), `@objc(${name})`, `public enum ${name}: Int32 {`);
		for (const v of e.values) {
			const lit = v.value > 0x7fffffff ? `${v.value - 0x100000000}` : v.value >= 256 && (v.value & (v.value - 1)) === 0 ? `0x${v.value.toString(16)}` : String(v.value);
			out.push(...docLines(v.doc, '  ', '///'), `  case ${swiftCase(v.name)} = ${lit}`);
		}
		out.push('}');
	}
	out.push('', 'public enum NSCMarkdownSchema {');
	for (const c of s.consts) out.push(...docLines(c.doc, '  ', '///'), `  public static let ${camel(c.name)}: Int32 = ${c.value}`);
	for (const p of s.palettes) out.push(...docLines(p.doc, '  ', '///'), `  public static let ${camel(p.name)}: [UInt32] = [${p.values.map(rgb).join(', ')}]`);
	out.push('}');
	return out.join('\n') + '\n';
}

function ts(s) {
	const out = [BANNER, '', 'export const Layout = {'];
	for (const r of s.records) {
		out.push(...docLines(r.doc, '\t', '//'), `\t${r.name}: {`, `\t\tSIZE: ${r.size},`);
		for (const f of r.fields) if (!f.pad) out.push(...docLines(f.doc, '\t\t', '//'), `\t\t${f.name}: ${f.offset},`);
		out.push('\t},');
	}
	out.push('} as const;');
	for (const e of s.enums) {
		out.push('', ...(e.doc.length ? ['/**', ...e.doc.map((d) => ` * ${d}`), ' */'] : []), `export const ${e.names.ts ?? pascal(e.name)} = {`);
		for (const v of e.values) out.push(...docLines(v.doc, '\t', '//'), `\t${v.name}: ${hex(v.value)},`);
		out.push('} as const;');
	}
	out.push('');
	for (const c of s.consts) out.push(...docLines(c.doc, '', '//'), `export const ${c.name} = ${c.value};`);
	for (const p of s.palettes) out.push('', ...docLines(p.doc, '', '//'), `export const ${p.name.toUpperCase()} = [${p.values.map(rgb).join(', ')}] as const;`);
	return out.join('\n') + '\n';
}

const OUTPUTS = [
	['rust', resolve(native, 'markdown-native/core/src/schema.rs'), rust],
	['kotlin', resolve(native, 'android/libraries/markdown/src/main/java/io/github/triniwiz/plugins/markdown/Schema.kt'), kotlin],
	['swift', resolve(native, 'ios/MarkdownNative/NSCMarkdownSchema.swift'), swift],
	['ts', resolve(pkg, 'schema.ts'), ts],
];

const args = process.argv.slice(2);
const check = args.includes('--check');
const onlyAt = args.indexOf('--only');
const only = onlyAt >= 0 ? new Set(args[onlyAt + 1].split(',')) : null;
const schema = parse(readFileSync(SCHEMA, 'utf8'));
let stale = 0;
for (const [lang, file, render] of OUTPUTS) {
	if (only && !only.has(lang)) continue;
	const text = render(schema);
	const rel = relative(pkg, file);
	if (existsSync(file) && readFileSync(file, 'utf8') === text) continue;
	if (check) {
		console.error(`stale: ${rel}`);
		stale++;
	} else {
		writeFileSync(file, text);
		console.log(`wrote ${rel}`);
	}
}
if (stale) process.exit(1);
