import { Observable, EventData, Page, ImageSource } from '@nativescript/core';
import { DemoSharedNativescriptPdf } from '@demo/shared';
import { PDFDocument, IPDFDocument, TextOptions, PDFView, StyleDef, PdfImage, PDFViewLoadProgressEventData, PDFViewPageChangedEventData, PDFViewZoomChangedEventData } from '@triniwiz/nativescript-pdf';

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
	private loadStarted = 0;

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
	}

	onDocumentError(args: EventData & { error: any }) {
		this.loadStarted = 0;
		this.setStatus(`Error: ${args.error}`);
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

				// Empty square
				document.rect(20, 20, 10, 10);

				// Filled square
				document.rect(40, 20, 10, 10, 'F');

				// Empty red square
				document.setDrawColor(255, 0, 0);
				document.rect(60, 20, 10, 10);

				// Filled square with red borders
				document.setDrawColor(255, 0, 0);
				document.rect(80, 20, 10, 10, 'FD');

				// Filled red square
				document.setDrawColor(0, 0, 0);
				document.setFillColor(255, 0, 0);
				document.rect(100, 20, 10, 10, 'F');

				// Filled red square with black borders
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
