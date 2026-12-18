import { Color, Image, ImageSource, knownFolders, Utils, View, File } from '@nativescript/core';
import { annotationsEnabledProperty, assertWritable, copyEnabledProperty, DEFAULT_POLICY, documentPolicy, DocumentPolicy, doubleTapZoomEnabledProperty, formsEnabledProperty, scrollEnabledProperty, searchHighlightsEnabledProperty, viewAnnotations, viewCopy, viewForms, WRITE_ANNOTATE, WRITE_ASSEMBLE, WRITE_CONTENT, zoomEnabledProperty, decodeRects, decodeSearchRecords, encryptionAlgorithmCode, exactBuffer, fitModeProperty, flattenOutline, linksEnabledProperty, maxZoomProperty, METADATA_KEYS, metadataValue, minZoomProperty, openError, pageBackgroundColorProperty, pageSpacingProperty, pagingEnabledProperty, parseBox, parseJson, parsePageBreak, parseProperties, parseTablePosition, PDFFitMode, PDFScrollDirection, PDFViewBase, permissionBits, permissionsFromBits, pointsPerUnit, renderBackground, renderSize, scrollDirectionProperty, searchCurrentColorProperty, searchHighlightColorProperty, srcProperty, abortError, TextAlignment, TextBaseline, textSelectionEnabledProperty, toNumber, unitCode } from './common';
import type { IPDFDocument, PageSize, PDFDestination, PDFDocumentOptions, PDFLink, PDFLinkTarget, PDFOutlineItem, PDFPermission, PDFProperties, PDFRenderOptions, PDFRotation, PDFSaveOptions, PDFSearchMatch, PDFSearchOptions, PDFViewLinkTapEventData, StyleDef, TableCell, TableCellOrString, TableOptions, TextOptions, Units } from '.';

export { PageBreak, RotationDirection, TextAlignment, TextBaseline } from './common';

declare const kotlin: any;
const native_ = Symbol('[[native]]');
let emptyArray = null;

type NativePdfView = io.github.triniwiz.plugins.pdf.PdfView;

function pdf(): io.github.triniwiz.plugins.pdf.Pdf {
	return (io.github.triniwiz.plugins.pdf.Pdf as any).Companion.getInstance();
}

function resolvePath(path: string): string {
	return path.startsWith('~/') ? path.replace('~', knownFolders.currentApp().path) : path;
}

function nativeError(error: any, source?: string): Error {
	const native = error?.nativeException ?? error;
	if (native instanceof io.github.triniwiz.plugins.pdf.PdfException) {
		return openError(native.getCode(), source ?? '');
	}
	if (native instanceof java.lang.Throwable) {
		return new Error(native.getMessage() ?? String(native));
	}
	return error instanceof Error ? error : new Error(String(error));
}

function floats(buffer: java.nio.ByteBuffer): Float32Array {
	if (!buffer || buffer.capacity() === 0) {
		return new Float32Array(0);
	}
	return new Float32Array((ArrayBuffer as any).from(buffer));
}

function intArray(values: number[], offset = 0) {
	const array = Array.create('int', values.length);
	for (let i = 0; i < values.length; i++) {
		array[i] = values[i] + offset;
	}
	return array;
}

function decodeMatch(data: ArrayLike<number>): PDFSearchMatch | null {
	if (!data || data.length < 4) {
		return null;
	}
	return { page: data[0] + 1, index: data[1], length: data[2], rects: decodeRects(data, 4, data[3]) };
}

export class PDFView extends PDFViewBase {
	static documentLoadedEvent = 'documentLoaded';
	static documentErrorEvent = 'documentError';
	static pageChangedEvent = 'pageChanged';
	static zoomChangedEvent = 'zoomChanged';
	static loadProgressEvent = 'loadProgress';
	static linkTapEvent = 'linkTap';
	static searchProgressEvent = 'searchProgress';
	static searchFinishedEvent = 'searchFinished';
	static searchMatchChangedEvent = 'searchMatchChanged';
	static selectionChangedEvent = 'selectionChanged';

	_currentPage: number;
	private _document: PDFDocument;
	private _pendingZoom: number;
	private _loadingBuffer: ArrayBuffer;
	private _searchQuery = '';

	createNativeView(): Object {
		return new io.github.triniwiz.plugins.pdf.PdfView(this._context);
	}

	get currentPage(): number {
		return this._currentPage ?? 0;
	}

	get pageCount(): number {
		return (this.nativeViewProtected as NativePdfView)?.getPageCount() ?? this._document?.count?.() ?? 0;
	}

	get zoom(): number {
		return (this.nativeViewProtected as NativePdfView)?.getZoom() ?? this._pendingZoom ?? 1;
	}

	set zoom(value: number) {
		this.zoomTo(toNumber(value, 1), false);
	}

	initNativeView(): void {
		super.initNativeView();
		const nativeView = this.nativeViewProtected as NativePdfView;
		const ref = new WeakRef(this);
		nativeView.setListener(
			new io.github.triniwiz.plugins.pdf.PdfView.Listener({
				onLoad(document) {
					const view = ref.get();
					if (!view) {
						return;
					}
					view._loadingBuffer = null;
					view._document = PDFDocument._opened(document, view.documentOptions);
					view._applyDocumentFlags();
					view.applyPendingZoom();
					view.notify({ eventName: PDFView.documentLoadedEvent, object: view });
				},
				onError(error) {
					const view = ref.get();
					if (!view) {
						return;
					}
					view._loadingBuffer = null;
					view.notify({ eventName: PDFView.documentErrorEvent, object: view, error: nativeError(error, view.src) });
				},
				onPageChange(index) {
					const view = ref.get();
					if (!view) {
						return;
					}
					view._currentPage = index;
					view.notify({ eventName: PDFView.pageChangedEvent, object: view, currentPage: index });
				},
				onZoomChange(scale) {
					const view = ref.get();
					if (view) {
						view.notify({ eventName: PDFView.zoomChangedEvent, object: view, zoom: scale });
					}
				},
				onLoadProgress(loaded, total) {
					const view = ref.get();
					if (view?.hasListeners(PDFView.loadProgressEvent)) {
						view.notify({ eventName: PDFView.loadProgressEvent, object: view, loaded, total, progress: total > 0 ? loaded / total : -1 });
					}
				},
				onLinkTap(page, json) {
					const view = ref.get();
					const link = parseJson<PDFLink>(json, null);
					if (view && link) {
						view._onLinkTap(link);
					}
				},
				onSelectionChanged(page, text, rects) {
					const view = ref.get();
					if (view?.hasListeners(PDFView.selectionChangedEvent)) {
						const copyAllowed = (view._document?._policy ?? DEFAULT_POLICY).copyAllowed;
						view.notify({ eventName: PDFView.selectionChangedEvent, object: view, text: copyAllowed ? (text ?? '') : '', page: page + 1, rects: rects ? decodeRects(rects, 0, rects.length / 4) : [] });
					}
				},
				onSearchProgress(pagesSearched, pageCount, matchCount) {
					const view = ref.get();
					if (view?.hasListeners(PDFView.searchProgressEvent)) {
						view.notify({ eventName: PDFView.searchProgressEvent, object: view, query: view._searchQuery, pagesSearched, pageCount, matchCount });
					}
				},
				onSearchFinished(matchCount, cancelled) {
					const view = ref.get();
					if (view) {
						view.notify({ eventName: PDFView.searchFinishedEvent, object: view, query: view._searchQuery, matchCount, cancelled });
					}
				},
				onSearchMatchChanged(index) {
					const view = ref.get();
					if (view?.hasListeners(PDFView.searchMatchChangedEvent)) {
						const match = index >= 0 ? decodeMatch((view.nativeViewProtected as NativePdfView).searchMatch(index)) : null;
						view.notify({ eventName: PDFView.searchMatchChangedEvent, object: view, index, match });
					}
				},
			}),
		);
		if (this._document) {
			nativeView.setDocument(this._document[native_]);
			this._applyDocumentFlags();
			this.applyPendingZoom();
		}
	}

	/** Annotations, forms and copy follow the document's options unless the view sets them. */
	_applyDocumentFlags() {
		const nativeView = this.nativeViewProtected as NativePdfView;
		if (!nativeView) {
			return;
		}
		const policy = this._document?._policy;
		nativeView.setAnnotationsEnabled(viewAnnotations(this, policy));
		nativeView.setFormsEnabled(viewForms(this, policy));
		nativeView.setCopyEnabled(viewCopy(this, policy));
	}

	disposeNativeView(): void {
		const nativeView = this.nativeViewProtected as NativePdfView;
		if (nativeView) {
			nativeView.setListener(null);
			nativeView.release();
		}
		this._loadingBuffer = null;
		super.disposeNativeView();
	}

	_onLinkTap(link: PDFLink) {
		const args: PDFViewLinkTapEventData = { eventName: PDFView.linkTapEvent, object: this, link, cancel: false };
		this.notify(args);
		if (args.cancel) {
			return;
		}
		if (link.destination) {
			this.goTo(link.destination);
		} else if (link.url) {
			Utils.openUrl(link.url);
		}
	}

	private applyPendingZoom() {
		if (this._pendingZoom !== undefined) {
			const scale = this._pendingZoom;
			this._pendingZoom = undefined;
			(this.nativeViewProtected as NativePdfView)?.zoomTo(scale, false);
		}
	}

	get document(): PDFDocument {
		return this._document;
	}

	set document(value: PDFDocument) {
		if (value && value instanceof PDFDocument) {
			this._document = value;
			const nativeView = this.nativeViewProtected as NativePdfView;
			if (nativeView) {
				nativeView.setDocument(value[native_]);
				this._applyDocumentFlags();
				this.applyPendingZoom();
			}
		}
	}

	goToPage(page: number, animated = true) {
		(this.nativeViewProtected as NativePdfView)?.goToPage(page, animated);
	}

	zoomTo(scale: number, animated = true) {
		const nativeView = this.nativeViewProtected as NativePdfView;
		if (nativeView && nativeView.getPageCount() > 0) {
			nativeView.zoomTo(scale, animated);
		} else {
			this._pendingZoom = scale;
		}
	}

	get selectedText(): string {
		if (!(this._document?._policy ?? DEFAULT_POLICY).copyAllowed) {
			return '';
		}
		return (this.nativeViewProtected as NativePdfView)?.getSelectedText() ?? '';
	}

	clearSelection() {
		(this.nativeViewProtected as NativePdfView)?.clearSelection();
	}

	get searchMatches(): PDFSearchMatch[] {
		const nativeView = this.nativeViewProtected as NativePdfView;
		const matches: PDFSearchMatch[] = [];
		if (!nativeView || nativeView.getSearchMatchCount() === 0) {
			return matches;
		}
		decodeSearchRecords(floats(nativeView.searchMatchesData()), (page, found) => {
			for (const match of found) {
				matches.push(match);
			}
		});
		return matches;
	}

	get searchMatchIndex(): number {
		return (this.nativeViewProtected as NativePdfView)?.getSearchMatchIndex() ?? -1;
	}

	/** Without `startPage` the search starts at the current page. */
	search(query: string, options?: Omit<PDFSearchOptions, 'signal' | 'onPage'>) {
		const nativeView = this.nativeViewProtected as NativePdfView;
		if (!nativeView) {
			return;
		}
		this._searchQuery = query ?? '';
		const start = typeof options?.startPage === 'number' ? options.startPage : this.currentPage || 1;
		nativeView.search(this._searchQuery, !!options?.matchCase, !!options?.wholeWord, Math.max(0, start - 1));
	}

	cancelSearch() {
		(this.nativeViewProtected as NativePdfView)?.cancelSearch();
	}

	clearSearch() {
		(this.nativeViewProtected as NativePdfView)?.clearSearch();
	}

	nextMatch(animated = true) {
		(this.nativeViewProtected as NativePdfView)?.nextMatch(animated);
	}

	previousMatch(animated = true) {
		(this.nativeViewProtected as NativePdfView)?.previousMatch(animated);
	}

	goTo(destination: PDFDestination, animated = true) {
		if (!destination || typeof destination.page !== 'number') {
			return;
		}
		(this.nativeViewProtected as NativePdfView)?.goTo(destination.page - 1, destination.x ?? NaN, destination.y ?? NaN, animated);
	}

	getOutline(): PDFOutlineItem[] {
		return this._document?.getOutline() ?? [];
	}

	renderThumbnail(page: number, maxWidth: number, maxHeight: number): Promise<ImageSource> {
		return new Promise((resolve, reject) => {
			const nativeView = this.nativeViewProtected as NativePdfView;
			if (!nativeView) {
				reject(new Error('The view is not loaded'));
				return;
			}
			nativeView.renderThumbnail(
				page - 1,
				Math.round(maxWidth),
				Math.round(maxHeight),
				new io.github.triniwiz.plugins.pdf.PdfBitmapCallback({
					onComplete(bitmap, error) {
						if (bitmap) {
							resolve(new ImageSource(bitmap));
						} else {
							reject(nativeError(error));
						}
					},
				}),
			);
		});
	}

	[srcProperty.setNative](value: string) {
		const nativeView = this.nativeViewProtected as NativePdfView;
		if (nativeView) {
			this._loadingBuffer = null;
			if (value && value.length > 0) {
				if (value.startsWith('https://') || value.startsWith('http://')) {
					nativeView.loadFromUrl(value);
				} else {
					nativeView.loadFromPath(resolvePath(value));
				}
			} else {
				nativeView.setDocument(null);
			}
		}
	}

	[minZoomProperty.setNative](value: number) {
		this.nativeViewProtected.setMinZoom(value);
	}

	[maxZoomProperty.setNative](value: number) {
		this.nativeViewProtected.setMaxZoom(value);
	}

	[fitModeProperty.setNative](value: PDFFitMode) {
		this.nativeViewProtected.setFitMode(value === 'page' ? 1 : 0);
	}

	[scrollDirectionProperty.setNative](value: PDFScrollDirection) {
		this.nativeViewProtected.setScrollDirection(value === 'horizontal' ? 1 : 0);
	}

	[pagingEnabledProperty.setNative](value: boolean) {
		this.nativeViewProtected.setPagingEnabled(!!value);
	}

	[pageSpacingProperty.setNative](value: number) {
		this.nativeViewProtected.setPageSpacing(Utils.layout.toDevicePixels(toNumber(value, 16)));
	}

	[pageBackgroundColorProperty.setNative](value: Color) {
		this.nativeViewProtected.setPageBackgroundColor(value instanceof Color ? value.android : -1);
	}

	[linksEnabledProperty.setNative](value: boolean) {
		this.nativeViewProtected.setLinksEnabled(!!value);
	}

	[textSelectionEnabledProperty.setNative](value: boolean) {
		this.nativeViewProtected.setTextSelectionEnabled(!!value);
	}

	[zoomEnabledProperty.setNative](value: boolean) {
		this.nativeViewProtected.setZoomEnabled(value !== false);
	}

	[doubleTapZoomEnabledProperty.setNative](value: boolean) {
		this.nativeViewProtected.setDoubleTapZoomEnabled(value !== false);
	}

	[scrollEnabledProperty.setNative](value: boolean) {
		this.nativeViewProtected.setScrollEnabled(value !== false);
	}

	[copyEnabledProperty.setNative](value: boolean) {
		this._applyDocumentFlags();
	}

	[searchHighlightsEnabledProperty.setNative](value: boolean) {
		this.nativeViewProtected.setSearchHighlightsEnabled(value !== false);
	}

	[annotationsEnabledProperty.setNative](value: boolean) {
		this._applyDocumentFlags();
	}

	[formsEnabledProperty.setNative](value: boolean) {
		this._applyDocumentFlags();
	}

	[searchHighlightColorProperty.setNative](value: Color) {
		if (value instanceof Color) {
			this.nativeViewProtected.setSearchHighlightColor(value.android);
		}
	}

	[searchCurrentColorProperty.setNative](value: Color) {
		if (value instanceof Color) {
			this.nativeViewProtected.setSearchCurrentColor(value.android);
		}
	}

	/** The bytes are written to a temporary file and opened from disk. */
	loadFromBuffer(value: ArrayBuffer | Uint8Array, password?: string) {
		const nativeView = this.nativeViewProtected as NativePdfView;
		if (nativeView) {
			const buffer = exactBuffer(value);
			this._loadingBuffer = buffer;
			nativeView.loadFromBuffer(buffer as never, password ?? null);
		}
	}
}

function parseStyle(value: 'S' | 'F' | 'DF' | 'FD') {
	switch (value) {
		case 'S':
			return io.github.triniwiz.plugins.pdf.PdfStyle.S;
		case 'F':
			return io.github.triniwiz.plugins.pdf.PdfStyle.F;
		case 'DF':
			return io.github.triniwiz.plugins.pdf.PdfStyle.DF;
		case 'FD':
			return io.github.triniwiz.plugins.pdf.PdfStyle.FD;
		default:
			return io.github.triniwiz.plugins.pdf.PdfStyle.S;
	}
}

function parsePageSize(size: PageSize): io.github.triniwiz.plugins.pdf.PdfPagerSize {
	switch (size) {
		case 'a0':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.A0);
		case 'a1':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.A1);
		case 'a2':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.A2);
		case 'a3':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.A3);
		case 'a4':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.A4);
		case 'a5':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.A5);
		case 'a6':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.A6);
		case 'a7':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.A7);
		case 'a8':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.A8);
		case 'a9':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.A9);
		case 'a10':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.A10);
		case 'b0':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.B0);
		case 'b1':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.B1);
		case 'b2':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.B2);
		case 'b3':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.B3);
		case 'b4':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.B4);
		case 'b5':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.B5);
		case 'b6':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.B6);
		case 'b7':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.B7);
		case 'b8':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.B8);
		case 'b9':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.B9);
		case 'b10':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.B10);
		case 'c0':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.C0);
		case 'c1':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.C1);
		case 'c2':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.C2);
		case 'c3':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.C3);
		case 'c4':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.C4);
		case 'c5':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.C5);
		case 'c6':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.C6);
		case 'c7':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.C7);
		case 'c8':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.C8);
		case 'c9':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.C9);
		case 'c10':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.C10);
		case 'dl':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.custom(110, 220);
		case 'letter':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.USLetterAnsiA);
		case 'government-letter':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.USGovernmentLetter);
		case 'legal':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.USLegal);
		case 'junior-legal':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.USJuniorLegal);
		case 'ledger':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.custom(432, 279);
		case 'tabloid':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.standard(io.github.triniwiz.plugins.pdf.PdfStandardPaperSize.USLedgerTabloidAnsiB);
		case 'credit-card':
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.custom(85.6, 53.98);
		default:
			if (Array.isArray(size) && size.length === 2) {
				return io.github.triniwiz.plugins.pdf.PdfPagerSize.custom(size[0], size[1]);
			}
			return io.github.triniwiz.plugins.pdf.PdfPagerSize.a4();
	}
}

function parseTextAlignment(value: TextAlignment | 'left' | 'center' | 'right' | 'justify'): io.github.triniwiz.plugins.pdf.PdfTextAlignment {
	switch (value) {
		case 'left':
			return io.github.triniwiz.plugins.pdf.PdfTextAlignment.Left;
		case 'center':
			return io.github.triniwiz.plugins.pdf.PdfTextAlignment.Center;
		case 'right':
			return io.github.triniwiz.plugins.pdf.PdfTextAlignment.Right;
		case 'justify':
			return io.github.triniwiz.plugins.pdf.PdfTextAlignment.Justify;
		default:
			return io.github.triniwiz.plugins.pdf.PdfTextAlignment.Left;
	}
}

function parseTextBaseline(value: TextBaseline | 'alphabetic' | 'ideographic' | 'bottom' | 'top' | 'middle' | 'hanging'): io.github.triniwiz.plugins.pdf.PdfTextBaseline {
	switch (value) {
		case 'alphabetic':
			return io.github.triniwiz.plugins.pdf.PdfTextBaseline.Alphabetic;
		case 'ideographic':
			return io.github.triniwiz.plugins.pdf.PdfTextBaseline.Ideographic;
		case 'bottom':
			return io.github.triniwiz.plugins.pdf.PdfTextBaseline.Bottom;
		case 'top':
			return io.github.triniwiz.plugins.pdf.PdfTextBaseline.Top;
		case 'middle':
			return io.github.triniwiz.plugins.pdf.PdfTextBaseline.Middle;
		case 'hanging':
			return io.github.triniwiz.plugins.pdf.PdfTextBaseline.Hanging;
		default:
			return io.github.triniwiz.plugins.pdf.PdfTextBaseline.Alphabetic;
	}
}

function parseVertialAlignment(value: 'top' | 'middle' | 'bottom') {
	switch (value) {
		case 'top':
			return io.github.triniwiz.plugins.pdf.table.VerticalAlign.Top;
		case 'middle':
			return io.github.triniwiz.plugins.pdf.table.VerticalAlign.Middle;
		case 'bottom':
			return io.github.triniwiz.plugins.pdf.table.VerticalAlign.Bottom;
		default:
			return null;
	}
}

function parseHorizontalAlignment(value: 'left' | 'center' | 'right') {
	switch (value) {
		case 'left':
			return io.github.triniwiz.plugins.pdf.table.HorizontalAlign.Left;
		case 'center':
			return io.github.triniwiz.plugins.pdf.table.HorizontalAlign.Center;
		case 'right':
			return io.github.triniwiz.plugins.pdf.table.HorizontalAlign.Right;
		default:
			return null;
	}
}

function parseColor(value?: number | [number, number, number] | [number, number, number, number]): [number, number, number, number] | null {
	if (typeof value === 'number') {
		return [value, value, value, 255];
	} else if (Array.isArray(value)) {
		if (value.length === 3) {
			return [value[0], value[1], value[2], 255];
		} else if (value.length === 4) {
			return [value[0], value[1], value[2], value[3]];
		}
	}
	return null;
}

function parseStyleDef(style: StyleDef) {
	const styleDef = io.github.triniwiz.plugins.pdf.table.StyleDef.default();
	if (!style) {
		return styleDef;
	}
	if (style?.font) {
		switch (style.font) {
			case 'helvetica':
				styleDef.setFont(io.github.triniwiz.plugins.pdf.table.FontFamily.Helvetica);
				break;
			case 'times':
				styleDef.setFont(io.github.triniwiz.plugins.pdf.table.FontFamily.Times);
				break;
			case 'courier':
				styleDef.setFont(io.github.triniwiz.plugins.pdf.table.FontFamily.Courier);
				break;
			default:
				break;
		}
	}

	if (style?.overflow) {
		switch (style.overflow) {
			case 'linebreak':
				styleDef.setOverflow(io.github.triniwiz.plugins.pdf.table.Overflow.LineBreak);
				break;
			case 'ellipsize':
				styleDef.setOverflow(io.github.triniwiz.plugins.pdf.table.Overflow.Ellipsize);
				break;
			case 'visible':
				styleDef.setOverflow(io.github.triniwiz.plugins.pdf.table.Overflow.Visible);
				break;
			case 'hidden':
				styleDef.setOverflow(io.github.triniwiz.plugins.pdf.table.Overflow.Hidden);
				break;
			default:
				break;
		}
	}

	const fillColor = parseColor(style?.fillColor);
	if (fillColor) {
		styleDef.setFillColor(fillColor[0], fillColor[1], fillColor[2], fillColor[3]);
	}

	const textColor = parseColor(style?.textColor);
	if (textColor) {
		styleDef.setTextColor(textColor[0], textColor[1], textColor[2], textColor[3]);
	}

	if (Object.hasOwn(style, 'cellWidth')) {
		switch (style.cellWidth) {
			case 'auto':
				styleDef.setCellWidth(io.github.triniwiz.plugins.pdf.table.CellWidth.Auto);
				break;
			case 'wrap':
				styleDef.setCellWidth(io.github.triniwiz.plugins.pdf.table.CellWidth.Wrap);
				break;
			default:
				if (typeof style.cellWidth === 'number') {
					styleDef.setCellWidth(new io.github.triniwiz.plugins.pdf.table.CellWidth.Fixed(style.cellWidth));
				}
				break;
		}
	}

	if (typeof style.minCellWidth === 'number') {
		styleDef.setMinCellWidth(java.lang.Float.valueOf(style.minCellWidth));
	}

	if (typeof style.minCellHeight === 'number') {
		styleDef.setMinCellHeight(style.minCellHeight);
	}

	const horizontalAlign = parseHorizontalAlignment(style?.horizontalAlign);
	if (horizontalAlign) {
		styleDef.setHorizontalAlign(horizontalAlign);
	}

	const verticalAlign = parseVertialAlignment(style?.verticalAlign);
	if (verticalAlign) {
		styleDef.setVerticalAlign(verticalAlign);
	}

	if (typeof style?.fontSize === 'number') {
		styleDef.setFontSize(style.fontSize);
	}

	if (style?.fontStyle) {
		switch (style.fontStyle) {
			case 'normal':
				styleDef.setFontStyle(io.github.triniwiz.plugins.pdf.table.FontStyle.Normal);
				break;
			case 'bold':
				styleDef.setFontStyle(io.github.triniwiz.plugins.pdf.table.FontStyle.Bold);
				break;
			case 'italic':
				styleDef.setFontStyle(io.github.triniwiz.plugins.pdf.table.FontStyle.Italic);
				break;
			case 'bolditalic':
				styleDef.setFontStyle(io.github.triniwiz.plugins.pdf.table.FontStyle.BoldItalic);
				break;
			default:
				styleDef.setFontStyle(io.github.triniwiz.plugins.pdf.table.FontStyle.Normal);
				break;
		}
	}

	const padding = parseBox(style.cellPadding);
	if (padding) {
		const [top, right, bottom, left] = padding;
		styleDef.setCellPadding(new io.github.triniwiz.plugins.pdf.table.Padding(top, left, bottom, right));
	}

	const lineColor = parseColor(style?.lineColor);
	if (lineColor) {
		styleDef.setLineColor(lineColor[0], lineColor[1], lineColor[2], lineColor[3]);
	}

	if (typeof style?.lineWidth === 'number') {
		styleDef.setLineWidth(style.lineWidth);
	}

	return styleDef;
}

function parseTableCellOrString(value: TableCellOrString[][]) {
	if (Array.isArray(value) && value.length > 0) {
		const length = value.length;
		const nativeArray = Array.create('[Lio.github.triniwiz.plugins.pdf.table.TableCellOrString;', length);
		for (let i = 0; i < length; i++) {
			const innerArray = value[i];
			const innerLength = innerArray.length ?? 0;
			const nativeInnerArray = Array.create('io.github.triniwiz.plugins.pdf.table.TableCellOrString', innerLength);

			for (let j = 0; j < innerLength; j++) {
				const inner = innerArray[j];
				if (inner) {
					if (inner === null || inner === undefined) {
						nativeInnerArray[j] = new io.github.triniwiz.plugins.pdf.table.TableCellOrString.StringValue(`${inner}`);
					} else {
						switch (typeof inner) {
							case 'object':
								const style = parseStyleDef((inner as TableCell).style);
								const cell = new io.github.triniwiz.plugins.pdf.table.TableCell((inner as TableCell).content ?? '', (inner as TableCell).rowSpan ?? 1, (inner as TableCell).colSpan ?? 1, style);
								nativeInnerArray[j] = new io.github.triniwiz.plugins.pdf.table.TableCellOrString.Cell(cell);
								break;
							case 'string':
								nativeInnerArray[j] = new io.github.triniwiz.plugins.pdf.table.TableCellOrString.StringValue(inner as never);
								break;
						}
					}
				}
			}
			nativeArray[i] = nativeInnerArray;
		}
		return nativeArray;
	}
	if (emptyArray == null) {
		emptyArray = Array.create('[Lio.github.triniwiz.plugins.pdf.table.TableCellOrString;', 0);
	}
	return emptyArray;
}

export class HookData {
	[native_]: io.github.triniwiz.plugins.pdf.table.HookData;
	constructor(data: io.github.triniwiz.plugins.pdf.table.HookData) {
		this[native_] = data;
	}
	get index(): number {
		return this[native_]?.getPageIndex() ?? 0;
	}

	get x(): number {
		return this[native_]?.getX() ?? 0;
	}

	get y(): number {
		return this[native_]?.getY() ?? 0;
	}
}

export class CellHookData extends HookData {
	[native_]: io.github.triniwiz.plugins.pdf.table.CellHookData;
	constructor(data: io.github.triniwiz.plugins.pdf.table.CellHookData) {
		super(data);
		this[native_] = data;
	}

	get colSpan(): number {
		return this[native_]?.getColSpan() ?? 0;
	}

	get columnIndex(): number {
		return this[native_]?.getColumnIndex() ?? 0;
	}

	get content(): string {
		return this[native_]?.getContent() ?? '';
	}

	__content: string;
	set content(value: string) {
		if (this[native_]) {
			this[native_].setContent(value);
			this.__content = value;
		}
	}

	get height(): number {
		return this[native_]?.getHeight() ?? 0;
	}

	get lineCount(): number {
		return this[native_]?.getLineCount() ?? 0;
	}

	get rowIndex(): number {
		return this[native_]?.getRowIndex() ?? 0;
	}

	get rowSpan(): number {
		return this[native_]?.getRowSpan() ?? 0;
	}

	get section(): 'head' | 'body' | 'foot' {
		switch (this[native_]?.getSection()) {
			case io.github.triniwiz.plugins.pdf.table.Section.Head:
				return 'head';
			case io.github.triniwiz.plugins.pdf.table.Section.Body:
				return 'body';
			case io.github.triniwiz.plugins.pdf.table.Section.Foot:
				return 'foot';
			default:
				return 'unknown' as never;
		}
	}

	get width(): number {
		return this[native_]?.getWidth() ?? 0;
	}
}

export class PdfImage {
	[native_]: io.github.triniwiz.plugins.pdf.PdfImage;
	constructor(image) {
		this[native_] = image;
	}

	get width(): number {
		return this[native_]?.getWidth() ?? 0;
	}

	get height(): number {
		return this[native_]?.getHeight() ?? 0;
	}

	static from(bitmap: ImageSource | android.graphics.Bitmap | ArrayBuffer, width: number | null | undefined, height: number | null | undefined): PdfImage {
		let image: io.github.triniwiz.plugins.pdf.PdfImage | null = null;
		if (bitmap instanceof android.graphics.Bitmap) {
			image = io.github.triniwiz.plugins.pdf.PdfImage.fromBitmap(bitmap);
		} else if (bitmap instanceof ImageSource) {
			image = io.github.triniwiz.plugins.pdf.PdfImage.fromBitmap(bitmap.android);
		} else if (bitmap instanceof ArrayBuffer) {
			image = io.github.triniwiz.plugins.pdf.PdfImage.fromEncodedData(bitmap as never);
		} else {
			if (arguments.length === 3 && typeof width === 'number' && typeof height === 'number') {
				try {
					image = io.github.triniwiz.plugins.pdf.PdfImage.fromData(bitmap as never, width, height);
				} catch (e) {
					console.info(e);
				}
			} else {
				try {
					image = io.github.triniwiz.plugins.pdf.PdfImage.fromEncodedData(bitmap as never);
				} catch (e) {
					console.info(e);
				}
			}
		}

		if (image) {
			return new PdfImage(image);
		}
		return null;
	}

	static fromAsync(bitmap: ImageSource | android.graphics.Bitmap | ArrayBuffer, width: number | null | undefined, height: number | null | undefined): Promise<PdfImage> {
		return new Promise<PdfImage>((resolve, reject) => {
			const cb = new kotlin.jvm.functions.Function1({
				invoke(image) {
					if (image) {
						resolve(new PdfImage(image));
					} else {
						reject(new Error('Could not create image'));
					}
				},
			});
			if (bitmap instanceof android.graphics.Bitmap) {
				io.github.triniwiz.plugins.pdf.PdfImage.fromBitmapAsync(bitmap, cb);
			} else if (bitmap instanceof ImageSource) {
				io.github.triniwiz.plugins.pdf.PdfImage.fromBitmapAsync(bitmap.android, cb);
			} else if (bitmap instanceof ArrayBuffer) {
				io.github.triniwiz.plugins.pdf.PdfImage.fromEncodedDataAsync(bitmap as never, cb);
			} else {
				if (arguments.length === 3 && typeof width === 'number' && typeof height === 'number') {
					io.github.triniwiz.plugins.pdf.PdfImage.fromDataAsync(bitmap as never, width, height, cb);
				} else {
					try {
						io.github.triniwiz.plugins.pdf.PdfImage.fromEncodedDataAsync(bitmap as never, cb);
					} catch (error) {
						reject(new Error('Could not create image'));
					}
				}
			}
		});
	}
}

export class PDFDocument implements IPDFDocument {
	[native_]: io.github.triniwiz.plugins.pdf.PdfDocument;
	private _units: Units = 'mm';
	_policy: DocumentPolicy = DEFAULT_POLICY;

	/** Accepts a native `PdfDocument` to wrap an existing document. */
	constructor(document?: PDFDocumentOptions | io.github.triniwiz.plugins.pdf.PdfDocument, units?: Units, policy?: DocumentPolicy) {
		if (document && document instanceof io.github.triniwiz.plugins.pdf.PdfDocument) {
			this[native_] = document;
			this._units = units ?? 'mm';
			this._policy = policy ?? DEFAULT_POLICY;
		} else {
			const options = document as PDFDocumentOptions;
			const config = new io.github.triniwiz.plugins.pdf.PdfDocumentConfig();
			switch (options?.units) {
				case 'cm':
					config.setUnits(io.github.triniwiz.plugins.pdf.PdfUnit.cm);
					break;
				case 'inches':
					config.setUnits(io.github.triniwiz.plugins.pdf.PdfUnit.inches);
					break;
				case 'points':
					config.setUnits(io.github.triniwiz.plugins.pdf.PdfUnit.points);
					break;
				default:
					config.setUnits(io.github.triniwiz.plugins.pdf.PdfUnit.mm);
					break;
			}
			this._units = options?.units ?? 'mm';
			this._policy = documentPolicy(options, false, 0);
			this[native_] = new io.github.triniwiz.plugins.pdf.PdfDocument(config);
		}
	}

	static _opened(document: io.github.triniwiz.plugins.pdf.PdfDocument, options?: PDFDocumentOptions): PDFDocument {
		const units = options?.units ?? 'mm';
		document.setUnits(nativeUnit(units));
		const enforce = !!options?.enforcePermissions;
		const encrypted = enforce && document.isEncrypted();
		return new PDFDocument(document, units, documentPolicy(options, encrypted, encrypted ? document.getPermissions() : 0));
	}

	static open(path: string, password?: string, options?: PDFDocumentOptions): Promise<PDFDocument> {
		const resolved = resolvePath(path);
		return new Promise((resolve, reject) => {
			pdf().openAsync(
				resolved,
				password ?? null,
				new io.github.triniwiz.plugins.pdf.PdfDocumentCallback({
					onComplete(document, error) {
						if (document) {
							resolve(PDFDocument._opened(document, options));
						} else {
							reject(nativeError(error, resolved));
						}
					},
				}),
			);
		});
	}

	static openSync(path: string, password?: string, options?: PDFDocumentOptions): PDFDocument {
		const resolved = resolvePath(path);
		try {
			return PDFDocument._opened(pdf().open(resolved, password ?? null), options);
		} catch (e) {
			throw nativeError(e, resolved);
		}
	}

	static fromBuffer(data: ArrayBuffer | Uint8Array, password?: string, options?: PDFDocumentOptions): Promise<PDFDocument> {
		const buffer = exactBuffer(data);
		return new Promise((resolve, reject) => {
			pdf().openBufferAsync(
				buffer as never,
				password ?? null,
				new io.github.triniwiz.plugins.pdf.PdfDocumentCallback({
					onComplete(document, error) {
						void buffer;
						if (document) {
							resolve(PDFDocument._opened(document, options));
						} else {
							reject(nativeError(error, 'buffer'));
						}
					},
				}),
			);
		});
	}

	willDrawPage?: (HookData) => void;
	didDrawPage?: (HookData) => void;
	willDrawCell?: (CellHookData) => boolean;
	didDrawCell?: (CellHookData) => void;

	get native() {
		return this[native_];
	}

	get width(): number {
		return this[native_].getWidth();
	}

	get height(): number {
		return this[native_].getHeight();
	}

	addFileToVFS(filename, filecontent) {
		this[native_].addFileToVFS(filename, filecontent);
		return this;
	}

	existsFileInVFS(filename) {
		return this[native_].existsFileInVFS(filename);
	}

	getFileFromVFS(filename) {
		return this[native_].getFileFromVFS(filename);
	}

	addFont(postScriptNameOrFilePath: string | File, id: string, fontStyle: string, fontWeight: `100` | `200` | `300` | `400` | `500` | `600` | `700` | `800` | `900` | `normal` | `bold` = 'normal', encoding: 'StandardEncoding' | 'MacRomanEncoding' | 'Identity-H' | 'WinAnsiEncoding' = 'Identity-H') {
		if (typeof postScriptNameOrFilePath === 'string') {
			let path = postScriptNameOrFilePath;
			if (postScriptNameOrFilePath.startsWith('~/')) {
				path = postScriptNameOrFilePath.replace('~', knownFolders.currentApp().path);
			}
			this[native_].addFont(path, id, fontStyle, fontWeight ?? 'normal', encoding ?? 'Identity-H');
		} else if (postScriptNameOrFilePath instanceof File) {
			this[native_].addFont(postScriptNameOrFilePath.path, id, fontStyle, fontWeight ?? 'normal', encoding ?? 'Identity-H');
		}
		return this;
	}

	setFont(fontName: string, fontStyle: string, fontWeight: string | null = null) {
		this[native_].setFont(fontName, fontStyle, fontWeight ?? null);
		return this;
	}

	text(text: string, x: number, y: number, options?: TextOptions) {
		assertWritable(this._policy, WRITE_CONTENT, 'text');
		const opts = new io.github.triniwiz.plugins.pdf.PdfTextOptions();
		if (options) {
			opts.setAlign(parseTextAlignment(options?.align ?? 'left'));
			opts.setBaseline(parseTextBaseline(options?.baseline ?? 'alphabetic'));
			if (Array.isArray(options.angle)) {
				opts.setAngle(io.github.triniwiz.plugins.pdf.PdfRotationOrMatrix.matrix(options.angle[0], options.angle[1], options.angle[2], options.angle[3], options.angle[4], options.angle[5]));
			} else if (typeof options.angle === 'number') {
				opts.setAngle(io.github.triniwiz.plugins.pdf.PdfRotationOrMatrix.angle(options.angle));
			}
			opts.setRotationDirection(options.rotationDirection ? (options.rotationDirection === 'cw' ? io.github.triniwiz.plugins.pdf.PdfRotationDirection.CW : io.github.triniwiz.plugins.pdf.PdfRotationDirection.CCW) : io.github.triniwiz.plugins.pdf.PdfRotationDirection.CW);
			opts.setCharSpace(options.charSpace ?? 0);
			opts.setHorizontalScale(options.horizontalScale ?? 1);
			opts.setLineHeightFactor(options.lineHeightFactor ?? 1.15);
			opts.setMaxWidth(options.maxWidth ?? 0);
		}
		this[native_].addText(text, x, y, opts);
		return this;
	}

	roundedRect(x: number, y: number, width: number, height: number, rx: number, ry: number, style: 'S' | 'F' | 'DF' | 'FD' = 'S') {
		assertWritable(this._policy, WRITE_CONTENT, 'roundedRect');
		this[native_].roundedRect(x, y, width, height, rx, ry, parseStyle(style));
		return this;
	}

	circle(x: number, y: number, r: number, style: 'S' | 'F' | 'DF' | 'FD' = 'S') {
		assertWritable(this._policy, WRITE_CONTENT, 'circle');
		this[native_].circle(x, y, r, parseStyle(style));
		return this;
	}

	addImage(bitmap: Image | ImageSource | PdfImage, x: number, y: number, width?: number, height?: number);
	addImage(bitmap: string, mime: string, x: number, y: number, width?: number, height?: number);
	addImage(bitmap: any, xorMime: any, xOrY: number, widthOrY?: number, heightOrWidth?: number, height?: number) {
		assertWritable(this._policy, WRITE_CONTENT, 'addImage');
		if (bitmap instanceof Image) {
			const image = bitmap.imageSource?.android;
			if (image) {
				this[native_].addImage(image, xorMime, xOrY, widthOrY ?? -1, heightOrWidth ?? -1);
			}
		} else if (bitmap instanceof ImageSource) {
			this[native_].addImage(bitmap.android, xorMime, xOrY, widthOrY ?? -1, heightOrWidth ?? -1);
		} else if ((bitmap as any) instanceof android.graphics.Bitmap) {
			this[native_].addImage(bitmap as never, xorMime, xOrY, widthOrY ?? -1, heightOrWidth ?? -1);
		} else if (bitmap && typeof bitmap === 'string' && xorMime && typeof xorMime === 'string') {
			this[native_].addImage(bitmap, xorMime.toUpperCase(), xOrY, widthOrY, heightOrWidth ?? -1, height ?? -1);
		} else if (Array.isArray(bitmap) && bitmap.length === 0) {
			this[native_].addImage(bitmap, xorMime, xOrY, widthOrY ?? -1, heightOrWidth ?? -1);
		} else if (bitmap && (bitmap instanceof Uint8Array || bitmap instanceof Uint8ClampedArray)) {
			this[native_].addImage(bitmap, xorMime, xOrY, widthOrY ?? -1, heightOrWidth ?? -1);
		} else if (bitmap instanceof PdfImage) {
			this[native_].addImage(bitmap[native_], float(xorMime), float(xOrY), widthOrY ?? -1, heightOrWidth ?? -1);
		} else if (bitmap instanceof io.github.triniwiz.plugins.pdf.PdfImage) {
			this[native_].addImage(bitmap, float(xorMime), float(xOrY), widthOrY ?? -1, heightOrWidth ?? -1);
		}
		return this;
	}

	setFontColor(r: number, g: number, b: number, a: number = 255) {
		this[native_].setFontColor(r, g, b, a ?? 255);
		return this;
	}

	setFillColor(r: number, g: number, b: number, a: number = 255) {
		this[native_].setFillColor(r, g, b, a ?? 255);
		return this;
	}

	setDrawColor(r: number, g: number, b: number, a: number = 255) {
		this[native_].setDrawColor(r, g, b, a ?? 255);
		return this;
	}

	addPage(size?: PageSize, orientation?: 'portrait' | 'landscape') {
		assertWritable(this._policy, WRITE_ASSEMBLE, 'addPage');
		this[native_].addPage(parsePageSize(size), orientation === 'landscape' ? io.github.triniwiz.plugins.pdf.PdfOrientation.Landscape : io.github.triniwiz.plugins.pdf.PdfOrientation.Portrait);
		return this;
	}

	getFontSize() {
		return this[native_].getFontSize();
	}

	setFontSize(value: number) {
		this[native_].setFontSize(value);
		return this;
	}

	ellipse(x: number, y: number, rx: number, ry: number, style: 'S' | 'F' | 'DF' | 'FD' = 'S') {
		assertWritable(this._policy, WRITE_CONTENT, 'ellipse');
		this[native_].ellipse(x, y, rx, ry, parseStyle(style));
		return this;
	}
	rect(x: number, y: number, width: number, height: number, style: 'S' | 'F' | 'DF' | 'FD' = 'S') {
		assertWritable(this._policy, WRITE_CONTENT, 'rect');
		this[native_].rect(x, y, width, height, parseStyle(style));
		return this;
	}

	count() {
		return this[native_].count();
	}
	getHeight(): number {
		return this[native_].getHeight();
	}

	setLineWidth(value: number) {
		this[native_].setLineWidth(value);
		return this;
	}

	table(options?: TableOptions) {
		assertWritable(this._policy, WRITE_CONTENT, 'table');
		const opts = new io.github.triniwiz.plugins.pdf.table.PdfTable();

		if (this.willDrawCell || this.willDrawPage || this.didDrawCell || this.didDrawPage) {
			const ref = new WeakRef(this);
			opts.setHooksListener(
				new io.github.triniwiz.plugins.pdf.table.TableHookListener({
					onWillDrawPage(param0: io.github.triniwiz.plugins.pdf.table.HookData) {
						const owner = ref.get();
						if (owner && owner.willDrawPage) {
							owner.willDrawPage(new HookData(param0));
						}
					},
					onDidDrawPage(param0: io.github.triniwiz.plugins.pdf.table.HookData) {
						const owner = ref.get();
						if (owner && owner.didDrawPage) {
							owner.didDrawPage(new HookData(param0));
						}
					},
					onWillDrawCell(param0: io.github.triniwiz.plugins.pdf.table.CellHookData): android.util.Pair<java.lang.Boolean, string> {
						const owner = ref.get();
						if (owner && owner.willDrawCell) {
							const result = owner.willDrawCell(new CellHookData(param0));
							if (typeof result === 'boolean') {
								return android.util.Pair.create(java.lang.Boolean.valueOf(result), param0.getContent());
							}
							return null;
						}
					},
					onDidDrawCell(param0: io.github.triniwiz.plugins.pdf.table.CellHookData) {
						const owner = ref.get();
						if (owner && owner.didDrawCell) {
							owner.didDrawCell(new CellHookData(param0));
						}
					},
				}),
			);
		}

		if (options) {
			if (options.columns) {
				const len = options.columns.length;
				const columns = Array.create('io.github.triniwiz.plugins.pdf.table.ColumnDef', options.columns.length);
				for (let i = 0; i < len; i++) {
					const column = options.columns[i];
					const newColumn = new io.github.triniwiz.plugins.pdf.table.ColumnDef(column.header, column.dataKey);
					columns[i] = newColumn;
				}
				opts.setColumns(columns);
			}

			if (options.columnStyles) {
				const keys = Object.keys(options.columnStyles);
				const columnStyles = new java.util.HashMap<string, io.github.triniwiz.plugins.pdf.table.StyleDef>(keys.length);
				for (const key of keys) {
					const style = options.columnStyles[key];
					const styleDef = parseStyleDef(style);
					columnStyles.put(key, styleDef);
				}

				opts.setColumnStyles(columnStyles);
			}

			if (options.styles) {
				opts.setStyles(parseStyleDef(options.styles));
			}

			if (options.alternateRowsStyles) {
				opts.setAlternateRowStyles(parseStyleDef(options.alternateRowsStyles));
			}

			if (options.headStyles) {
				opts.setHeadStyles(parseStyleDef(options.headStyles));
			}

			if (options.bodyStyles) {
				opts.setBodyStyles(parseStyleDef(options.bodyStyles));
			}

			if (options.footStyles) {
				opts.setFootStyles(parseStyleDef(options.footStyles));
			}

			opts.setHead(parseTableCellOrString(options.head));

			opts.setBody(parseTableCellOrString(options.body));

			opts.setFoot(parseTableCellOrString(options.foot));

			const margin = parseBox(options.margin);
			if (margin) {
				const [top, right, bottom, left] = margin;
				opts.setMargin(new io.github.triniwiz.plugins.pdf.table.Margin(top, left, bottom, right));
			}

			if (options.pageBreak) {
				switch (parsePageBreak(options.pageBreak)) {
					case 1:
						opts.setPageBreak(io.github.triniwiz.plugins.pdf.table.PageBreak.Avoid);
						break;
					case 2:
						opts.setPageBreak(io.github.triniwiz.plugins.pdf.table.PageBreak.Always);
						break;
					default:
						opts.setPageBreak(io.github.triniwiz.plugins.pdf.table.PageBreak.Auto);
						break;
				}
			}

			let hasPosition = false;
			const position = [0, 0];

			if (typeof options.startX === 'number') {
				position[0] = options.startX;
				hasPosition = true;
			}

			if (typeof options.startY === 'number') {
				position[1] = options.startY;
				hasPosition = true;
			}

			if (Array.isArray(options.position)) {
				if (typeof options.position[0] === 'number') {
					position[0] = options.position[0];
					hasPosition = true;
				}
				if (typeof options.position[1] === 'number') {
					position[1] = options.position[1];
					hasPosition = true;
				}
			}

			if (hasPosition) {
				opts.updatePosition(position[0], position[1]);
			}

			if (options.showHead) {
				switch (options.showHead) {
					case 'everyPage':
						opts.setShowHead(io.github.triniwiz.plugins.pdf.table.ShowHead.EveryPage);
						break;
					case 'firstPage':
						opts.setShowHead(io.github.triniwiz.plugins.pdf.table.ShowHead.FirstPage);
						break;
					case 'never':
						opts.setShowHead(io.github.triniwiz.plugins.pdf.table.ShowHead.Never);
						break;
				}
			}

			if (options.showFoot) {
				switch (options.showFoot) {
					case 'everyPage':
						opts.setShowFoot(io.github.triniwiz.plugins.pdf.table.ShowFoot.EveryPage);
						break;
					case 'lastPage':
						opts.setShowFoot(io.github.triniwiz.plugins.pdf.table.ShowFoot.LastPage);
						break;
					case 'never':
						opts.setShowFoot(io.github.triniwiz.plugins.pdf.table.ShowFoot.Never);
						break;
				}
			}

			if (options.theme) {
				switch (options.theme) {
					case 'striped':
						opts.setTheme(io.github.triniwiz.plugins.pdf.table.TableTheme.Striped);
						break;
					case 'grid':
						opts.setTheme(io.github.triniwiz.plugins.pdf.table.TableTheme.Grid);
						break;
					case 'plain':
					case 'Plain':
						opts.setTheme(io.github.triniwiz.plugins.pdf.table.TableTheme.Plain);
						break;
				}
			}
		}

		const position = parseTablePosition(this[native_].table(opts));
		if (position && position.x !== -1 && position.y !== -1) {
			return position;
		}

		return { x: 0, y: 0 };
	}

	get pageCount(): number {
		return this[native_].getPageCount();
	}

	get currentPage(): number {
		return this[native_].getCurrentPageIndex() + 1;
	}

	get isEncrypted(): boolean {
		return this[native_].isEncrypted();
	}

	get permissions(): PDFPermission[] {
		return permissionsFromBits(this[native_].getPermissions());
	}

	setPage(page: number) {
		this[native_].setPage(page - 1);
		return this;
	}

	/** In document units. */
	getPageSize(page: number): { width: number; height: number } {
		const size = this[native_].pageSize(page - 1);
		if (!size) {
			return { width: 0, height: 0 };
		}
		const k = pointsPerUnit(this._units);
		return { width: size[0] / k, height: size[1] / k };
	}

	getPageLabel(page: number): string | null {
		return this[native_].pageLabel(page - 1) ?? null;
	}

	insertPage(page: number, size?: PageSize, orientation?: 'portrait' | 'landscape') {
		assertWritable(this._policy, WRITE_ASSEMBLE, 'insertPage');
		this[native_].insertPage(page - 1, size ? parsePageSize(size) : null, orientation === 'landscape' ? io.github.triniwiz.plugins.pdf.PdfOrientation.Landscape : io.github.triniwiz.plugins.pdf.PdfOrientation.Portrait);
		return this;
	}

	deletePage(page: number) {
		assertWritable(this._policy, WRITE_ASSEMBLE, 'deletePage');
		this[native_].removePages(page - 1, 1);
		return this;
	}

	deletePages(page: number, count: number) {
		assertWritable(this._policy, WRITE_ASSEMBLE, 'deletePages');
		this[native_].removePages(page - 1, count);
		return this;
	}

	movePages(pages: number[], to: number) {
		assertWritable(this._policy, WRITE_ASSEMBLE, 'movePages');
		this[native_].movePages(intArray(pages, -1), to - 1);
		return this;
	}

	getPageRotation(page: number): PDFRotation {
		const degrees = this[native_].pageRotation(page - 1);
		return (degrees < 0 ? 0 : ((degrees % 360) + 360) % 360) as PDFRotation;
	}

	setPageRotation(page: number, rotation: PDFRotation) {
		assertWritable(this._policy, WRITE_ASSEMBLE, 'setPageRotation');
		this[native_].setPageRotation(page - 1, rotation);
		return this;
	}

	importPages(source: PDFDocument, pages?: number[], insertAt?: number) {
		assertWritable(this._policy, WRITE_ASSEMBLE, 'importPages');
		this[native_].importPages(source[native_], pages ? intArray(pages, -1) : null, typeof insertAt === 'number' ? insertAt - 1 : this.pageCount);
		return this;
	}

	append(source: PDFDocument) {
		assertWritable(this._policy, WRITE_ASSEMBLE, 'append');
		return this.importPages(source);
	}

	extractPages(pages: number[]): PDFDocument {
		const document = this[native_].extractPages(intArray(pages, -1));
		if (!document) {
			throw new Error('Unable to extract pages');
		}
		return PDFDocument._opened(document, { units: this._units });
	}

	private _addLink(x: number, y: number, width: number, height: number, target: PDFLinkTarget) {
		const page = this[native_].getCurrentPageIndex();
		if ('url' in target && typeof target.url === 'string') {
			this[native_].addUriLink(page, x, y, width, height, target.url);
		} else {
			const destination = target as PDFDestination;
			this[native_].addPageLink(page, x, y, width, height, destination.page - 1, destination.x ?? NaN, destination.y ?? NaN, destination.zoom ?? NaN);
		}
	}

	/** The rect is in document units on the current page. */
	link(x: number, y: number, width: number, height: number, target: PDFLinkTarget) {
		assertWritable(this._policy, WRITE_ANNOTATE, 'link');
		const k = pointsPerUnit(this._units);
		this._addLink(x * k, y * k, width * k, height * k, target);
		return this;
	}

	textWithLink(text: string, x: number, y: number, target: PDFLinkTarget & TextOptions) {
		assertWritable(this._policy, WRITE_CONTENT | WRITE_ANNOTATE, 'textWithLink');
		this.text(text, x, y, target);
		const bounds = this[native_].lastTextBounds();
		for (let i = 0, count = bounds.length - 3; i < count; i += 4) {
			if (bounds[i + 2] > 0) {
				this._addLink(bounds[i], bounds[i + 1], bounds[i + 2], bounds[i + 3], target);
			}
		}
		return this;
	}

	getLinks(page: number): PDFLink[] {
		return parseJson<PDFLink[]>(this[native_].linksJson(page - 1), []);
	}

	/** `x` and `y` are in document units. */
	linkAt(page: number, x: number, y: number): PDFLink | null {
		return parseJson<PDFLink>(this[native_].linkAt(page - 1, x, y), null);
	}

	getOutline(): PDFOutlineItem[] {
		return parseJson<PDFOutlineItem[]>(this[native_].outlineJson(), []);
	}

	setOutline(items: PDFOutlineItem[]) {
		assertWritable(this._policy, WRITE_ASSEMBLE, 'setOutline');
		this[native_].setOutlineJson(JSON.stringify(flattenOutline(items)));
		return this;
	}

	getProperties(): PDFProperties {
		return parseProperties(this[native_].metadataJson());
	}

	setProperties(properties: PDFProperties) {
		assertWritable(this._policy, WRITE_CONTENT, 'setProperties');
		METADATA_KEYS.forEach((key, index) => {
			const value = metadataValue(properties ?? {}, key);
			if (value !== undefined) {
				this[native_].setMetadata(index, value);
			}
		});
		return this;
	}

	getText(page: number): string {
		return this[native_].pageText(page - 1) ?? '';
	}

	/** Runs off the main thread; documents opened from a file are searched through a second instance. */
	search(query: string, options?: PDFSearchOptions): Promise<PDFSearchMatch[]> {
		const signal = options?.signal;
		if (signal?.aborted) {
			return Promise.reject(abortError());
		}
		const onPage = options?.onPage;
		const startPage = typeof options?.startPage === 'number' ? Math.max(0, options.startPage - 1) : 0;
		return new Promise((resolve, reject) => {
			const all: PDFSearchMatch[] = [];
			const task = this[native_].search(
				query ?? '',
				!!options?.matchCase,
				!!options?.wholeWord,
				startPage,
				new io.github.triniwiz.plugins.pdf.PdfSearchListener({
					onBatch(data, pagesSearched, pageCount) {
						decodeSearchRecords(floats(data), (page, matches, searched) => {
							for (const match of matches) {
								all.push(match);
							}
							if (onPage && !signal?.aborted) {
								try {
									onPage(page, matches, searched, pageCount);
								} catch (e) {
									console.error(e);
								}
							}
						});
					},
					onDone(matchCount, cancelled) {
						signal?.removeEventListener('abort', onAbort);
						if (cancelled || signal?.aborted) {
							reject(abortError());
						} else {
							resolve(all);
						}
					},
				}),
			);
			const onAbort = () => task.cancel();
			signal?.addEventListener('abort', onAbort);
		});
	}

	private _renderArgs(page: number, options?: PDFRenderOptions): [number, number, number, boolean, boolean, boolean, number] {
		const size = this[native_].pageSize(page - 1);
		if (!size) {
			throw new Error(`Invalid page ${page}`);
		}
		const { width, height } = renderSize(size[0], size[1], options);
		const background = renderBackground(options);
		return [page - 1, width, height, options?.annotations ?? this._policy.annotations, options?.forms ?? this._policy.forms, background !== null, (background ?? 0) | 0];
	}

	renderPage(page: number, options?: PDFRenderOptions): Promise<ImageSource> {
		return new Promise((resolve, reject) => {
			const [index, width, height, annotations, forms, opaque, background] = this._renderArgs(page, options);
			this[native_].renderPageBitmapAsync(
				index,
				width,
				height,
				annotations,
				forms,
				opaque,
				background,
				new io.github.triniwiz.plugins.pdf.PdfBitmapCallback({
					onComplete(bitmap, error) {
						if (bitmap) {
							resolve(new ImageSource(bitmap));
						} else {
							reject(nativeError(error));
						}
					},
				}),
			);
		});
	}

	renderPageSync(page: number, options?: PDFRenderOptions): ImageSource {
		const [index, width, height, annotations, forms, opaque, background] = this._renderArgs(page, options);
		const bitmap = this[native_].renderPageBitmap(index, width, height, annotations, forms, opaque, background);
		if (!bitmap) {
			throw new Error(`Unable to render page ${page}`);
		}
		return new ImageSource(bitmap);
	}

	output(options?: PDFSaveOptions): Promise<ArrayBuffer> {
		return new Promise((resolve, reject) => {
			this[native_].outputAsync(
				saveOptions(options),
				new io.github.triniwiz.plugins.pdf.PdfBufferCallback({
					onComplete(buffer, error) {
						if (buffer) {
							resolve((ArrayBuffer as any).from(buffer));
						} else {
							reject(nativeError(error));
						}
					},
				}),
			);
		});
	}

	outputSync(options?: PDFSaveOptions): ArrayBuffer {
		try {
			return (ArrayBuffer as any).from(this[native_].output(saveOptions(options)));
		} catch (e) {
			throw nativeError(e);
		}
	}

	saveSync(path: string, options?: PDFSaveOptions): boolean {
		try {
			if (options) {
				this[native_].save(resolvePath(path), saveOptions(options));
			} else {
				this[native_].saveSync(resolvePath(path));
			}
			return true;
		} catch (error) {
			console.error('Error saving PDF document', nativeError(error));
			return false;
		}
	}

	save(path: string, options?: PDFSaveOptions): Promise<void> {
		return new Promise((resolve, reject) => {
			this[native_].saveAsync(
				resolvePath(path),
				saveOptions(options),
				new io.github.triniwiz.plugins.pdf.PdfErrorCallback({
					onComplete(error) {
						if (error) {
							reject(nativeError(error));
						} else {
							resolve();
						}
					},
				}),
			);
		});
	}

	close() {
		this[native_].close();
	}
}

function nativeUnit(units: Units): io.github.triniwiz.plugins.pdf.PdfUnit {
	switch (unitCode(units)) {
		case 1:
			return io.github.triniwiz.plugins.pdf.PdfUnit.points;
		case 2:
			return io.github.triniwiz.plugins.pdf.PdfUnit.cm;
		case 3:
			return io.github.triniwiz.plugins.pdf.PdfUnit.inches;
		default:
			return io.github.triniwiz.plugins.pdf.PdfUnit.mm;
	}
}

function saveOptions(options?: PDFSaveOptions): io.github.triniwiz.plugins.pdf.PdfSaveOptions | null {
	if (!options) {
		return null;
	}
	const native = new io.github.triniwiz.plugins.pdf.PdfSaveOptions();
	native.setIncremental(!!options.incremental);
	native.setRemoveSecurity(!!options.removeSecurity);
	const encryption = options.encryption;
	if (encryption) {
		native.setEncrypt(true);
		native.setUserPassword(encryption.userPassword ?? null);
		native.setOwnerPassword(encryption.ownerPassword ?? null);
		native.setPermissions(permissionBits(encryption.permissions));
		native.setAlgorithm(encryptionAlgorithmCode(encryption));
	}
	return native;
}
