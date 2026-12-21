import { test } from 'node:test';
import assert from 'node:assert/strict';
import { load } from './load.mjs';
import { setFlagsFromString } from 'node:v8';
import { runInNewContext } from 'node:vm';
import './ts-resolve.mjs';

const { DocumentFlags, MarkdownDocument } = await import('../../../desktop/ops.ts');
const { ComposerMark } = await import('../../../schema.ts');

const FLAG_UTF8 = DocumentFlags.UTF8;

const md = load();
const bench = typeof md.corpus === 'function';
const needsBench = bench ? false : 'needs a bench build (FEATURES=bench ./build.sh macos)';

const SAMPLES = [
	'# Title\n\nSome **bold** and *it* and `code` with [link](https://x.y).\n',
	'Para\n---\n\n- a\n- b\n\n  continued\n- c\n',
	'1. one\n2. two\n   - nested **x**\n3. three\n\n> quote\n> more\n\n> [!NOTE]\n> alert\n',
	'```rust\nfn main() {\n    println!("hi");\n}\n```\n\nafter\n',
	'| a | b |\n| :-- | --: |\n| 1 | **2** |\n| 3 | 4 |\n\ntext\n',
	'See [ref] and [^1].\n\n[ref]: https://example.com "T"\n\n[^1]: Footnote text.\n',
	'- [x] done\n- [ ] todo\n\n***\n\n$$\nx^2\n$$\n\nInline $a+b$ math 🚀 emoji ✅.\n',
	'<div>\nhtml block\n</div>\n\nline<br>break and <b>bold</b>\n',
	'- \n- item\n\nend',
	'Great question 🚀✅ — here\'s the plan 💡: **ship it** 🔥👍 [docs](https://例え.jp "タイトル")\n',
];

/** 2..12 UTF-16 units per token, never splitting a surrogate pair. */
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
		out.push(text.slice(i, e));
		i = e;
	}
	return out;
}

function plain(blocks) {
	return blocks.map((b) => ({
		kind: b.kind,
		level: b.level,
		flags: b.flags,
		size: b.size,
		lines: b.lines,
		containers: Array.from(b.containers),
		content: b.content && {
			text: b.content.text,
			runs: Array.from(b.content.runs),
			urls: b.content.urls,
			titles: b.content.titles,
			lang: b.content.lang,
			table: b.content.table && {
				aligns: Array.from(b.content.table.aligns),
				headRows: b.content.table.headRows,
				rows: b.content.table.rows,
				cells: Array.from(b.content.table.cells),
			},
		},
	}));
}

function oneShot(text, flags = 0) {
	const d = new MarkdownDocument(md, -1, flags);
	d.setText(text, true);
	d.flush();
	return plain(d.blocks);
}

function streamed(toks, frame, flags = 0) {
	const d = new MarkdownDocument(md, -1, flags);
	toks.forEach((t, i) => {
		d.append(t);
		if (i % frame === 0) {
			d.flush();
			assert.equal(d.blocks.length, d.length);
		}
	});
	d.finish();
	d.flush();
	return plain(d.blocks);
}

test('samples: streamed equals one-shot (UTF-16 and UTF-8 output)', () => {
	for (const flags of [0, FLAG_UTF8]) {
		for (const s of SAMPLES) {
			const a = oneShot(s, flags);
			for (let seed = 1; seed < 12; seed++) {
				for (const frame of [1, 3]) assert.deepEqual(streamed(tokens(s, seed), frame, flags), a);
			}
			assert.deepEqual(streamed(Array.from(s), 1, flags), a);
		}
	}
});

test('UTF-16 runs index the JS string; UTF-8 runs index its bytes', () => {
	const text = 'Go 🚀 **bold** é';
	const [u16] = oneShot(text);
	const [u8] = oneShot(text, FLAG_UTF8);
	const r16 = u16.content.runs;
	assert.equal(u16.content.text.slice(r16[0], r16[1]), 'bold');
	const bytes = new TextEncoder().encode(u8.content.text);
	assert.equal(new TextDecoder().decode(bytes.subarray(u8.content.runs[0], u8.content.runs[1])), 'bold');
});

test('growing blocks arrive as appends and still equal one-shot', () => {
	const unit = 'Some 🚀 **bold** text, [a link](https://x.y/é) and `code` — 日本語 *now* ✅ ';
	const para = unit.repeat(300);
	const code = '```js\n' + Array.from({ length: 120 }, (_, i) => `const v${i} = "é${i}"; // 🚀`).join('\n') + '\n```\n';
	for (const flags of [0, FLAG_UTF8]) {
		for (const text of [para, '# Head\n\n' + para + '\n\nafter\n', code]) {
			const d = new MarkdownDocument(md, -1, flags);
			let appends = 0;
			const listener = { onAppended: () => appends++ };
			tokens(text, 7).forEach((t, i) => {
				d.append(t);
				if (i % 3 === 0) d.flush(listener);
			});
			d.finish();
			d.flush(listener);
			assert.ok(appends > 0);
			assert.deepEqual(plain(d.blocks), oneShot(text, flags));
		}
	}
});

test('corpus: streamed equals one-shot', { skip: needsBench }, () => {
	for (const [kind, bytes] of [[0, 120_000], [1, 40_000], [2, 20_000]]) {
		const text = md.corpus(7, bytes, kind);
		const a = oneShot(text);
		assert.ok(a.length > (kind === 0 ? 100 : 0));
		assert.deepEqual(streamed(tokens(text, 3), 4), a);
		assert.deepEqual(streamed(tokens(text, 5), 7, FLAG_UTF8), oneShot(text, FLAG_UTF8));
	}
});

test('streaming with the window on the tail, then widening it, equals one-shot', { skip: needsBench }, () => {
	const text = md.corpus(9, 60_000, 0);
	const d = new MarkdownDocument(md);
	tokens(text, 4).forEach((t, i) => {
		d.append(t);
		if (i % 4 === 3) {
			d.setWindow(Math.max(0, d.length - 40), -1);
			d.flush();
		}
	});
	d.finish();
	d.setWindow(0, -1);
	d.flush();
	assert.deepEqual(plain(d.blocks), oneShot(text));
});

function sampleDoc(blocks) {
	let s = '';
	for (let i = 0; i < blocks; i++) s += `Paragraph ${i} with *style* ${i}.\n\n`;
	return s;
}

test('window: content only for blocks inside it, resent after leaving it', () => {
	const d = new MarkdownDocument(md);
	d.setWindow(0, 10);
	d.setText(sampleDoc(100));
	const seen = [];
	const listener = { onContent: (at) => seen.push(at) };
	d.flush(listener);
	assert.equal(d.blocks.length, 100);
	assert.equal(d.length, 100);
	assert.deepEqual(seen, [0, 1, 2, 3, 4, 5, 6, 7, 8, 9]);
	assert.equal(d.blocks[10].content, null);
	assert.equal(d.blocks[3].content.text, 'Paragraph 3 with style 3.');

	seen.length = 0;
	d.setWindow(5, 20);
	d.flush(listener);
	assert.deepEqual(seen, [10, 11, 12, 13, 14, 15, 16, 17, 18, 19]);

	seen.length = 0;
	d.setWindow(0, 10);
	d.flush(listener);
	assert.deepEqual(seen, [0, 1, 2, 3, 4]);

	seen.length = 0;
	d.setWindow(95, -1);
	d.append('Paragraph 100.\n\nParagraph 101.');
	d.flush(listener);
	assert.deepEqual(seen, [95, 96, 97, 98, 99, 100, 101]);
	assert.equal(d.blocks[101].content.text, 'Paragraph 101.');

	seen.length = 0;
	assert.equal(d.flush(listener), 0);
	assert.deepEqual(seen, []);
});

test('the op buffer grows by generation and old views stay valid', () => {
	const d = new MarkdownDocument(md);
	d.setText('small');
	d.flush();
	const first = md.buffer(d.handle);
	const gen = d.generation;
	d.setText(sampleDoc(20_000));
	const len = d.flush();
	assert.ok(len > first.byteLength);
	assert.notEqual(d.generation, gen);
	assert.ok(md.buffer(d.handle).byteLength >= len);
	assert.equal(new Uint8Array(first)[0], 1);
	assert.equal(d.blocks.length, 20_000);
	assert.equal(d.blocks[19_999].content.text, 'Paragraph 19999 with style 19999.');
});

test('clear, setText(finished = false), append(text, false) and commit', () => {
	const d = new MarkdownDocument(md);
	d.setText('# one\n\ntwo', false);
	d.flush();
	assert.equal(d.blocks.length, 2);
	assert.ok(d.blocks[1].flags & 1, 'last block stays open until finish');
	d.clear();
	d.flush();
	assert.equal(d.blocks.length, 0);
	d.append('# a\n\n', false);
	assert.equal(d.length, 0);
	d.commit();
	assert.equal(d.length, 1);
	d.finish();
	d.flush();
	assert.equal(d.blocks[0].content.text, 'a');
});

test('append handles emoji, lone surrogates, NUL and null', () => {
	const d = new MarkdownDocument(md);
	d.append('a🚀b');
	d.append('\ud83d');
	d.append('x\u0000y');
	d.append(null);
	d.append(undefined);
	d.append('');
	d.finish();
	d.flush();
	assert.equal(d.blocks.length, 1);
	const text = d.blocks[0].content.text;
	assert.ok(text.startsWith('a🚀b\ufffdx'), JSON.stringify(text));
	assert.throws(() => d.append(42), TypeError);
});

test('surrogate pairs split across appends are joined', () => {
	const text = `a 🚀 b ✅ c 🙂🙂 \ufffd d\n\n| x | 🚧 |\n|---|---|\n| 🦀 | y |\n\n${'long '.repeat(20)}🔥 end\n`;
	const one = new MarkdownDocument(md);
	one.setText(text, true);
	one.flush();
	const want = one.blocks.map((b) => b.content?.text);
	for (let size = 1; size <= 9; size++) {
		const d = new MarkdownDocument(md);
		for (let i = 0; i < text.length; i += size) d.append(text.slice(i, i + size));
		d.finish();
		d.flush();
		assert.deepEqual(d.blocks.map((b) => b.content?.text), want, `chunk size ${size}`);
	}
	const d = new MarkdownDocument(md);
	d.setText('x \ud83d', false);
	d.append('\ude80 y');
	d.finish();
	d.flush();
	assert.equal(d.blocks[0].content.text, 'x 🚀 y');
});

test('long appends past the scratch capacity and setText reuse', () => {
	const d = new MarkdownDocument(md);
	const big = 'word '.repeat(50_000) + '🚀'.repeat(10_000);
	d.append('x'.repeat(255));
	d.append('y'.repeat(256));
	d.append(big);
	d.append(big);
	d.finish();
	d.flush();
	assert.equal(d.blocks[0].content.text, ('x'.repeat(255) + 'y'.repeat(256) + big + big).trimEnd());
	d.setText('é'.repeat(100_000));
	d.flush();
	assert.equal(d.blocks[0].content.text, 'é'.repeat(100_000));
});

test('handles: invalid, disposed and owner-less calls throw', () => {
	const d = new MarkdownDocument(md);
	d.setText('# x');
	d.flush();
	d.dispose();
	d.dispose();
	assert.throws(() => d.length, TypeError);
	assert.throws(() => d.flush(), TypeError);
	assert.throws(() => md.length(12345), TypeError);
	assert.throws(() => md.length('nope'), TypeError);
	assert.throws(() => md.create(), TypeError);
	const e = new MarkdownDocument(md);
	assert.notEqual(e.handle, d.handle, 'a reused slot gets a new generation');
	assert.equal(e.length, 0);
});

test('documents are freed when their owner is collected', async () => {
	setFlagsFromString('--expose-gc');
	const gc = runInNewContext('gc');
	let owner = {};
	const handle = md.create(owner);
	md.setText(handle, 'x'.repeat(1 << 20));
	assert.equal(md.length(handle), 1);
	owner = null;
	for (let i = 0; i < 10; i++) {
		gc();
		await new Promise((r) => setImmediate(r));
		try {
			md.length(handle);
		} catch {
			return;
		}
	}
	assert.fail('document still alive after its owner was collected');
});

test('constructor flags and extensions', () => {
	assert.equal(md.FLAG_UTF8, FLAG_UTF8);
	const d = new MarkdownDocument(md, 0, FLAG_UTF8 | md.FLAG_SINGLE_THREAD | md.FLAG_NO_REPAIR);
	d.setText('| a |\n| - |\n| 1 |\n\n~~x~~');
	d.flush();
	assert.ok(d.blocks.every((b) => b.kind !== 5), 'tables off with extensions 0');
});

test('ingress variants agree', { skip: needsBench }, () => {
	const h = md.create({});
	const enc = new TextEncoder();
	const strings = ['', 'a', 'ascii only text', 'x'.repeat(59), 'x'.repeat(60), 'x'.repeat(61), 'é'.repeat(30), '🚀'.repeat(15), 'x'.repeat(58) + '🚀', 'é ü 中文 🙂🙂 x', 'x'.repeat(5000), '🚀'.repeat(3000), 'mixed é'.repeat(900), 'a\ud800b', 'nul\0inside', '\udc00 trailing \ud83d'];
	for (const s of strings) {
		const expect = s.replaceAll(/[\ud800-\udfff](?![\udc00-\udfff])/gu, '\ufffd');
		for (const m of ['pushDefault', 'pushWhole', 'pushUtf8', 'pushUtf8Trusted', 'pushUtf8Sized', 'pushUtf16EncodingRs']) {
			for (const lead of ['', 'y'.repeat(100), 'z'.repeat(300)]) {
				md.resetSource(h);
				md[m](h, lead);
				md[m](h, s);
				assert.equal(md.source(h), lead + expect, `${m} ${JSON.stringify(s.slice(0, 20))}`);
			}
		}
		md.resetSource(h);
		const u8 = new Uint8Array(md.staging(h, s.length * 3));
		md.commitStaged(h, enc.encodeInto(s, u8).written);
		assert.equal(md.source(h), expect);
	}
	md.resetSource(h);
	md.pushLatin1(h, 'Ł');
	assert.equal(md.source(h), 'A', 'latin1 truncates U+0141 to its low byte');
	md.dispose(h);
});

test('composer: highlights, edits incrementally and runs commands', () => {
	const c = new md.MarkdownComposer();
	const SYNTAX = ComposerMark.SYNTAX;
	let r = c.set('make 🚀 **bold**');
	assert.equal(r[0], 3);
	const spans = Array.from(r.subarray(5));
	assert.deepEqual(spans.slice(0, 3), [8, 10, SYNTAX | 1]);
	assert.deepEqual(spans.slice(4, 7), [10, 14, 1]);
	r = c.edit(16, 16, ' now', 20);
	assert.equal(r[0], 3);
	assert.equal(r[1] + r[2], 3);
	assert.equal(c.edit(0, 0, 'x', 99), null);
	c.set('make 🚀 **bold** now');
	const ed = c.command(10, 14, 1);
	assert.deepEqual(ed, { start: 8, end: 16, text: 'bold', selStart: 8, selEnd: 12 });
	c.set('- a\n');
	assert.deepEqual(c.command(4, 4, 12), { start: 4, end: 4, text: '- ', selStart: 6, selEnd: 6 });
	assert.equal(c.markdown, '- a\n');
});
