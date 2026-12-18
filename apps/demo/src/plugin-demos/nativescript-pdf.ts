import { EventData, ImageSource, ItemEventData, knownFolders, ObservableArray, Page, path } from '@nativescript/core';
import { DemoSharedNativescriptPdf } from '@demo/shared';
import { PDFDocument, TextOptions, PDFView, StyleDef, PdfImage, PDFOutlineItem, PDFViewLinkTapEventData, PDFViewLoadProgressEventData, PDFViewPageChangedEventData, PDFViewSearchFinishedEventData, PDFViewSearchMatchChangedEventData, PDFViewSearchProgressEventData, PDFViewSelectionChangedEventData, PDFViewZoomChangedEventData } from '@triniwiz/nativescript-pdf';

interface OutlineRow {
	label: string;
	item: PDFOutlineItem;
}

interface ThumbnailRow {
	page: number;
	image: ImageSource;
}

function documentsFile(name: string): string {
	return path.join(knownFolders.documents().path, name);
}

export function navigatingTo(args: EventData) {
	const page = <Page>args.object;
	page.bindingContext = new DemoModel();
}

export class DemoModel extends DemoSharedNativescriptPdf {
	src = 'https://files.testfile.org/PDF/100MB-TESTFILE.ORG.pdf';
	manyPagesSrc = 'https://opensource.adobe.com/dc-acrobat-sdk-docs/pdfstandards/PDF32000_2008.pdf';
	image: PdfImage;
	base64Image: string;
	status = '';
	pdfView: PDFView;
	query = '';
	searchCount = '';
	linkLog = 'Tap a link to log it here';
	selection = 'Long-press text to select it';
	outline = new ObservableArray<OutlineRow>();
	outlineVisible = false;
	thumbnails = new ObservableArray<ThumbnailRow>();
	zoomEnabled = true;
	doubleTapZoomEnabled = true;
	scrollEnabled = true;
	linksEnabled = true;
	textSelectionEnabled = true;
	copyEnabled = true;
	searchHighlightsEnabled = true;
	annotationsEnabled = true;
	formsEnabled = true;
	readOnly = false;
	private loadStarted = 0;
	private searchStarted = 0;
	private localIndex = 0;
	private outputIndex = 0;

	private setStatus(value: string) {
		this.set('status', value);
	}

	loaded(args: EventData) {
		if (this.pdfView) {
			return;
		}
		this.pdfView = args.object as never as PDFView;
		this.showTable();
	}

	onReadOnlyChange(args: EventData) {
		const readOnly = (args.object as never as { checked: boolean }).checked;
		if (this.pdfView) {
			this.pdfView.documentOptions = { readOnly };
		}
	}

	showTable() {
		const pdfView = this.pdfView;
		if (!pdfView) {
			return;
		}
		const document = new PDFDocument();
		document.didDrawCell = (data) => {
			if (data.section === 'body' && data.columnIndex === 3 && data.rowIndex % 2 === 0) {
				const width = data.width / 2;
				if (this.base64Image) {
					document.addImage(this.base64Image, 'PNG', data.x + width, data.y + 4, 8, 8);
				} else {
					document.addImage(this.image, data.x + width, data.y + 4, 8, 8);
				}
			}
		};

		ImageSource.fromUrl('https://static.wikia.nocookie.net/xmenmovies/images/9/94/Deadpool_Textless.jpg').then(async (image: ImageSource) => {
			try {
				this.image = await PdfImage.fromAsync(image);
			} catch {}

			if (this.image || this.base64Image) {
				this.renderTable(document, pdfView);
			}
		});
	}

	private loadUrl(url: string) {
		if (!this.pdfView) {
			return;
		}
		this.loadStarted = Date.now();
		this.setStatus('Loading…');
		this.pdfView.src = url;
	}

	loadLargeUrl() {
		this.loadUrl(this.src);
	}

	loadManyPagesUrl() {
		this.loadUrl(this.manyPagesSrc);
	}

	generatePages() {
		if (!this.pdfView) {
			return;
		}
		const started = Date.now();
		const document = new PDFDocument();
		document.setFontSize(32);
		for (let i = 1; i <= 2000; i++) {
			if (i > 1) {
				document.addPage();
			}
			document.text(`Page ${i}`, 20, 40);
		}
		this.setStatus(`Generated 2000 pages in ${Date.now() - started} ms`);
		this.pdfView.document = document;
	}

	goToLastPage() {
		const view = this.pdfView;
		if (view?.pageCount) {
			view.goToPage(view.currentPage === view.pageCount ? 1 : view.pageCount);
		}
	}

	toggleZoom() {
		const view = this.pdfView;
		if (view) {
			view.zoomTo(view.zoom > 1.01 ? 1 : 3);
		}
	}

	toggleFit() {
		if (this.pdfView) {
			this.pdfView.fitMode = this.pdfView.fitMode === 'page' ? 'width' : 'page';
		}
	}

	toggleDirection() {
		if (this.pdfView) {
			this.pdfView.scrollDirection = this.pdfView.scrollDirection === 'horizontal' ? 'vertical' : 'horizontal';
		}
	}

	togglePaging() {
		if (this.pdfView) {
			this.pdfView.pagingEnabled = !this.pdfView.pagingEnabled;
		}
	}

	onDocumentLoaded() {
		const view = this.pdfView;
		const elapsed = this.loadStarted ? ` in ${Date.now() - this.loadStarted} ms` : '';
		this.loadStarted = 0;
		this.setStatus(`${view?.pageCount ?? 0} pages loaded${elapsed}`);
		this.set('searchCount', '');
		this.thumbnails.splice(0);
		this.outline.splice(0);
		this.set('outlineVisible', false);
	}

	/** Cycles through PDFs copied into the app's documents folder (e.g. large test fixtures). */
	loadLocalFile() {
		const folder = knownFolders.documents();
		folder.getEntities().then((entities) => {
			const files = entities.filter((entity) => entity.name.toLowerCase().endsWith('.pdf')).map((entity) => entity.path);
			if (!files.length) {
				this.setStatus('No PDFs in the documents folder');
				return;
			}
			const file = files[this.localIndex++ % files.length];
			this.loadStarted = Date.now();
			this.setStatus(`Opening ${file.split('/').pop()}…`);
			this.pdfView.src = file;
		});
	}

	search() {
		const view = this.pdfView;
		if (!view) {
			return;
		}
		if (!this.query) {
			view.clearSearch();
			this.set('searchCount', '');
			return;
		}
		this.searchStarted = Date.now();
		view.search(this.query);
	}

	nextMatch() {
		this.pdfView?.nextMatch();
	}

	previousMatch() {
		this.pdfView?.previousMatch();
	}

	private updateSearchCount(total: number, searching: boolean) {
		const index = this.pdfView?.searchMatchIndex ?? -1;
		this.set('searchCount', total ? `${index + 1}/${total}${searching ? '…' : ''}` : searching ? '…' : '0');
	}

	onSearchProgress(args: PDFViewSearchProgressEventData) {
		this.updateSearchCount(args.matchCount, true);
	}

	onSearchFinished(args: PDFViewSearchFinishedEventData) {
		this.updateSearchCount(args.matchCount, false);
		if (!args.cancelled) {
			this.setStatus(`"${args.query}": ${args.matchCount} matches in ${Date.now() - this.searchStarted} ms`);
		}
	}

	onSearchMatchChanged(args: PDFViewSearchMatchChangedEventData) {
		this.updateSearchCount(this.pdfView?.searchMatches.length ?? 0, false);
	}

	onLinkTap(args: PDFViewLinkTapEventData) {
		const link = args.link;
		const target = link.url ?? `page ${link.destination?.page}`;
		this.set('linkLog', `Link on page ${link.page} → ${target}`);
	}

	onSelectionChanged(args: PDFViewSelectionChangedEventData) {
		this.set('selection', args.text ? `Page ${args.page}: "${args.text}"` : 'Long-press text to select it');
	}

	clearSelection() {
		this.pdfView?.clearSelection();
	}

	toggleOutline() {
		const view = this.pdfView;
		if (!view) {
			return;
		}
		if (!this.outlineVisible) {
			const rows: OutlineRow[] = [];
			const visit = (items: PDFOutlineItem[], depth: number) => {
				for (const item of items) {
					rows.push({ label: `${'    '.repeat(depth)}${item.title}`, item });
					if (item.children) {
						visit(item.children, depth + 1);
					}
				}
			};
			visit(view.getOutline(), 0);
			this.outline.splice(0, this.outline.length, ...rows);
			if (!rows.length) {
				this.setStatus('This document has no outline');
				return;
			}
		}
		this.set('outlineVisible', !this.outlineVisible);
	}

	onOutlineTap = (args: ItemEventData) => {
		const row = this.outline.getItem(args.index);
		if (row?.item.destination) {
			this.pdfView.goTo(row.item.destination);
		}
		this.set('outlineVisible', false);
	};

	async loadThumbnails() {
		const view = this.pdfView;
		if (!view?.pageCount) {
			return;
		}
		const first = Math.max(1, view.currentPage);
		const last = Math.min(view.pageCount, first + 11);
		const rows: ThumbnailRow[] = [];
		for (let page = first; page <= last; page++) {
			rows.push({ page, image: await view.renderThumbnail(page, 160, 192) });
		}
		this.thumbnails.splice(0, this.thumbnails.length, ...rows);
	}

	onThumbnailTap = (args: EventData) => {
		const row = (args.object as any).bindingContext as ThumbnailRow;
		if (row) {
			this.pdfView.goToPage(row.page);
		}
	};

	private sample(name: string, pages: number, title: string): string {
		const file = documentsFile(name);
		const document = new PDFDocument();
		document.setFontSize(28);
		for (let i = 1; i <= pages; i++) {
			if (i > 1) {
				document.addPage();
			}
			document.text(`${title} · page ${i}`, 20, 30);
			document.setFontSize(14);
			document.text('The quick brown fox jumps over the lazy dog.', 20, 50);
			if (i < pages) {
				document.textWithLink('Next page', 20, 70, { page: i + 1 });
			}
			document.textWithLink('nativescript.org', 20, 85, { url: 'https://nativescript.org' });
			document.setFontSize(28);
		}
		document.saveSync(file);
		return file;
	}

	private async show(document: PDFDocument, message: string) {
		const output = documentsFile(`demo-output-${this.outputIndex++ % 2}.pdf`);
		await document.save(output);
		document.close();
		this.pdfView.src = '';
		this.pdfView.src = output;
		this.setStatus(message);
	}

	async stampAndSave() {
		try {
			const document = await PDFDocument.open(this.sample('stamp-source.pdf', 3, 'Original'));
			for (let page = 1; page <= document.pageCount; page++) {
				document.setPage(page);
				document.setFontColor(220, 30, 30);
				document.setFontSize(36);
				document.text('STAMPED', 120, 150, { angle: 30 });
			}
			await this.show(document, `Stamped ${document.pageCount} pages and saved`);
		} catch (error) {
			this.setStatus(`Stamp failed: ${error}`);
		}
	}

	async mergeFiles() {
		try {
			const first = await PDFDocument.open(this.sample('merge-a.pdf', 2, 'File A'));
			const second = await PDFDocument.open(this.sample('merge-b.pdf', 3, 'File B'));
			first.append(second);
			second.close();
			await this.show(first, `Merged into ${first.pageCount} pages`);
		} catch (error) {
			this.setStatus(`Merge failed: ${error}`);
		}
	}

	async extractPages() {
		try {
			const source = await PDFDocument.open(this.sample('extract-source.pdf', 10, 'Source'));
			const extracted = source.extractPages([2, 5, 9]);
			source.close();
			await this.show(extracted, `Extracted pages 2, 5 and 9 (${extracted.pageCount} pages)`);
		} catch (error) {
			this.setStatus(`Extract failed: ${error}`);
		}
	}

	async encryptAndReopen() {
		try {
			const file = documentsFile('encrypted.pdf');
			const document = await PDFDocument.open(this.sample('encrypt-source.pdf', 2, 'Secret'));
			await document.save(file, { encryption: { userPassword: 'secret', ownerPassword: 'owner', permissions: ['print'] } });
			document.close();
			try {
				await PDFDocument.open(file);
			} catch (error) {
				this.setStatus(`Without password: ${error}`);
			}
			const reopened = await PDFDocument.open(file, 'secret');
			const info = `encrypted=${reopened.isEncrypted} permissions=[${reopened.permissions.join(', ')}]`;
			this.pdfView.document = reopened;
			this.setStatus(`Reopened with password: ${info}`);
		} catch (error) {
			this.setStatus(`Encrypt failed: ${error}`);
		}
	}

	async metadataRoundTrip() {
		try {
			const document = await PDFDocument.open(this.sample('metadata-source.pdf', 4, 'Chapter'));
			document.setProperties({ title: 'Demo title', author: 'Demo author', subject: 'Round trip', keywords: 'pdf, demo', creationDate: new Date() });
			document.setOutline([
				{ title: 'Introduction', destination: { page: 1 }, open: true, children: [{ title: 'Details', destination: { page: 2, y: 40 } }] },
				{ title: 'Appendix', destination: { page: 4 } },
				{ title: 'Website', url: 'https://nativescript.org' },
			]);
			const reopened = await PDFDocument.fromBuffer(await document.output());
			document.close();
			const properties = reopened.getProperties();
			const titles = reopened.getOutline().map((item) => item.title);
			this.pdfView.document = reopened;
			this.setStatus(`title="${properties.title}" author="${properties.author}" created=${properties.creationDate?.toISOString()} outline=[${titles.join(', ')}]`);
		} catch (error) {
			this.setStatus(`Metadata failed: ${error}`);
		}
	}

	onDocumentError(args: EventData & { error: any }) {
		this.loadStarted = 0;
		this.setStatus(`Error: ${args.error?.message ?? args.error}`);
	}

	onLoadProgress(args: PDFViewLoadProgressEventData) {
		const mb = (args.loaded / 1048576).toFixed(1);
		this.setStatus(args.progress >= 0 ? `Downloading ${Math.round(args.progress * 100)}% (${mb} MB)` : `Downloading ${mb} MB`);
	}

	onPageChanged(args: PDFViewPageChangedEventData) {
		const view = this.pdfView;
		this.setStatus(`Page ${args.currentPage} / ${view?.pageCount ?? 0} · zoom ${(view?.zoom ?? 1).toFixed(2)}`);
	}

	onZoomChanged(args: PDFViewZoomChangedEventData) {
		const view = this.pdfView;
		this.setStatus(`Page ${view?.currentPage ?? 0} / ${view?.pageCount ?? 0} · zoom ${args.zoom.toFixed(2)}`);
	}

	renderTable(document: PDFDocument, pdfView: PDFView) {
		const style: StyleDef = {
			fontStyle: 'bold',
			fontSize: 24,
			verticalAlign: 'middle',
			fillColor: [41, 128, 185],
			lineColor: [255, 0, 0],
		};
		document.table({
			theme: 'grid',
			bodyStyles: {
				...style,
				fontSize: 18,
				fontStyle: 'normal',
				fillColor: null,
				horizontalAlign: 'center',
			},
			head: [
				[
					{
						content: 'First Name',
						rowSpan: 1,
						colSpan: 1,
						style: { ...style },
					},
					{
						content: 'Last Name',
						rowSpan: 1,
						colSpan: 1,
						style: { ...style },
					},
					{
						content: 'Photo',
						rowSpan: 1,
						colSpan: 1,
						style: { ...style },
					},
					{
						content: 'Gender',
						rowSpan: 1,
						colSpan: 1,
						style: { ...style },
					},
				],
			],
			body: this.data.slice(0, 5),
			foot: [],
		});

		try {
			pdfView.document = document;
		} catch (error) {
			console.log('Error setting document', error);
		}
	}

	renderDocument(document: PDFDocument, pdfView: PDFView) {
		const width = document.width;
		document.setFontSize(20);
		document.setFontColor(100, 100, 100, 255);
		let options: TextOptions = {
			align: 'center',
			baseline: 'top',
		};
		document.text('Hello World 1', width / 2 - 250, 0, options);
		ImageSource.fromUrl('https://static.wikia.nocookie.net/xmenmovies/images/9/94/Deadpool_Textless.jpg')
			.then((image: ImageSource) => {
				this.image = PdfImage.from(image);
				document.addImage(image, 0, 0, 50, 50);
				document.addPage();
				document.setFontSize(50);
				document.setFontColor(255, 0, 0, 255);
				document.text('Hello World 2', 10, 100);
				document.addPage();
				document.setFontColor(0, 0, 0, 255);
				document.text('Hello World 3', 10, 100);
				document.addPage();

				document.ellipse(40, 20, 10, 5);

				document.setFillColor(0, 0, 255);
				document.ellipse(80, 20, 10, 5, 'F');

				document.setLineWidth(1);
				document.setDrawColor(0, 0, 0);
				document.setFillColor(255, 0, 0);
				document.circle(120, 20, 5, 'FD');

				document.addPage();

				document.rect(20, 20, 10, 10);

				document.rect(40, 20, 10, 10, 'F');

				document.setDrawColor(255, 0, 0);
				document.rect(60, 20, 10, 10);

				document.setDrawColor(255, 0, 0);
				document.rect(80, 20, 10, 10, 'FD');

				document.setDrawColor(0, 0, 0);
				document.setFillColor(255, 0, 0);
				document.rect(100, 20, 10, 10, 'F');

				document.setDrawColor(0, 0, 0);
				document.setFillColor(255, 0, 0);
				document.rect(120, 20, 10, 10, 'FD');

				console.log('Document created', document);

				pdfView.document = document;
			})
			.catch((err) => {
				console.error('Error loading image', err);
			});
	}
}
