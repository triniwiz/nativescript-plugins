// node bench/bench.mjs [pages]
import { mkdtempSync, rmSync, statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { performance } from 'node:perf_hooks';
import { load } from '../__test__/load.mjs';

const { NSCPdfDocument, NSCPdfView } = load();
const PAGES = Number(process.argv[2] ?? 2000);
const dir = mkdtempSync(join(tmpdir(), 'nsc-pdf-bench-'));
const path = join(dir, 'large.pdf');
const results = [];

function record(name, ms, extra = '') {
	results.push({ name, ms: Number(ms.toFixed(1)), extra });
}

async function time(name, fn, extra) {
	const start = performance.now();
	const value = await fn();
	record(name, performance.now() - start, typeof extra === 'function' ? extra(value) : extra ?? '');
	return value;
}

const LINES = [
	'Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor incididunt.',
	'Ut enim ad minim veniam, quis nostrud exercitation ullamco laboris nisi ut aliquip ex ea.',
	'Duis aute irure dolor in reprehenderit in voluptate velit esse cillum dolore eu fugiat.',
];

await time('generate', () => {
	const base = new NSCPdfDocument(1, 'a4');
	for (let i = 0; i < 20; i++) {
		if (i) base.addPage();
		base.fontSize = 16;
		base.text(`Chapter ${i + 1}`, 50, 60);
		base.fontSize = 10;
		for (let l = 0; l < 30; l++) base.text(LINES[l % 3], 50, 100 + l * 20);
		if (i === 7) base.text('needle', 50, 720);
		base.setFillColor(200, 220, 255);
		base.rect(50, 760, 495, 30, 1);
	}
	const doc = NSCPdfDocument.fromBytes(base.save());
	while (doc.pageCount < PAGES) doc.appendDocument(doc);
	doc.removePages(PAGES, doc.pageCount - PAGES);
	doc.saveToPath(path);
}, `${PAGES} pages (20 drawn pages, doubled with appendDocument), 31 text runs each`);
record('file size', 0, `${(statSync(path).size / 1048576).toFixed(1)} MB`);

const doc = await time('open (sync)', () => NSCPdfDocument.open(path));
await time('open (async)', () => NSCPdfDocument.openAsync(path));
await time('pageSizes', () => doc.pageSizes(), (s) => `${s.length / 2} pages`);

const tile = new Uint8Array(512 * 512 * 4);
const tileCount = 64;
await time(`renderTile 512² @2x, first pages`, () => {
	for (let i = 0; i < tileCount; i++) doc.renderTile(Math.floor(i / 8), 2, (i % 2) * 512, (Math.floor(i / 2) % 4) * 512, 512, 512, tile, null, 1, 0xffffffff);
}, `${tileCount} tiles`);
await time(`renderTile 512² @2x, random pages`, () => {
	for (let i = 0; i < tileCount; i++) doc.renderTile((i * 7919) % PAGES, 2, 0, 0, 512, 512, tile, null, 1, 0xffffffff);
}, `${tileCount} tiles (cold pages)`);
await time('renderTileAsync x64 (concurrent)', () => Promise.all(Array.from({ length: tileCount }, (_, i) => doc.renderTileAsync((i * 31) % PAGES, 1.5, 0, 0, 512, 512, new Uint8Array(512 * 512 * 4), null, 1, 0xffffffff))));
const thumb = new Uint8Array(160 * 160 * 4);
await time('renderThumbnail 160² x100', () => {
	for (let i = 0; i < 100; i++) doc.renderThumbnail(i * 13 % PAGES, 160, 160, thumb);
});

await time('search "needle" (all pages)', () => new Promise((resolve) => {
	let first = -1;
	const start = performance.now();
	doc.search('needle', 0, 0, (b) => {
		if (first < 0 && b.totalMatches > 0) first = performance.now() - start;
		if (b.done) resolve({ total: b.totalMatches, first });
	});
}), (r) => `${r.total} matches, first batch after ${r.first.toFixed(1)} ms`);
await time('search "dolor" (all pages)', () => new Promise((resolve) => {
	doc.search('dolor', 0, 0, (b) => b.done && resolve(b.totalMatches));
}), (n) => `${n} matches`);
await time('searchPage x200', () => {
	for (let i = 0; i < 200; i++) doc.searchPage(i * 9 % PAGES, 'ipsum', 0);
});

const view = new NSCPdfView('offscreen');
view.setViewport(800, 1000, 2);
await time('view loadFile → loaded', () => new Promise((resolve, reject) => {
	view.setEventHandler((e) => (e.type === 'loaded' ? resolve() : e.type === 'error' && reject(new Error(e.text))));
	view.loadFile(path);
	const t = setInterval(() => { if (!view.loading) clearInterval(t); view.pump(); }, 1);
}));
async function settle() {
	for (;;) {
		view.pump();
		view.present();
		if (view.pending === 0) return;
		await new Promise((r) => setTimeout(r, 1));
	}
}
await time('view first frame (1600x2000 px)', settle);
await time('view goToPage(1500) → settled', () => { view.goToPage(1500); return settle(); });
await time('view zoomTo(3x) → settled', () => { view.zoomTo(view.zoom * 3); return settle(); });
await time('view fling: 200 scroll steps', async () => {
	for (let i = 0; i < 200; i++) {
		view.scrollBy(0, 400);
		view.pump();
		view.present();
	}
	await settle();
}, () => `stats ${view.stats().map((v, i) => (i % 2 ? (v / 1048576).toFixed(0) + 'MB' : v)).join(' ')}`);
await time('view search "needle"', () => new Promise((resolve) => {
	view.search('needle', 0);
	const t = setInterval(() => {
		view.pump();
		const [total, , done] = view.searchState();
		if (done === 1) {
			clearInterval(t);
			resolve(total);
		}
	}, 1);
}), (n) => `${n} matches`);
view.dispose();

await time('save (buffer)', () => doc.save(), (b) => `${(b.length / 1048576).toFixed(1)} MB`);
await time('saveToPathAsync', () => doc.saveToPathAsync(join(dir, 'copy.pdf')));
doc.setPageRotation(5, 90);
await time('save incremental after edit', () => doc.save({ incremental: true }), (b) => `${(b.length / 1048576).toFixed(1)} MB`);
await time('save aes256', () => doc.save({ userPassword: 'u', ownerPassword: 'o', algorithm: 'aes256' }), (b) => `${(b.length / 1048576).toFixed(1)} MB`);

rmSync(dir, { recursive: true, force: true });
console.table(results);
