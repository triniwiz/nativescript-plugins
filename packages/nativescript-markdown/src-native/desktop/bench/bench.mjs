// node bench/bench.mjs [calls|ingress|frame|load ...]   (needs FEATURES=bench ./build.sh macos|host)
import { load } from '../__test__/load.mjs';
import '../__test__/ts-resolve.mjs';

const { DocumentFlags, MarkdownDocument } = await import('../../../desktop/ops.ts');

const FLAG_UTF8 = DocumentFlags.UTF8;

const md = load();
if (typeof md.corpus !== 'function') throw new Error('needs a bench build: FEATURES=bench ./build.sh macos');
const only = new Set(process.argv.slice(2));
const want = (s) => only.size === 0 || only.has(s);
const fmt = (n, d = 1) => n.toFixed(d).padStart(8);
const hr = () => Number(process.hrtime.bigint());

/** Best-of-`rounds` ns per call. */
function perCall(fn, iterations, rounds = 7) {
	let best = Infinity;
	for (let r = 0; r < rounds; r++) {
		const t = hr();
		fn(iterations);
		best = Math.min(best, (hr() - t) / iterations);
	}
	return best;
}

/** A flat, sequential copy of `s`, like strings that come out of JSON.parse. */
const flat = (s) => JSON.parse(JSON.stringify(s));

function sized(bytes, emoji) {
	const unit = emoji ? 'Ship 🚀 it ✅ é ' : 'Ship it today, ';
	const enc = new TextEncoder();
	let s = '';
	for (const ch of unit.repeat(Math.ceil(bytes / 4) + 4)) {
		if (enc.encode(s + ch).length > bytes) break;
		s += ch;
	}
	return s;
}

function tokens(text, seed) {
	let s = seed >>> 0 || 1;
	const out = [];
	let i = 0;
	while (i < text.length) {
		s ^= s << 13;
		s ^= s >>> 17;
		s ^= s << 5;
		let e = Math.min(text.length, i + 2 + ((s >>> 0) % 11));
		const c = text.charCodeAt(e - 1);
		if (c >= 0xd800 && c < 0xdc00 && e < text.length) e++;
		out.push(flat(text.slice(i, e)));
		i = e;
	}
	return out;
}

function pct(times, q) {
	return times[Math.min(times.length - 1, Math.floor((times.length - 1) * q))];
}

if (want('calls')) {
	const h = md.create({});
	const doc = new MarkdownDocument(md);
	const probe = new md.UnwrapProbe();
	const rs = new md.RsDocument();
	const js = { noop() {} };
	const N = 3_000_000;
	console.log('\nper-call cost (ns/call, best of 7)');
	const rows = [
		['JS method (baseline)', (n) => { for (let i = 0; i < n; i++) js.noop(); }],
		['raw: get_cb_info only', (n) => { for (let i = 0; i < n; i++) md.noopInfo(); }],
		['raw: handle lookup (shipped)', (n) => { for (let i = 0; i < n; i++) md.noop(h); }],
		['raw: class method, napi_unwrap(this)', (n) => { for (let i = 0; i < n; i++) probe.noop(); }],
		['napi-rs #[napi] &self method', (n) => { for (let i = 0; i < n; i++) rs.noop(); }],
		['length(h)', (n) => { for (let i = 0; i < n; i++) md.length(h); }],
		['JS wrapper .length', (n) => { for (let i = 0; i < n; i++) doc.length; }],
		['flush(h), nothing pending', (n) => { for (let i = 0; i < n; i++) md.flush(h); }],
		['napi-rs flush(), nothing pending', (n) => { for (let i = 0; i < n; i++) rs.flush(); }],
		['commit(h) on an empty document', (n) => { for (let i = 0; i < n; i++) md.commit(h); }],
	];
	for (const [name, fn] of rows) console.log(`  ${name.padEnd(40)} ${fmt(perCall(fn, N))}`);
	md.dispose(h);
}

if (want('ingress')) {
	const h = md.create({});
	const rs = new md.RsDocument();
	const enc = new TextEncoder();
	let staging = new Uint8Array(md.staging(h, 1 << 16));
	const variants = [
		['call + handle + 1 arg, no read', (s) => md.noopString(h, s)],
		['append: utf8 if <= 60 B, else utf16+enc_rs', (s) => md.pushDefault(h, s)],
		['setText: utf16 + encoding_rs', (s) => md.pushWhole(h, s)],
		['utf8 optimistic, validated', (s) => md.pushUtf8(h, s)],
		['utf8 optimistic, unvalidated', (s) => md.pushUtf8Trusted(h, s)],
		['utf8 length query + copy', (s) => md.pushUtf8Sized(h, s)],
		['utf16 + encoding_rs', (s) => md.pushUtf16EncodingRs(h, s)],
		['latin1 + utf8 fallback (lossy)', (s) => md.pushLatin1(h, s)],
		['utf8 length query alone', (s) => md.utf8Length(h, s)],
		['JS encodeInto + commitStaged', (s) => {
			if (s.length * 3 > staging.length) staging = new Uint8Array(md.staging(h, s.length * 3));
			md.commitStaged(h, enc.encodeInto(s, staging).written);
		}],
		['napi-rs String argument', (s) => rs.push(s)],
	];
	const header = ['8 B ascii', '8 B emoji', '512 B ascii', '512 B emoji', '4 KB ascii', '4 KB emoji'];
	const inputs = [];
	for (const b of [8, 512, 4096]) for (const e of [false, true]) inputs.push(Array.from({ length: 16 }, () => flat(sized(b, e))));
	console.log('\nstring ingress (ns/call, best of 7; source reset every 256 calls)');
	console.log(`  ${'variant'.padEnd(42)}${header.map((x) => x.padStart(13)).join('')}`);
	for (const [name, push] of variants) {
		const cells = inputs.map((pool) => {
			const n = pool[0].length > 1000 ? 200_000 : 1_000_000;
			return perCall((iters) => {
				for (let i = 0; i < iters; i++) {
					push(pool[i & 15]);
					if ((i & 255) === 255) md.resetSource(h);
				}
			}, n);
		});
		console.log(`  ${name.padEnd(42)}${cells.map((c) => c.toFixed(1).padStart(13)).join('')}`);
	}
	md.dispose(h);
}

function frames(text, flags, seed) {
	const toks = tokens(text, seed);
	const d = new MarkdownDocument(md, -1, flags);
	const h = d.handle;
	const total = new Float64Array(toks.length);
	const native = new Float64Array(toks.length);
	for (let i = 0; i < toks.length; i++) {
		const t0 = hr();
		md.append(h, toks[i]);
		const r = md.flush(h);
		const t1 = hr();
		const len = r >>> 0;
		if (len !== 0) {
			const gen = r - len;
			if (gen !== d.generation) {
				d.reader.onNewBuffer(md.buffer(h));
				d.generation = gen;
			}
			d.reader.apply(len);
		}
		const t2 = hr();
		total[i] = (t2 - t0) / 1000;
		native[i] = (t1 - t0) / 1000;
	}
	total.sort();
	native.sort();
	return { n: toks.length, blocks: d.blocks.length, total, native };
}

if (want('frame')) {
	console.log('\nchat-streaming frame: append(2-12 B token) + flush + JS decode, every token (µs)');
	console.log(`  ${'corpus'.padEnd(30)}${'frames'.padStart(8)}${'p50'.padStart(8)}${'p99'.padStart(8)}${'max'.padStart(9)}  native p50/p99 | rust-only p50/p99`);
	for (const [name, kind, bytes] of [['mixed markdown 200 KB', 0, 200_000], ['one code block 100 KB', 1, 100_000], ['emoji prose 50 KB', 2, 50_000]]) {
		const text = md.corpus(5, bytes, kind);
		for (const flags of [0, FLAG_UTF8]) {
			frames(text, flags, 9);
			const r = frames(text, flags, 3);
			const rust = kind === 0 ? md.nativeStream(5, bytes) : null;
			const label = `${name}${flags ? ' (utf8)' : ''}`;
			console.log(
				`  ${label.padEnd(30)}${String(r.n).padStart(8)}${fmt(pct(r.total, 0.5), 2)}${fmt(pct(r.total, 0.99), 2)}${fmt(pct(r.total, 1), 1)}  ${pct(r.native, 0.5).toFixed(2)}/${pct(r.native, 0.99).toFixed(2)}` +
					(rust && !flags ? ` | ${rust[0].toFixed(2)}/${rust[1].toFixed(2)}` : ''),
			);
		}
	}
}

if (want('load')) {
	console.log('\nload: setText(text, true), then flush + JS decode (MB/s, best of 3)');
	console.log(`  ${'size'.padEnd(8)}${'setText'.padStart(10)}${'+60-block window'.padStart(18)}${'+all blocks'.padStart(14)}${'blocks'.padStart(10)}${'single thread'.padStart(15)}`);
	for (const mb of [1, 10, 50]) {
		const text = md.corpus(1, mb * 1048576, 0);
		const bytes = Buffer.byteLength(text);
		const best = (flags, window, decode) => {
			let ms = Infinity;
			let blocks = 0;
			for (let r = 0; r < 3; r++) {
				const d = new MarkdownDocument(md, -1, flags);
				d.setWindow(0, window);
				const t = hr();
				d.setText(text, true);
				if (decode) d.flush();
				ms = Math.min(ms, (hr() - t) / 1e6);
				blocks = d.length;
				d.dispose();
			}
			return { mbs: bytes / 1048576 / (ms / 1000), blocks };
		};
		const parse = best(0, 60, false);
		const windowed = best(0, 60, true);
		const all = best(0, -1, true);
		const single = best(4, 60, true);
		console.log(`  ${(mb + ' MB').padEnd(8)}${fmt(parse.mbs, 0).padStart(10)}${fmt(windowed.mbs, 0).padStart(18)}${fmt(all.mbs, 0).padStart(14)}${String(parse.blocks).padStart(10)}${fmt(single.mbs, 0).padStart(15)}`);
	}
}
