import { test } from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { deflateSync } from 'node:zlib';
import { decodePng, formFixture, layerPixels } from './fixtures.mjs';
import { loadLayer } from './layer.mjs';
import { load } from './load.mjs';

const Native = load();
const nodePath = process.env.PDF_NODE ?? new URL('../target/node/pdf.node', import.meta.url).pathname;
let layer;
try {
	layer = loadLayer(nodePath);
} catch (e) {
	test('desktop JS layer', { skip: `desktop layer did not load (${e.message})` }, () => {});
}
const tmp = mkdtempSync(join(tmpdir(), 'nsc-pdf-layer-test-'));
process.on('exit', () => rmSync(tmp, { recursive: true, force: true }));

function png(width, height, rgb) {
	const crc = (buf) => {
		let c = ~0;
		for (const b of buf) {
			c ^= b;
			for (let k = 0; k < 8; k++) c = c & 1 ? (c >>> 1) ^ 0xedb88320 : c >>> 1;
		}
		return ~c >>> 0;
	};
	const chunk = (type, data) => {
		const out = Buffer.alloc(12 + data.length);
		out.writeUInt32BE(data.length, 0);
		out.write(type, 4, 'ascii');
		data.copy(out, 8);
		out.writeUInt32BE(crc(out.subarray(4, 8 + data.length)), 8 + data.length);
		return out;
	};
	const ihdr = Buffer.alloc(13);
	ihdr.writeUInt32BE(width, 0);
	ihdr.writeUInt32BE(height, 4);
	ihdr[8] = 8;
	ihdr[9] = 2;
	const raw = Buffer.alloc((width * 3 + 1) * height);
	for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) raw.set(rgb, y * (width * 3 + 1) + 1 + x * 3);
	return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', ihdr), chunk('IDAT', deflateSync(raw)), chunk('IEND', Buffer.alloc(0))]);
}

if (layer) {
	const { PDFDocument, PdfImage, PDFViewDesktop, core } = layer;

	test('PDFDocument drawing, fonts from the VFS and images', () => {
		const doc = new PDFDocument({ units: 'points' });
		doc.setFontSize(14).text('Layer heading', 40, 60, { align: 'left', angle: 0, lineHeightFactor: 1.2 });
		const font = '/System/Library/Fonts/Supplemental/Arial.ttf';
		if (existsSync(font)) {
			doc.addFileToVFS('Arial.ttf', readFileSync(font).toString('base64'));
			assert.ok(doc.existsFileInVFS('Arial.ttf'));
			doc.addFont('Arial.ttf', 'Arial', 'normal').setFont('Arial', 'normal').text('Embedded font text', 40, 90);
		}
		const image = png(8, 8, [220, 30, 30]);
		doc.addImage(image.toString('base64'), 'PNG', 40, 120, 40, 40);
		doc.addImage(new Uint8Array(image), 100, 120, 40, 40);
		doc.addImage(new core.ImageSource(image.toString('base64')), 160, 120, 40, 40);
		const pdfImage = PdfImage.from(new Uint8Array(image));
		assert.equal(pdfImage.width, 8);
		doc.addImage(pdfImage, 220, 120, 40, 40);
		doc.setFillColor(0, 128, 0).rect(40, 200, 100, 40, 'F').roundedRect(160, 200, 100, 40, 8, 8, 'DF').ellipse(320, 220, 40, 20).circle(420, 220, 20, 'FD');
		doc.addPage('a5', 'landscape');
		assert.equal(doc.count(), 2);
		assert.ok(doc.width > doc.getHeight());
		const path = join(tmp, 'layer.pdf');
		assert.equal(doc.saveSync(path), true);
		const back = Native.NSCPdfDocument.open(path);
		assert.match(back.pageText(0), /Layer heading/);
		if (existsSync(font)) assert.match(back.pageText(0), /Embedded\sfont\stext/);
	});

	test('PDFDocument table options and hooks', async () => {
		const doc = new PDFDocument({ units: 'points' });
		const pages = [];
		doc.willDrawPage = (data) => pages.push(data.index);
		doc.willDrawCell = (data) => {
			if (data.section === 'head' && data.columnIndex === 1) data.content = 'Amount';
			return !(data.section === 'body' && data.rowIndex === 2);
		};
		const position = doc.table({
			head: [['Item', 'Qty']],
			body: [['a', '1'], [{ content: 'b', colSpan: 1, style: { fontStyle: 'bold', fillColor: [255, 240, 200] } }, '2'], ['hidden', '3']],
			foot: [['Total', '6']],
			theme: 'grid',
			styles: { cellPadding: [4, 6], fontSize: 10, lineColor: 120 },
			columnStyles: { 1: { horizontalAlign: 'right', cellWidth: 80 } },
			margin: 20,
			startY: 100,
			pageBreak: 'auto',
			showFoot: 'lastPage',
		});
		assert.ok(position.y > 100);
		assert.deepEqual(pages, [0]);
		const path = join(tmp, 'table.pdf');
		await doc.save(path);
		const text = Native.NSCPdfDocument.open(path).pageText(0);
		assert.match(text, /Amount/);
		assert.match(text, /Total/);
		assert.doesNotMatch(text, /hidden/);
	});

	function sample(pages = 4) {
		const doc = new PDFDocument({ units: 'points' });
		for (let i = 0; i < pages; i++) {
			if (i) doc.addPage();
			doc.setFontSize(16).text(`Page ${i + 1} needle text`, 40, 60);
		}
		return doc;
	}

	test('PDFDocument: open, page operations and 1-based pages', async () => {
		const path = join(tmp, 'pages.pdf');
		sample(4).saveSync(path);
		const doc = PDFDocument.openSync(path);
		assert.equal(doc.pageCount, 4);
		assert.equal(doc.currentPage, 1);
		doc.setPage(3);
		assert.equal(doc.currentPage, 3);
		const a4 = doc.getPageSize(1);
		assert.ok(Math.abs(a4.width - 210) < 0.5 && Math.abs(a4.height - 297) < 0.5, `opened documents default to mm: ${JSON.stringify(a4)}`);
		assert.match(doc.getText(2), /Page 2 needle/);
		doc.insertPage(2, 'a5', 'landscape');
		assert.equal(doc.pageCount, 5);
		const a5 = doc.getPageSize(2);
		assert.ok(a5.width > a5.height);
		doc.deletePage(2);
		assert.match(doc.getText(2), /Page 2/);
		doc.movePages([4], 1);
		assert.match(doc.getText(1), /Page 4/);
		doc.setPageRotation(1, 90);
		assert.equal(doc.getPageRotation(1), 90);
		doc.deletePages(3, 2);
		assert.equal(doc.pageCount, 2);
		const other = await PDFDocument.fromBuffer(readFileSync(path));
		doc.importPages(other, [2, 3], 1);
		assert.equal(doc.pageCount, 4);
		assert.match(doc.getText(1), /Page 2/);
		doc.append(other);
		assert.equal(doc.pageCount, 8);
		const extracted = doc.extractPages([8, 1]);
		assert.equal(extracted.pageCount, 2);
		assert.match(extracted.getText(1), /Page 4/);
		const opened = await PDFDocument.open(path, undefined, { units: 'mm' });
		assert.equal(opened.native.units, 0);
		assert.equal(opened.getPageLabel(1), null);
		opened.close();
		assert.equal(opened.native.closed, true);
	});

	test('PDFDocument: links, outline and properties', () => {
		const doc = sample(3);
		doc.setPage(1);
		doc.link(40, 100, 200, 40, { page: 3, y: 100 });
		doc.textWithLink('Visit example', 40, 200, { url: 'https://example.com/' });
		const path = join(tmp, 'links.pdf');
		doc.setOutline([{ title: 'Start', destination: { page: 1 }, children: [{ title: 'Third', destination: { page: 3, y: 50 } }] }, { title: 'Web', url: 'https://example.com/outline' }]);
		const created = new Date(Date.UTC(2024, 4, 6, 7, 8, 9));
		doc.setProperties({ title: 'Layer title', author: 'Someone', creationDate: created });
		doc.saveSync(path);

		const back = PDFDocument.openSync(path);
		const links = back.getLinks(1);
		assert.equal(links.length, 2, JSON.stringify(links));
		const internal = links.find((l) => l.destination);
		assert.equal(internal.page, 1);
		assert.equal(internal.destination.page, 3);
		assert.ok(Math.abs(internal.destination.y - 100) < 0.5, JSON.stringify(internal.destination));
		assert.ok(Math.abs(internal.rect.x - 40) < 0.5 && Math.abs(internal.rect.width - 200) < 0.5, JSON.stringify(internal.rect));
		assert.ok(Math.abs(internal.rect.y - 100) < 0.5 && Math.abs(internal.rect.height - 40) < 0.5, JSON.stringify(internal.rect));
		const web = links.find((l) => l.url);
		assert.equal(web.url, 'https://example.com/');
		assert.ok(web.rect.y < 200 && web.rect.y + web.rect.height > 185, JSON.stringify(web.rect));
		assert.deepEqual(back.linkAt(1, web.rect.x + 2, web.rect.y + web.rect.height / 2), web);
		assert.equal(back.linkAt(1, 500, 800), null);

		const outline = back.getOutline();
		assert.equal(outline[0].title, 'Start');
		assert.equal(outline[0].destination.page, 1);
		assert.equal(outline[0].children[0].destination.page, 3);
		assert.ok(Math.abs(outline[0].children[0].destination.y - 50) < 0.5);
		assert.equal(outline[1].url, 'https://example.com/outline');

		const props = back.getProperties();
		assert.equal(props.title, 'Layer title');
		assert.equal(props.author, 'Someone');
		assert.equal(props.creationDate.getTime(), created.getTime());
	});

	test('PDFDocument: search with onPage and AbortSignal', async () => {
		const path = join(tmp, 'search.pdf');
		sample(6).saveSync(path);
		const doc = PDFDocument.openSync(path);
		const pages = [];
		const matches = await doc.search('NEEDLE', { startPage: 5, onPage: (page, found, searched, total) => pages.push([page, found.length, total]) });
		assert.equal(matches.length, 6);
		assert.deepEqual(matches.map((m) => m.page), [5, 6, 1, 2, 3, 4]);
		assert.equal(matches[0].length, 6);
		assert.ok(matches[0].rects[0].width > 0 && matches[0].rects[0].y > 30 && matches[0].rects[0].y < 70, JSON.stringify(matches[0].rects));
		assert.deepEqual(pages.map((p) => p[0]), [5, 6, 1, 2, 3, 4]);
		assert.equal(pages[0][2], 6);
		assert.equal((await doc.search('NEEDLE', { matchCase: true })).length, 0);
		const aborted = new AbortController();
		aborted.abort();
		await assert.rejects(doc.search('needle', { signal: aborted.signal }), (e) => e.name === 'AbortError');
		const controller = new AbortController();
		const running = doc.search('needle', { signal: controller.signal });
		controller.abort();
		await assert.rejects(running, (e) => e.name === 'AbortError');
	});

	test('PDFDocument: render, output, encryption and permissions', async () => {
		const doc = sample(2);
		const image = doc.renderPageSync(1, { width: 120, height: 120 });
		assert.deepEqual([...image.bytes.subarray(0, 4)], [137, 80, 78, 71]);
		const width = Buffer.from(image.bytes).readUInt32BE(16);
		const height = Buffer.from(image.bytes).readUInt32BE(20);
		assert.ok(height === 120 && width < 120, `${width}x${height}`);
		const scaled = await doc.renderPage(2, { scale: 0.5, background: null });
		assert.equal(Buffer.from(scaled.bytes).readUInt32BE(16), Math.round(595.28 * 0.5));

		assert.equal(doc.isEncrypted, false);
		const plain = await doc.output();
		assert.ok(plain instanceof ArrayBuffer && plain.byteLength > 500);
		const secured = doc.outputSync({ encryption: { userPassword: 'user', ownerPassword: 'owner', permissions: ['print', 'copy'] } });
		await assert.rejects(PDFDocument.fromBuffer(secured));
		const reopened = await PDFDocument.fromBuffer(secured, 'user');
		assert.equal(reopened.isEncrypted, true);
		assert.ok(reopened.permissions.includes('print') && reopened.permissions.includes('copy'));
		assert.ok(!reopened.permissions.includes('modify'), reopened.permissions.join());
		const path = join(tmp, 'unsecured.pdf');
		await reopened.save(path, { removeSecurity: true });
		assert.equal(PDFDocument.openSync(path).isEncrypted, false);
	});

	class TestView extends PDFViewDesktop {
		_mode = 'offscreen';
	}

	test('PDFViewDesktop: src, events and relative zoom', async () => {
		const path = join(tmp, 'view.pdf');
		const doc = new PDFDocument({ units: 'points' });
		for (let i = 1; i < 6; i++) doc.addPage();
		doc.saveSync(path);

		const view = new TestView();
		const native = view._createView();
		native.setViewport(400, 600, 1);
		view.initNativeView();
		const events = [];
		for (const name of ['documentLoaded', 'pageChanged', 'zoomChanged', 'documentError']) view.on(name, (e) => events.push(e));
		view.zoom = 2;
		view.src = path;
		const pump = setInterval(() => native.pump(), 5);
		try {
			await new Promise((resolve) => view.on('documentLoaded', resolve));
			await new Promise((resolve) => setTimeout(resolve, 20));
			assert.equal(view.pageCount, 6);
			assert.equal(view.document.count(), 6);
			assert.ok(Math.abs(view.zoom - 2) < 1e-3, `pending zoom applied: ${view.zoom}`);
			view.zoomTo(1);
			view.goToPage(4);
			await new Promise((resolve) => setTimeout(resolve, 20));
			assert.equal(view.currentPage, 4);
			assert.ok(events.some((e) => e.eventName === 'pageChanged' && e.currentPage === 4));
			assert.ok(events.some((e) => e.eventName === 'zoomChanged' && Math.abs(e.zoom - 1) < 1e-3));
			view.zoomTo(0.5);
			assert.ok(Math.abs(view.zoom - 1) < 1e-3, 'minZoom 1 is relative to fit');
			view.maxZoom = 3;
			view.zoomTo(10);
			assert.ok(Math.abs(view.zoom - 3) < 1e-3, 'maxZoom relative to fit');
			view.pageBackgroundColor = new core.Color('#ffeeeeee');
			view.fitMode = 'page';
			view.scrollDirection = 'horizontal';
			view.pagingEnabled = true;
			view.pageSpacing = 24;
			assert.equal(native.scrollDirection, 'horizontal');
			assert.equal(native.pagingEnabled, true);
			view.src = join(tmp, 'missing.pdf');
			await new Promise((resolve) => view.on('documentError', resolve));
		} finally {
			clearInterval(pump);
			view.disposeNativeView();
		}
	});
}

if (layer) {
	const { PDFDocument, PDFViewDesktop, core } = layer;

	class LinkView extends PDFViewDesktop {
		_mode = 'offscreen';
	}

	test('PDFViewDesktop: links, search, selection, outline and thumbnails', async () => {
		const path = join(tmp, 'view-contract.pdf');
		const doc = new PDFDocument({ units: 'points' });
		doc.setFontSize(18).text('Alpha needle', 40, 60);
		doc.link(0, 100, 595, 300, { page: 4 });
		doc.link(0, 450, 595, 300, { url: 'https://example.com/tap' });
		for (let i = 2; i <= 6; i++) doc.addPage().text(`Page ${i} needle`, 40, 60);
		doc.setOutline([{ title: 'Four', destination: { page: 4 } }]);
		doc.saveSync(path);

		const view = new LinkView();
		const native = view._createView();
		native.setViewport(400, 600, 1);
		view.initNativeView();
		const events = [];
		for (const name of ['linkTap', 'pageChanged', 'searchProgress', 'searchFinished', 'searchMatchChanged', 'selectionChanged']) view.on(name, (e) => events.push(e));
		const pump = setInterval(() => native.pump(), 5);
		try {
			view.src = path;
			await new Promise((resolve) => view.on('documentLoaded', resolve));
			await new Promise((resolve) => setTimeout(resolve, 20));
			assert.equal(view.currentPage, 1);
			assert.equal(view.linksEnabled, true);

			const settle = () => new Promise((resolve) => setTimeout(resolve, 30));
			const pageTop = native.hitTest(200, 100);
			assert.ok(pageTop && pageTop[0] === 0, String(pageTop));
			const scale = native.zoom;
			const viewY = (y) => y * scale + (100 - pageTop[2] * scale);

			let cancelNext = true;
			view.on('linkTap', (e) => {
				if (cancelNext) e.cancel = true;
			});
			native.tap(200, viewY(250));
			await settle();
			const tap = events.find((e) => e.eventName === 'linkTap');
			assert.ok(tap, 'linkTap');
			assert.equal(tap.link.page, 1);
			assert.equal(tap.link.destination.page, 4);
			assert.ok(Math.abs(tap.link.rect.y - 100) < 1 && Math.abs(tap.link.rect.height - 300) < 1, JSON.stringify(tap.link.rect));
			assert.equal(view.currentPage, 1, 'cancelled tap does not navigate');
			cancelNext = false;
			native.tap(200, viewY(600));
			await settle();
			assert.deepEqual(core.Utils.opened, ['https://example.com/tap']);
			native.tap(200, viewY(250));
			await settle();
			assert.equal(view.currentPage, 4);
			view.linksEnabled = false;
			events.length = 0;
			view.goToPage(1);
			await settle();
			native.tap(200, viewY(250));
			await settle();
			assert.equal(events.filter((e) => e.eventName === 'linkTap').length, 0);

			view.search('needle', { startPage: 2 });
			for (let i = 0; i < 200 && !events.some((e) => e.eventName === 'searchFinished'); i++) await settle();
			const finished = events.find((e) => e.eventName === 'searchFinished');
			assert.deepEqual({ query: finished.query, matchCount: finished.matchCount, cancelled: finished.cancelled }, { query: 'needle', matchCount: 6, cancelled: false });
			assert.ok(events.some((e) => e.eventName === 'searchProgress' && e.query === 'needle' && e.pageCount === 6));
			const first = events.find((e) => e.eventName === 'searchMatchChanged');
			assert.equal(first.match.page, 2);
			assert.equal(view.searchMatches.length, 6);
			assert.equal(view.searchMatches[0].page, 1);
			assert.equal(view.searchMatchIndex, 1);
			view.nextMatch();
			await settle();
			assert.equal(view.searchMatchIndex, 2);
			assert.equal(events.filter((e) => e.eventName === 'searchMatchChanged').pop().match.page, 3);
			view.previousMatch();
			view.previousMatch();
			await settle();
			assert.equal(view.searchMatchIndex, 0);
			view.clearSearch();
			assert.equal(view.searchMatches.length, 0);
			assert.equal(view.searchMatchIndex, -1);
			assert.equal(events.filter((e) => e.eventName === 'searchMatchChanged').pop().index, -1);
			view.search('needle');
			view.cancelSearch();
			const finishedCount = () => events.filter((e) => e.eventName === 'searchFinished').length;
			for (let i = 0; i < 100 && finishedCount() < 2; i++) await settle();
			assert.equal(finishedCount(), 2, 'a cancelled search still finishes');

			view.goToPage(1);
			await settle();
			assert.ok(native.selectWord(60, viewY(55)));
			await settle();
			const selection = events.filter((e) => e.eventName === 'selectionChanged').pop();
			assert.ok(selection && selection.text.length > 0, JSON.stringify(selection));
			assert.equal(selection.page, 1);
			assert.ok(selection.rects.length > 0 && selection.rects[0].width > 0);
			assert.equal(view.selectedText, selection.text);
			view.clearSelection();
			assert.equal(view.selectedText, '');
			view.textSelectionEnabled = false;
			assert.equal(native.selectWord(60, viewY(55)), false);

			view.goTo({ page: 5, y: 40 });
			await settle();
			assert.equal(view.currentPage, 5);
			assert.equal(view.getOutline()[0].destination.page, 4);
			const thumb = await view.renderThumbnail(2, 60, 80);
			assert.equal(Buffer.from(thumb.bytes).readUInt32BE(20) <= 80, true);
			assert.equal(PDFViewDesktop.linkTapEvent, 'linkTap');
			assert.equal(PDFViewDesktop.searchMatchChangedEvent, 'searchMatchChanged');
		} finally {
			clearInterval(pump);
			view.disposeNativeView();
		}
	});
}

if (layer) {
	const { PDFDocument, PDFViewDesktop } = layer;

	class PolicyView extends PDFViewDesktop {
		_mode = 'offscreen';
	}

	const settle = () => new Promise((resolve) => setTimeout(resolve, 40));

	function draft(pages = 2) {
		const doc = new PDFDocument({ units: 'points' });
		for (let i = 0; i < pages; i++) {
			if (i) doc.addPage();
			doc.setFontSize(16).text(`Page ${i + 1} policy text`, 40, 60);
		}
		return doc;
	}

	const MUTATIONS = [
		['text', (d) => d.text('x', 10, 10)],
		['rect', (d) => d.rect(10, 10, 10, 10)],
		['roundedRect', (d) => d.roundedRect(10, 10, 10, 10, 2, 2)],
		['circle', (d) => d.circle(10, 10, 5)],
		['ellipse', (d) => d.ellipse(10, 10, 5, 3)],
		['addImage', (d) => d.addImage(new Uint8Array(4), 10, 10, 10, 10)],
		['table', (d) => d.table({ body: [['a']] })],
		['setProperties', (d) => d.setProperties({ title: 't' })],
		['addPage', (d) => d.addPage()],
		['insertPage', (d) => d.insertPage(1)],
		['deletePage', (d) => d.deletePage(1)],
		['deletePages', (d) => d.deletePages(1, 1)],
		['movePages', (d) => d.movePages([2], 1)],
		['setPageRotation', (d) => d.setPageRotation(1, 90)],
		['importPages', (d) => d.importPages(draft(1))],
		['append', (d) => d.append(draft(1))],
		['setOutline', (d) => d.setOutline([])],
		['link', (d) => d.link(10, 10, 10, 10, { page: 1 })],
		['textWithLink', (d) => d.textWithLink('x', 10, 10, { url: 'https://example.com/' })],
	];

	test('PDFDocument: readOnly blocks every mutation and keeps reads, setters and output', async () => {
		const bytes = draft(2).outputSync();
		const doc = await PDFDocument.fromBuffer(bytes, undefined, { readOnly: true });
		for (const [name, run] of MUTATIONS) {
			assert.throws(() => run(doc), { message: `PDFDocument is read-only: ${name}() is not allowed` }, name);
		}
		assert.equal(doc.pageCount, 2);
		doc.setFontSize(20).setFont('helvetica', 'normal').setFontColor(1, 2, 3).setFillColor(1, 2, 3).setDrawColor(1, 2, 3).setLineWidth(2).setPage(2);
		assert.equal(doc.currentPage, 2);
		assert.match(doc.getText(1), /Page 1 policy/);
		assert.ok(doc.outputSync().byteLength > 500);
		assert.equal(doc.extractPages([1]).pageCount, 1);
		assert.ok(doc.renderPageSync(1, { width: 40 }).bytes.length > 0);
		const path = join(tmp, 'readonly.pdf');
		writeFileSync(path, new Uint8Array(bytes));
		assert.throws(() => PDFDocument.openSync(path, undefined, { readOnly: true }).addPage(), /read-only: addPage/);
		assert.throws(() => new PDFDocument({ readOnly: true }).text('x', 1, 1), /read-only: text/);
		draft(1).text('writable by default', 10, 10);
	});

	test('PDFDocument: enforcePermissions maps the encryption permissions', async () => {
		const secured = draft(2).outputSync({ encryption: { userPassword: 'user', ownerPassword: 'owner', permissions: ['print'] } });
		const doc = await PDFDocument.fromBuffer(secured, 'user', { enforcePermissions: true });
		assert.equal(doc.isEncrypted, true);
		assert.throws(() => doc.text('x', 1, 1), { message: "The document's permissions do not allow 'modify': text() is not allowed" });
		assert.throws(() => doc.addPage(), /do not allow 'assemble': addPage/);
		assert.throws(() => doc.link(1, 1, 5, 5, { page: 1 }), /do not allow 'annotate': link/);
		assert.equal(doc._policy.copyAllowed, false);
		assert.match(doc.getText(1), /Page 1 policy/, 'reading text is not copying');

		const loose = await PDFDocument.fromBuffer(secured, 'user');
		loose.text('ignored without enforcePermissions', 10, 10);
		assert.equal(loose._policy.copyAllowed, true);
		const allowed = draft(1).outputSync({ encryption: { userPassword: 'u', ownerPassword: 'o', permissions: ['print', 'copy', 'modify', 'annotate', 'assemble'] } });
		const open = await PDFDocument.fromBuffer(allowed, 'u', { enforcePermissions: true });
		open.text('x', 10, 10).addPage().link(1, 1, 5, 5, { page: 1 });
		assert.equal(open._policy.copyAllowed, true);
		const plain = await PDFDocument.fromBuffer(draft(1).outputSync(), undefined, { enforcePermissions: true });
		plain.text('unencrypted files are not restricted', 10, 10);

		const view = new PolicyView();
		const native = view._createView();
		native.setViewport(400, 600, 1);
		view.initNativeView();
		const selections = [];
		view.on('selectionChanged', (e) => selections.push(e));
		const pump = setInterval(() => native.pump(), 5);
		try {
			const loaded = new Promise((resolve) => view.on('documentLoaded', resolve));
			view.document = doc;
			await loaded;
			await settle();
			assert.equal(native.copyEnabled, false, 'policy denies copy');
			native.selectPage(0);
			await settle();
			assert.ok(native.selectedText.length > 0);
			assert.equal(view.selectedText, '');
			assert.ok(selections.length > 0 && selections.every((e) => e.text === ''), JSON.stringify(selections.map((e) => e.text)));
			const reload = new Promise((resolve) => view.on('documentLoaded', resolve));
			view.document = loose;
			await reload;
			await settle();
			assert.equal(native.copyEnabled, true);
			native.selectPage(0);
			await settle();
			assert.match(view.selectedText, /policy/);
			view.copyEnabled = false;
			assert.equal(native.copyEnabled, false);
			assert.match(view.selectedText, /policy/, 'copyEnabled only stops the copy shortcut');
		} finally {
			clearInterval(pump);
			view.disposeNativeView();
		}
	});

	test('PDFViewDesktop: interaction toggles and annotation/form layers', async () => {
		const path = join(tmp, 'form.pdf');
		writeFileSync(path, formFixture());
		const view = new PolicyView();
		view.zoomEnabled = false;
		view.scrollEnabled = false;
		view.searchHighlightsEnabled = false;
		view.documentOptions = { annotations: false, readOnly: true };
		const native = view._createView();
		assert.deepEqual([native.zoomEnabled, native.scrollEnabled, native.doubleTapZoomEnabled, native.searchHighlightsEnabled], [false, false, true, false]);
		assert.deepEqual([native.annotationsEnabled, native.formsEnabled], [false, true], 'documentOptions apply before load');
		native.setViewport(400, 600, 1);
		view.initNativeView();
		const pump = setInterval(() => native.pump(), 5);
		const frame = async () => {
			await settle();
			for (let i = 0; i < 100 && native.pending > 0; i++) await settle();
			native.present();
			return layerPixels(native.renderFrame().data);
		};
		try {
			const loaded = new Promise((resolve) => view.on('documentLoaded', resolve));
			view.src = path;
			await loaded;
			assert.throws(() => view.document.addPage(), /read-only/, 'the view wraps its document with documentOptions');
			let pixels = await frame();
			assert.ok(pixels.green > 1000 && pixels.blue === 0, `annotations off by document: ${JSON.stringify(pixels)}`);
			let thumb = layerPixels(decodePng((await view.renderThumbnail(1, 306, 396)).bytes).data);
			assert.ok(thumb.green > 100 && thumb.blue === 0, JSON.stringify(thumb));

			view.annotationsEnabled = true;
			view.formsEnabled = false;
			pixels = await frame();
			assert.ok(pixels.blue > 1000 && pixels.green === 0, `view overrides: ${JSON.stringify(pixels)}`);
			thumb = layerPixels(decodePng((await view.renderThumbnail(1, 306, 396)).bytes).data);
			assert.ok(thumb.blue > 100 && thumb.green === 0, JSON.stringify(thumb));

			view.documentOptions = { forms: true, annotations: false };
			pixels = await frame();
			assert.ok(pixels.blue > 1000 && pixels.green === 0, 'an assigned view value wins over the document');

			const fit = native.zoom;
			view.zoomTo(2);
			assert.ok(Math.abs(view.zoom - 2) < 1e-3, 'programmatic zoom works with zoomEnabled off');
			view.zoomTo(1);
			assert.ok(Math.abs(native.zoom - fit) < 1e-3);
			view.doubleTapZoomEnabled = false;
			assert.equal(native.doubleTapZoom(200, 300), false);
			view.doubleTapZoomEnabled = true;
			assert.equal(native.doubleTapZoom(200, 300), true);
			view.zoomEnabled = true;
			view.scrollEnabled = true;
			view.searchHighlightsEnabled = true;
			assert.deepEqual([native.zoomEnabled, native.scrollEnabled, native.searchHighlightsEnabled], [true, true, true]);
		} finally {
			clearInterval(pump);
			view.disposeNativeView();
		}
	});
}
