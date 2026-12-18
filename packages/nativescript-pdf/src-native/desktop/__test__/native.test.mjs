import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, rmSync, statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { decodePng, formFixture, layerPixels } from './fixtures.mjs';
import { load } from './load.mjs';

const pdf = load();
const { NSCPdfDocument, NSCPdfView, NSCPdfImage } = pdf;
const tmp = mkdtempSync(join(tmpdir(), 'nsc-pdf-'));
process.on('exit', () => rmSync(tmp, { recursive: true, force: true }));

const POINTS = 1;

function sample(pages = 3) {
	const doc = new NSCPdfDocument(POINTS, 'a4');
	for (let i = 0; i < pages; i++) {
		if (i > 0) doc.addPage();
		doc.fontSize = 18;
		doc.text(`Page ${i + 1} heading`, 40, 60);
		doc.fontSize = 11;
		doc.text(`The quick brown fox jumps over the lazy dog on page ${i + 1}.`, 40, 100);
		doc.setFillColor(30, 120, 220);
		doc.rect(40, 140, 200, 80, 1);
		doc.circle(400, 180, 40, 2);
	}
	return NSCPdfDocument.fromBytes(doc.save());
}

function inked(buffer) {
	let n = 0;
	for (let i = 0; i < buffer.length; i += 4) {
		if (buffer[i] < 200 || buffer[i + 1] < 200 || buffer[i + 2] < 200) n++;
	}
	return n;
}

test('module loads', () => {
	assert.match(pdf.version(), /\d+\.\d+/);
});

test('drawing round-trips through save and open', () => {
	const doc = sample(3);
	assert.equal(doc.pageCount, 3);
	const sizes = doc.pageSizes();
	assert.equal(sizes.length, 6);
	assert.ok(Math.abs(sizes[0] - 595.28) < 1 && Math.abs(sizes[1] - 841.89) < 1);
	assert.match(doc.pageText(1), /lazy dog on page 2/);
	assert.equal(doc.pageLabel(0) ?? null, null);
});

test('text options, images and page sizes', () => {
	const doc = new NSCPdfDocument(0, 'letter', true);
	assert.ok(doc.width > doc.height);
	const opts = new Float64Array(15);
	opts[0] = 1;
	opts[2] = 1;
	opts[3] = 15;
	opts[12] = 1;
	opts[13] = 1.15;
	doc.text('centered and rotated', 100, 50, opts);
	const rgba = new Uint8Array(4 * 4 * 4).fill(255);
	const image = NSCPdfImage.fromRgba(rgba, 4, 4);
	assert.equal(image.width, 4);
	doc.addPdfImage(image, 10, 10, 20, 20);
	doc.addPage('a5', null, null, false);
	assert.equal(doc.currentPage, 1);
	const reopened = NSCPdfDocument.fromBytes(doc.save());
	assert.equal(reopened.pageCount, 2);
	assert.match(reopened.pageText(0), /centered and rotated/);
});

test('table with hooks', () => {
	const doc = new NSCPdfDocument(POINTS);
	const pages = [];
	let cells = 0;
	const position = doc.table(
		JSON.stringify({
			head: [['Name', 'Qty']],
			body: Array.from({ length: 80 }, (_, i) => [`Item ${i}`, String(i)]),
			theme: 'grid',
			styles: { fontSize: 10, cellPadding: 4 },
		}),
		null,
		(page) => pages.push(page.index),
		(cell) => {
			cells++;
			if (cell.section === 'body' && cell.rowIndex === 0 && cell.columnIndex === 0) cell.content = 'Renamed';
			return !(cell.section === 'body' && cell.rowIndex === 1 && cell.columnIndex === 1);
		},
		null,
	);
	assert.equal(position.length, 2);
	assert.ok(doc.pageCount >= 2, 'table breaks across pages');
	assert.ok(pages.length >= 2);
	assert.ok(cells > 100);
	const text = NSCPdfDocument.fromBytes(doc.save()).pageText(0);
	assert.match(text, /Renamed/);
	assert.doesNotMatch(text, /Item 0\b/);
});

test('renderTile, thumbnails and async render', async () => {
	const doc = sample(1);
	const size = doc.renderedPageSize(0, 2);
	assert.deepEqual(size, [Math.round(595.28 * 2), Math.round(841.89 * 2)].map((v, i) => size[i]));
	const tile = new Uint8Array(256 * 256 * 4);
	doc.renderTile(0, 2, 80, 200, 256, 256, tile, null, 0, 0xffffffff);
	assert.ok(inked(tile) > 1000, 'tile over the filled rect has ink');
	const thumb = new Uint8Array(128 * 128 * 4);
	const [tw, th] = doc.renderThumbnail(0, 128, 128, thumb);
	assert.ok(th === 128 && tw < 128);
	const again = new Uint8Array(256 * 256 * 4);
	await doc.renderTileAsync(0, 2, 80, 200, 256, 256, again, null, 0, 0xffffffff);
	assert.deepEqual(again, tile);
});

test('search page and whole document', async () => {
	const doc = sample(12);
	const page = doc.searchPage(4, 'lazy dog', 0);
	assert.equal(page.matches.length / 4, 1);
	assert.ok(page.matches instanceof Uint32Array && page.rects instanceof Float32Array);
	assert.ok(page.rects.length >= 4);
	const batches = [];
	await new Promise((resolve) => {
		doc.search('page', 0, 3, (batch) => {
			batches.push(batch);
			if (batch.done) resolve();
		});
	});
	const last = batches.at(-1);
	assert.equal(last.pagesSearched, 12);
	assert.equal(last.totalMatches, 24);
	const order = batches.flatMap((b) => b.results.map((r) => r.pageIndex));
	assert.equal(order[0], 3);
	assert.equal(order.length, 12);
	const cased = doc.searchPage(0, 'PAGE', 1);
	assert.ok(Array.isArray(cased.matches) && Array.isArray(cased.rects), 'empty results are plain arrays');
	assert.deepEqual([cased.matches.length, cased.rects.length], [0, 0]);
});

test('search batches report every page', async () => {
	const doc = sample(6);
	const results = [];
	await new Promise((resolve) => {
		doc.search('page 3 heading', 0, 0, (batch) => {
			results.push(...batch.results);
			if (batch.done) resolve();
		});
	});
	assert.deepEqual(
		results.map((r) => r.pageIndex),
		[0, 1, 2, 3, 4, 5],
	);
	assert.deepEqual(
		results.map((r) => r.matches.length / 4),
		[0, 0, 1, 0, 0, 0],
	);
});

test('wrapped text bounds, JSON links and outline in points', () => {
	const doc = new NSCPdfDocument(0, 'a4');
	doc.fontSize = 12;
	doc.text('one two three four five six seven eight nine ten', 20, 30, new Float64Array([0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1.5, 40]));
	const lines = doc.lastTextBounds();
	assert.ok(lines.length / 4 >= 3);
	for (let i = 4; i < lines.length; i += 4) {
		assert.ok(lines[i + 1] > lines[i - 3]);
	}
	const size = doc.pageSize(0);
	assert.ok(Math.abs(size[0] - 595.28) < 0.5);
	doc.addUriLink(0, 40, 40, 200, 70, 'https://example.com/');
	doc.addPageLink(0, 40, 80, 200, 110, 0, 0, 100, null);
	doc.setOutline(JSON.stringify([{ title: 'Start', pageIndex: 0, x: 0, y: 100 }]));
	const reopened = NSCPdfDocument.fromBytes(doc.save());
	const links = JSON.parse(reopened.linksJson(0));
	const uri = links.find((l) => l.url === 'https://example.com/');
	assert.deepEqual(uri.rect, { x: 40, y: 40, width: 160, height: 30 });
	assert.equal(links.find((l) => l.destination)?.destination.page, 1);
	assert.equal(JSON.parse(reopened.linkAtJson(0, 100, 55)).url, 'https://example.com/');
	assert.equal(reopened.linkAtJson(0, 5, 5), null);
	const outline = JSON.parse(reopened.outlineJson());
	assert.equal(outline[0].title, 'Start');
	assert.equal(outline[0].destination.page, 1);
	assert.ok(Math.abs(outline[0].destination.y - (size[1] - 100)) < 0.5);
});

test('text geometry and selection helpers', () => {
	const doc = sample(1);
	const count = doc.charCount(0);
	assert.ok(count > 40);
	const boxes = doc.charBoxes(0);
	assert.equal(boxes.length, count * 4);
	const index = doc.charIndexAtPoint(0, 45, 95, 4);
	assert.ok(index >= 0);
	const word = doc.wordAt(0, index);
	assert.ok(word && word[1] > 0);
	assert.ok(doc.textRects(0, 0, 10).length >= 4);
	assert.match(doc.textInRect(0, 30, 40, 400, 110), /heading/);
});

test('links, outline and metadata', () => {
	const doc = sample(3);
	doc.addUriLink(0, 40, 40, 200, 70, 'https://example.com/');
	doc.addPageLink(0, 40, 80, 200, 110, 2, 0, 100, null);
	doc.setOutline(JSON.stringify([{ title: 'Start', page: 0, children: [{ title: 'Third', page: 2 }] }]));
	doc.setMetadata(JSON.stringify({ title: 'Desktop test', author: 'nsc', keywords: 'a,b' }));
	const reopened = NSCPdfDocument.fromBytes(doc.save());
	const links = reopened.pageLinks(0);
	assert.ok(links.some((l) => l.kind === 'uri' && l.uri === 'https://example.com/'));
	assert.ok(links.some((l) => l.kind === 'page' && l.pageIndex === 2));
	const hit = reopened.linkAtPoint(0, 100, 55);
	assert.equal(hit?.uri, 'https://example.com/');
	const outline = JSON.parse(reopened.outline());
	assert.equal(outline[0].title, 'Start');
	assert.equal(outline[0].children[0].pageIndex, 2);
	const meta = JSON.parse(reopened.metadata());
	assert.equal(meta.title, 'Desktop test');
	assert.equal(meta.author, 'nsc');
});

test('page editing, merge and split', () => {
	const doc = sample(4);
	doc.insertBlankPage(0, 300, 300);
	assert.equal(doc.pageCount, 5);
	doc.setPageRotation(1, 90);
	assert.equal(doc.pageRotation(1), 90);
	doc.movePages(new Uint32Array([4]), 0);
	assert.match(doc.pageText(0), /page 4\./);
	doc.removePage(1);
	assert.equal(doc.pageCount, 4);
	const part = doc.extractPages(new Uint32Array([0, 1]));
	assert.equal(part.pageCount, 2);
	doc.appendDocument(part);
	assert.equal(doc.pageCount, 6);
	doc.importPages(doc, new Uint32Array([0]), 0);
	assert.equal(doc.pageCount, 7);
	doc.reorderPages(new Uint32Array([6, 5, 4, 3, 2, 1, 0]));
	assert.equal(NSCPdfDocument.fromBytes(doc.save()).pageCount, 7);
});

test('encrypted save and reopen', async () => {
	const doc = sample(2);
	const path = join(tmp, 'secure.pdf');
	await doc.saveToPathAsync(path, { userPassword: 'user', ownerPassword: 'owner', algorithm: 'aes256', permissions: 4 });
	assert.throws(() => NSCPdfDocument.open(path));
	const opened = NSCPdfDocument.open(path, 'user');
	assert.ok(opened.isEncrypted);
	assert.match(opened.pageText(1), /page 2/);
	const plain = NSCPdfDocument.fromBytes(opened.save({ removeSecurity: true }));
	assert.equal(plain.isEncrypted, false);
	const async = await NSCPdfDocument.openAsync(path, 'owner');
	assert.equal(async.pageCount, 2);
	assert.ok(statSync(path).size > 1000);
});

function settle(view, limit = 400) {
	return new Promise((resolve, reject) => {
		let n = 0;
		const tick = () => {
			view.pump();
			if (view.pending === 0 && !view.loading) {
				view.present();
				view.pump();
				if (view.pending === 0) return resolve();
			}
			if (++n > limit) return reject(new Error(`view did not settle (${view.pending} pending)`));
			setTimeout(tick, 5);
		};
		tick();
	});
}

test('offscreen view: layout, tiles, zoom, paging, search and selection', async () => {
	const doc = sample(20);
	const view = new NSCPdfView('offscreen');
	const events = [];
	view.setEventHandler((e) => events.push(e));
	view.setViewport(400, 600, 2);
	view.setDocument(doc);
	assert.equal(view.pageCount, 20);
	await settle(view);
	const frame = view.renderFrame();
	assert.equal(frame.width, 800);
	assert.equal(frame.height, 1200);
	assert.ok(inked(frame.data) > 10000);
	const zoom = view.zoom;
	assert.ok(Math.abs(zoom - (400 - 16) / 595.28) < 0.01, `fit width zoom ${zoom}`);

	view.goToPage(10);
	await settle(view);
	assert.equal(view.currentPage, 10);
	assert.ok(events.some((e) => e.type === 'pageChanged' && e.page === 10));

	view.zoomTo(zoom * 2, 200, 300);
	await settle(view);
	assert.ok(Math.abs(view.zoom - zoom * 2) < 1e-3);
	assert.ok(events.some((e) => e.type === 'zoomChanged'));
	assert.ok(view.contentWidth > 700);

	view.search('lazy dog', 0);
	await new Promise((resolve, reject) => {
		const timeout = setTimeout(() => reject(new Error('search timeout')), 5000);
		const t = setInterval(() => {
			view.pump();
			if (events.some((e) => e.type === 'searchDone')) {
				clearInterval(t);
				clearTimeout(timeout);
				resolve();
			}
		}, 5);
	});
	const [total] = view.searchState();
	assert.equal(total, 20);
	assert.ok(view.searchNext());
	assert.ok(events.some((e) => e.type === 'searchMatch'));

	view.setFitMode('width');
	view.goToPage(0);
	await settle(view);
	view.selectPage(0);
	assert.match(view.selectedText, /lazy dog on page 1/);
	assert.ok(view.selectionRects().length >= 4);
	view.clearSelection();
	assert.equal(view.selectedText, '');

	view.setScrollDirection('horizontal');
	view.pagingEnabled = true;
	view.scrollBy(150, 0);
	const snap = view.snapTarget();
	assert.ok(snap && snap[0] >= 0);
	const stats = view.stats();
	assert.ok(stats[0] > 0 && stats[1] <= 192 * 1024 * 1024);
	view.dispose();
});

test('view loads files asynchronously', async () => {
	const path = join(tmp, 'load.pdf');
	sample(5).saveToPath(path);
	const view = new NSCPdfView('offscreen');
	const loaded = new Promise((resolve, reject) => {
		view.setEventHandler((e) => {
			if (e.type === 'loaded') resolve(e);
			if (e.type === 'error') reject(new Error(e.text));
		});
	});
	view.setViewport(300, 300, 1);
	view.loadFile(path);
	const timer = setInterval(() => view.pump(), 5);
	const e = await loaded;
	clearInterval(timer);
	assert.equal(e.count, 5);
	assert.equal(view.document.pageCount, 5);
	const failed = new Promise((resolve) => view.setEventHandler((ev) => ev.type === 'error' && resolve(ev)));
	view.loadFile(join(tmp, 'missing.pdf'));
	const t2 = setInterval(() => view.pump(), 5);
	await failed;
	clearInterval(t2);
	view.dispose();
});

test('empty geometry comes back as plain arrays', () => {
	const doc = new NSCPdfDocument(POINTS, 'a4');
	doc.addPage();
	const blank = NSCPdfDocument.fromBytes(doc.save());
	for (const value of [blank.charBoxes(0), blank.wordBoxes(0), blank.textRects(0, 0, 0)]) {
		assert.ok(Array.isArray(value) && value.length === 0, String(value));
	}
	assert.ok(blank.pageSizes() instanceof Float32Array);
	assert.ok(Array.isArray(blank.lastTextBounds()));
	const view = new NSCPdfView('offscreen');
	const { matches, rects } = view.searchMatches();
	assert.ok(Array.isArray(matches) && Array.isArray(rects) && matches.length === 0 && rects.length === 0);
	assert.ok(Array.isArray(view.selectionRects()));
	view.dispose();
});

test('annotations and form fields render independently', async () => {
	const doc = NSCPdfDocument.fromBytes(formFixture());
	const thumb = (flags) => {
		const buffer = new Uint8Array(612 * 792 * 4);
		doc.renderThumbnail(0, 612, 792, buffer, 0, 0xffffffff, flags);
		return layerPixels(buffer);
	};
	const none = thumb(0);
	const annotations = thumb(1);
	const forms = thumb(32);
	const both = thumb(33);
	assert.deepEqual([none.green, none.blue], [0, 0]);
	assert.ok(annotations.blue > 5000 && annotations.green === 0, JSON.stringify(annotations));
	assert.ok(forms.green > 5000 && forms.blue === 0, JSON.stringify(forms));
	assert.ok(both.green > 5000 && both.blue > 5000, JSON.stringify(both));
	const png = (annotations, forms) => layerPixels(decodePng(doc.renderPage(0, 1, null, null, annotations, null, forms)).data);
	assert.ok(png(true, true).green > 5000, 'renderPage draws widgets by default');
	assert.equal(png(true, false).green, 0);
	assert.equal(png(false, true).blue, 0);
	const async = layerPixels(decodePng(await doc.renderPageAsync(0, 1, null, null, false, null, false)).data);
	assert.deepEqual([async.green, async.blue], [0, 0]);
});

test('view toggles: zoom, scroll, double tap, copy, highlights and layers', async () => {
	const view = new NSCPdfView('offscreen');
	for (const name of ['zoomEnabled', 'doubleTapZoomEnabled', 'scrollEnabled', 'copyEnabled', 'searchHighlightsEnabled', 'annotationsEnabled', 'formsEnabled']) {
		assert.equal(view[name], true, name);
	}
	view.setViewport(400, 600, 1);
	view.setDocument(NSCPdfDocument.fromBytes(formFixture()));
	await settle(view);
	const all = layerPixels(view.renderFrame().data);
	assert.ok(all.green > 1000 && all.blue > 1000, JSON.stringify(all));
	view.setLayers(false, true);
	assert.deepEqual([view.annotationsEnabled, view.formsEnabled], [false, true]);
	await settle(view);
	const formsOnly = layerPixels(view.renderFrame().data);
	assert.ok(formsOnly.green > 1000 && formsOnly.blue === 0, JSON.stringify(formsOnly));
	view.setLayers(true, false);
	await settle(view);
	const annotationsOnly = layerPixels(view.renderFrame().data);
	assert.ok(annotationsOnly.blue > 1000 && annotationsOnly.green === 0, JSON.stringify(annotationsOnly));

	const fit = view.zoom;
	view.zoomEnabled = false;
	view.zoomTo(fit * 2);
	assert.ok(Math.abs(view.zoom - fit * 2) < 1e-3, 'zoomTo works with zoom disabled');
	view.zoomTo(fit);
	assert.ok(view.doubleTapZoom(200, 300));
	assert.ok(Math.abs(view.zoom - fit * 2.5) < 1e-3, `double tap zooms in: ${view.zoom}`);
	assert.ok(view.doubleTapZoom(200, 300));
	assert.ok(Math.abs(view.zoom - fit) < 1e-3, 'double tap returns to fit');
	view.doubleTapZoomEnabled = false;
	assert.equal(view.doubleTapZoom(200, 300), false);
	assert.ok(Math.abs(view.zoom - fit) < 1e-3);

	view.scrollEnabled = false;
	view.copyEnabled = false;
	assert.deepEqual([view.scrollEnabled, view.copyEnabled, view.zoomEnabled], [false, false, false]);
	view.dispose();

	const doc = sample(2);
	const searching = new NSCPdfView('offscreen');
	const events = [];
	searching.setEventHandler((e) => events.push(e));
	searching.setViewport(400, 600, 1);
	searching.setDocument(doc);
	await settle(searching);
	const before = searching.renderFrame().data.slice();
	searching.search('quick brown fox', 0);
	for (let i = 0; i < 400 && !events.some((e) => e.type === 'searchDone'); i++) {
		searching.pump();
		await new Promise((resolve) => setTimeout(resolve, 5));
	}
	await settle(searching);
	const highlighted = searching.renderFrame().data.slice();
	assert.notDeepEqual(highlighted, before, 'matches are highlighted');
	searching.searchHighlightsEnabled = false;
	await settle(searching);
	assert.deepEqual(searching.renderFrame().data, before, 'highlights off draws no matches');
	assert.equal(searching.searchState()[0], 2, 'the search itself is kept');
	searching.dispose();
});
