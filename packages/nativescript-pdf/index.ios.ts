import { Color, Image, ImageSource, knownFolders, Utils, View, File } from '@nativescript/core';
import { abortError, annotationsEnabledProperty, assertWritable, copyEnabledProperty, DEFAULT_POLICY, documentOptionsProperty, documentPolicy, DocumentPolicy, doubleTapZoomEnabledProperty, formsEnabledProperty, scrollEnabledProperty, searchHighlightsEnabledProperty, viewAnnotations, viewCopy, viewForms, WRITE_ANNOTATE, WRITE_ASSEMBLE, WRITE_CONTENT, zoomEnabledProperty, decodeRects, decodeSearchRecords, encryptionAlgorithmCode, exactBuffer, fitModeProperty, flattenOutline, linksEnabledProperty, maxZoomProperty, METADATA_KEYS, metadataValue, minZoomProperty, pageBackgroundColorProperty, pageSpacingProperty, pagingEnabledProperty, parseBox, parseJson, parsePageBreak, parseProperties, parseTablePosition, PDFFitMode, PDFScrollDirection, PDFViewBase, permissionBits, permissionsFromBits, pointsPerUnit, renderBackground, renderSize, scrollDirectionProperty, searchCurrentColorProperty, searchHighlightColorProperty, srcProperty, TextAlignment, TextBaseline, textSelectionEnabledProperty, toNumber } from './common';
import type { IPDFDocument, PageSize, PDFDestination, PDFDocumentOptions, PDFLink, PDFLinkTarget, PDFOutlineItem, PDFPermission, PDFProperties, PDFRenderOptions, PDFRotation, PDFSaveOptions, PDFSearchMatch, PDFSearchOptions, PDFViewLinkTapEventData, StyleDef, TableCell, TableCellOrString, TableOptions, TextOptions, Units } from '.';

export { PageBreak, RotationDirection, TextAlignment, TextBaseline } from './common';

const native_ = Symbol('[[native]]');

function resolvePath(path: string): string {
	if (path.startsWith('~/')) {
		return path.replace('~', knownFolders.currentApp().path);
	}
	if (path.startsWith('file://')) {
		return decodeURIComponent(path.substring(7));
	}
	return path;
}

function nativeError(error: any): Error {
	if (error instanceof NSError) {
		return new Error(error.localizedDescription);
	}
	return error instanceof Error ? error : new Error(String(error));
}

function floats(data: NSData): Float32Array {
	if (!data || data.length === 0) {
		return new Float32Array(0);
	}
	return new Float32Array(interop.bufferFromData(data));
}

/** Decodes `[page index, start, length, rect count, rects...]` records. */
function decodeViewMatches(data: ArrayLike<number>): PDFSearchMatch[] {
	const matches: PDFSearchMatch[] = [];
	let offset = 0;
	while (offset + 4 <= data.length) {
		const rectCount = data[offset + 3];
		matches.push({ page: data[offset] + 1, index: data[offset + 1], length: data[offset + 2], rects: decodeRects(data, offset + 4, rectCount) });
		offset += 4 + rectCount * 4;
	}
	return matches;
}

function uiColor(argb: number | null): UIColor | null {
	return argb === null ? null : new Color(argb).ios;
}

function unitFor(units: Units): NSCPdfUnit {
	switch (units) {
		case 'cm':
			return NSCPdfUnit.Cm;
		case 'inches':
			return NSCPdfUnit.Inches;
		case 'points':
			return NSCPdfUnit.Points;
		default:
			return NSCPdfUnit.Mm;
	}
}

function saveOptions(options?: PDFSaveOptions): NSCPdfSaveOptions | null {
	if (!options) {
		return null;
	}
	const native = NSCPdfSaveOptions.new();
	native.incremental = !!options.incremental;
	native.removeSecurity = !!options.removeSecurity;
	const encryption = options.encryption;
	if (encryption) {
		native.encrypt = true;
		native.userPassword = encryption.userPassword ?? '';
		native.ownerPassword = encryption.ownerPassword ?? encryption.userPassword ?? '';
		native.permissions = permissionBits(encryption.permissions);
		native.algorithm = encryptionAlgorithmCode(encryption);
	}
	return native;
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
		return NSCPdfView.new();
	}

	get currentPage(): number {
		return (this.nativeViewProtected as NSCPdfView)?.currentPage ?? this._currentPage ?? 0;
	}

	get pageCount(): number {
		return (this.nativeViewProtected as NSCPdfView)?.pageCount ?? this._document?.pageCount ?? 0;
	}

	get zoom(): number {
		return (this.nativeViewProtected as NSCPdfView)?.zoomScale ?? this._pendingZoom ?? 1;
	}

	set zoom(value: number) {
		const scale = toNumber(value, 1);
		const nativeView = this.nativeViewProtected as NSCPdfView;
		if (nativeView && nativeView.pageCount > 0) {
			nativeView.zoomToAnimated(scale, false);
		} else {
			this._pendingZoom = scale;
		}
	}

	initNativeView(): void {
		super.initNativeView();
		const nativeView = this.nativeViewProtected as NSCPdfView;
		const ref = new WeakRef(this);
		nativeView.onLoaded = (document) => {
			const view = ref.deref();
			if (!view) {
				return;
			}
			view._loadingBuffer = null;
			view._document = PDFDocument.wrap(document as never, view.documentOptions);
			view._applyDocumentPolicy();
			view.applyPendingZoom();
			view.notify({ eventName: PDFView.documentLoadedEvent, object: view });
		};
		nativeView.onError = (error) => {
			const view = ref.deref();
			if (!view) {
				return;
			}
			view._loadingBuffer = null;
			view.notify({ eventName: PDFView.documentErrorEvent, object: view, error: nativeError(error) });
		};
		nativeView.onPageChange = (index) => {
			const view = ref.deref();
			if (!view) {
				return;
			}
			view._currentPage = index;
			view.notify({ eventName: PDFView.pageChangedEvent, object: view, currentPage: index });
		};
		nativeView.onZoomChange = (scale) => {
			const view = ref.deref();
			if (view) {
				view.notify({ eventName: PDFView.zoomChangedEvent, object: view, zoom: scale });
			}
		};
		nativeView.onLoadProgress = (loaded, total) => {
			const view = ref.deref();
			if (view?.hasListeners(PDFView.loadProgressEvent)) {
				view.notify({ eventName: PDFView.loadProgressEvent, object: view, loaded, total, progress: total > 0 ? loaded / total : -1 });
			}
		};
		nativeView.onLinkTap = (json) => {
			const link = parseJson<PDFLink>(json, null);
			if (link) {
				ref.deref()?._handleLinkTap(link);
			}
		};
		nativeView.onSearchProgress = (pagesSearched, pageCount, matchCount) => {
			const view = ref.deref();
			if (view?.hasListeners(PDFView.searchProgressEvent)) {
				view.notify({ eventName: PDFView.searchProgressEvent, object: view, query: view._searchQuery, pagesSearched, pageCount, matchCount });
			}
		};
		nativeView.onSearchFinished = (matchCount, cancelled) => {
			const view = ref.deref();
			if (view?.hasListeners(PDFView.searchFinishedEvent)) {
				view.notify({ eventName: PDFView.searchFinishedEvent, object: view, query: view._searchQuery, matchCount, cancelled });
			}
		};
		nativeView.onSearchMatchChanged = (index) => {
			const view = ref.deref();
			if (view?.hasListeners(PDFView.searchMatchChangedEvent)) {
				const match = index >= 0 ? (decodeViewMatches(floats(nativeView.searchMatchData(index)))[0] ?? null) : null;
				view.notify({ eventName: PDFView.searchMatchChangedEvent, object: view, index, match });
			}
		};
		nativeView.onSelectionChanged = (page, text, rects) => {
			const view = ref.deref();
			if (view?.hasListeners(PDFView.selectionChangedEvent)) {
				const values = floats(rects);
				const copyAllowed = (view._document?._policy ?? DEFAULT_POLICY).copyAllowed;
				view.notify({ eventName: PDFView.selectionChangedEvent, object: view, text: copyAllowed ? (text ?? '') : '', page: page + 1, rects: decodeRects(values, 0, values.length / 4) });
			}
		};
		this._applyDocumentPolicy();
		if (this._document) {
			nativeView.document = this._document[native_];
			this.applyPendingZoom();
		}
	}

	/** Policy of the shown document, or of `documentOptions` while the view is loading its own. */
	private _policy(): DocumentPolicy {
		return this._document?._policy ?? documentPolicy(this.documentOptions, false, 0);
	}

	/** @internal */
	_applyDocumentPolicy() {
		const nativeView = this.nativeViewProtected as NSCPdfView;
		if (!nativeView) {
			return;
		}
		const policy = this._policy();
		nativeView.setRenderFlags(viewAnnotations(this, policy), viewForms(this, policy));
		nativeView.copyEnabled = viewCopy(this, policy);
	}

	disposeNativeView(): void {
		const nativeView = this.nativeViewProtected as NSCPdfView;
		if (nativeView) {
			nativeView.cancelLoad();
			nativeView.cancelSearch();
			nativeView.onLoaded = null;
			nativeView.onError = null;
			nativeView.onPageChange = null;
			nativeView.onZoomChange = null;
			nativeView.onLoadProgress = null;
			nativeView.onLinkTap = null;
			nativeView.onSearchProgress = null;
			nativeView.onSearchFinished = null;
			nativeView.onSearchMatchChanged = null;
			nativeView.onSelectionChanged = null;
		}
		this._loadingBuffer = null;
		super.disposeNativeView();
	}

	_handleLinkTap(link: PDFLink) {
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
			(this.nativeViewProtected as NSCPdfView)?.zoomToAnimated(scale, false);
		}
	}

	get document(): PDFDocument {
		return this._document;
	}

	set document(value: PDFDocument) {
		if (value && value instanceof PDFDocument) {
			this._document = value;
			const nativeView = this.nativeViewProtected as NSCPdfView;
			if (nativeView) {
				this._applyDocumentPolicy();
				nativeView.document = value[native_];
				this.applyPendingZoom();
			}
		}
	}

	goToPage(page: number, animated = true) {
		(this.nativeViewProtected as NSCPdfView)?.goToPageAnimated(page, animated);
	}

	zoomTo(scale: number, animated = true) {
		const nativeView = this.nativeViewProtected as NSCPdfView;
		if (nativeView && nativeView.pageCount > 0) {
			nativeView.zoomToAnimated(scale, animated);
		} else {
			this._pendingZoom = scale;
		}
	}

	get selectedText(): string {
		if (this._document && !this._document._policy.copyAllowed) {
			return '';
		}
		return (this.nativeViewProtected as NSCPdfView)?.selectedText ?? '';
	}

	clearSelection() {
		(this.nativeViewProtected as NSCPdfView)?.clearSelection();
	}

	get searchMatches(): PDFSearchMatch[] {
		const nativeView = this.nativeViewProtected as NSCPdfView;
		if (!nativeView || nativeView.searchMatchCount === 0) {
			return [];
		}
		return decodeViewMatches(floats(nativeView.searchMatchesData()));
	}

	get searchMatchIndex(): number {
		return (this.nativeViewProtected as NSCPdfView)?.searchMatchIndex ?? -1;
	}

	/** Without `startPage` the search starts at the current page. */
	search(query: string, options?: Omit<PDFSearchOptions, 'signal' | 'onPage'>) {
		const nativeView = this.nativeViewProtected as NSCPdfView;
		if (!nativeView) {
			return;
		}
		nativeView.cancelSearch();
		this._searchQuery = query ?? '';
		const start = typeof options?.startPage === 'number' ? options.startPage : this.currentPage || 1;
		nativeView.search(this._searchQuery, !!options?.matchCase, !!options?.wholeWord, Math.max(0, start - 1));
	}

	cancelSearch() {
		(this.nativeViewProtected as NSCPdfView)?.cancelSearch();
	}

	clearSearch() {
		(this.nativeViewProtected as NSCPdfView)?.clearSearch();
	}

	nextMatch(animated = true) {
		(this.nativeViewProtected as NSCPdfView)?.nextMatch(animated);
	}

	previousMatch(animated = true) {
		(this.nativeViewProtected as NSCPdfView)?.previousMatch(animated);
	}

	goTo(destination: PDFDestination, animated = true) {
		if (!destination || typeof destination.page !== 'number') {
			return;
		}
		(this.nativeViewProtected as NSCPdfView)?.goTo(destination.page - 1, destination.x ?? NaN, destination.y ?? NaN, animated);
	}

	getOutline(): PDFOutlineItem[] {
		return this._document?.getOutline() ?? [];
	}

	renderThumbnail(page: number, maxWidth: number, maxHeight: number): Promise<ImageSource> {
		if (!this._document) {
			return Promise.reject(new Error('No document loaded'));
		}
		const policy = this._document._policy;
		return this._document.renderPage(page, { width: maxWidth, height: maxHeight, annotations: viewAnnotations(this, policy), forms: viewForms(this, policy) });
	}

	[srcProperty.setNative](value: string) {
		const nativeView = this.nativeViewProtected as NSCPdfView;
		if (nativeView) {
			this._loadingBuffer = null;
			this._document = null;
			this._applyDocumentPolicy();
			if (value && value.length > 0) {
				if (value.startsWith('https://') || value.startsWith('http://')) {
					nativeView.loadFromUrl(value, null);
				} else {
					nativeView.loadFromPath(resolvePath(value), null);
				}
			} else {
				nativeView.document = null;
			}
		}
	}

	[minZoomProperty.setNative](value: number) {
		this.nativeViewProtected.minimumZoomScale = value;
	}

	[maxZoomProperty.setNative](value: number) {
		this.nativeViewProtected.maximumZoomScale = value;
	}

	[fitModeProperty.setNative](value: PDFFitMode) {
		this.nativeViewProtected.fitMode = value === 'page' ? NSCPdfFitMode.Page : NSCPdfFitMode.Width;
	}

	[scrollDirectionProperty.setNative](value: PDFScrollDirection) {
		this.nativeViewProtected.scrollDirection = value === 'horizontal' ? NSCPdfScrollDirection.Horizontal : NSCPdfScrollDirection.Vertical;
	}

	[pagingEnabledProperty.setNative](value: boolean) {
		this.nativeViewProtected.pagingEnabled = !!value;
	}

	[pageSpacingProperty.setNative](value: number) {
		this.nativeViewProtected.pageSpacing = toNumber(value, 16);
	}

	[pageBackgroundColorProperty.setNative](value: Color) {
		this.nativeViewProtected.pageBackgroundColor = value instanceof Color ? value.ios : UIColor.whiteColor;
	}

	[linksEnabledProperty.setNative](value: boolean) {
		this.nativeViewProtected.linksEnabled = !!value;
	}

	[textSelectionEnabledProperty.setNative](value: boolean) {
		this.nativeViewProtected.textSelectionEnabled = !!value;
	}

	[zoomEnabledProperty.setNative](value: boolean) {
		this.nativeViewProtected.zoomEnabled = value !== false;
	}

	[doubleTapZoomEnabledProperty.setNative](value: boolean) {
		this.nativeViewProtected.doubleTapZoomEnabled = value !== false;
	}

	[scrollEnabledProperty.setNative](value: boolean) {
		this.nativeViewProtected.scrollEnabled = value !== false;
	}

	[copyEnabledProperty.setNative](value: boolean) {
		this._applyDocumentPolicy();
	}

	[searchHighlightsEnabledProperty.setNative](value: boolean) {
		this.nativeViewProtected.searchHighlightsEnabled = value !== false;
	}

	[annotationsEnabledProperty.setNative](value: boolean) {
		this._applyDocumentPolicy();
	}

	[formsEnabledProperty.setNative](value: boolean) {
		this._applyDocumentPolicy();
	}

	[documentOptionsProperty.setNative](value: PDFDocumentOptions) {
		if (!this._document) {
			this._applyDocumentPolicy();
		}
	}

	[searchHighlightColorProperty.setNative](value: Color) {
		if (value instanceof Color) {
			this.nativeViewProtected.searchHighlightColor = value.ios;
		}
	}

	[searchCurrentColorProperty.setNative](value: Color) {
		if (value instanceof Color) {
			this.nativeViewProtected.searchCurrentColor = value.ios;
		}
	}

	/** Large buffers are written to a temporary file and opened from disk. */
	loadFromBuffer(value: ArrayBuffer | Uint8Array, password?: string) {
		const nativeView = this.nativeViewProtected as NSCPdfView;
		if (nativeView) {
			const buffer = exactBuffer(value);
			this._loadingBuffer = buffer;
			this._document = null;
			this._applyDocumentPolicy();
			nativeView.loadFromBytes(buffer as never, password ?? null);
		}
	}
}

function parseStyle(value: 'S' | 'F' | 'DF' | 'FD') {
	switch (value) {
		case 'S':
			return NSCPdfStyle.S;
		case 'F':
			return NSCPdfStyle.F;
		case 'DF':
			return NSCPdfStyle.Df;
		case 'FD':
			return NSCPdfStyle.Fd;
		default:
			return NSCPdfStyle.S;
	}
}

function parsePageSize(size: PageSize): NSCPdfPagerSize {
	switch (size) {
		case 'a0':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.A0);
		case 'a1':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.A1);
		case 'a2':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.A2);
		case 'a3':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.A3);
		case 'a4':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.A4);
		case 'a5':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.A5);
		case 'a6':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.A6);
		case 'a7':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.A7);
		case 'a8':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.A8);
		case 'a9':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.A9);
		case 'a10':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.A10);
		case 'b0':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.B0);
		case 'b1':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.B1);
		case 'b2':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.B2);
		case 'b3':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.B3);
		case 'b4':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.B4);
		case 'b5':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.B5);
		case 'b6':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.B6);
		case 'b7':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.B7);
		case 'b8':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.B8);
		case 'b9':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.B9);
		case 'b10':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.B10);
		case 'c0':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.C0);
		case 'c1':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.C1);
		case 'c2':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.C2);
		case 'c3':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.C3);
		case 'c4':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.C4);
		case 'c5':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.C5);
		case 'c6':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.C6);
		case 'c7':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.C7);
		case 'c8':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.C8);
		case 'c9':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.C9);
		case 'c10':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.C10);
		case 'dl':
			return NSCPdfPagerSize.custom(110, 220);
		case 'letter':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.USLetterAnsiA);
		case 'government-letter':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.USGovernmentLetter);
		case 'legal':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.USLegal);
		case 'junior-legal':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.USJuniorLegal);
		case 'ledger':
			return NSCPdfPagerSize.custom(432, 279);
		case 'tabloid':
			return NSCPdfPagerSize.standard(NSCPdfStandardPaperSize.USLedgerTabloidAnsiB);
		case 'credit-card':
			return NSCPdfPagerSize.custom(85.6, 53.98);
		default:
			if (Array.isArray(size) && size.length === 2) {
				return NSCPdfPagerSize.custom(size[0], size[1]);
			}
			return NSCPdfPagerSize.a4();
	}
}

function parseTextAlignment(value: TextAlignment | 'left' | 'center' | 'right' | 'justify'): NSCPdfTextAlignment {
	switch (value) {
		case 'left':
			return NSCPdfTextAlignment.Left;
		case 'center':
			return NSCPdfTextAlignment.Center;
		case 'right':
			return NSCPdfTextAlignment.Right;
		case 'justify':
			return NSCPdfTextAlignment.Justify;
		default:
			return NSCPdfTextAlignment.Left;
	}
}

function parseTextBaseline(value: TextBaseline | 'alphabetic' | 'ideographic' | 'bottom' | 'top' | 'middle' | 'hanging'): NSCPdfTextBaseline {
	switch (value) {
		case 'alphabetic':
			return NSCPdfTextBaseline.Alphabetic;
		case 'ideographic':
			return NSCPdfTextBaseline.Ideographic;
		case 'bottom':
			return NSCPdfTextBaseline.Bottom;
		case 'top':
			return NSCPdfTextBaseline.Top;
		case 'middle':
			return NSCPdfTextBaseline.Middle;
		case 'hanging':
			return NSCPdfTextBaseline.Hanging;
		default:
			return NSCPdfTextBaseline.Alphabetic;
	}
}

function parseVertialAlignment(value: 'top' | 'middle' | 'bottom') {
	switch (value) {
		case 'top':
			return NSCPdfVerticalAlign.Top;
		case 'middle':
			return NSCPdfVerticalAlign.Middle;
		case 'bottom':
			return NSCPdfVerticalAlign.Bottom;
		default:
			return null;
	}
}

function parseHorizontalAlignment(value: 'left' | 'center' | 'right') {
	switch (value) {
		case 'left':
			return NSCPdfHorizontalAlign.Left;
		case 'center':
			return NSCPdfHorizontalAlign.Center;
		case 'right':
			return NSCPdfHorizontalAlign.Right;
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
	const styleDef = NSCPdfStyleDef.default();
	if (!style) {
		return styleDef;
	}
	if (style?.font) {
		switch (style.font) {
			case 'helvetica':
				styleDef.font = NSCPdfFontFamily.Helvetica;
				break;
			case 'times':
				styleDef.font = NSCPdfFontFamily.Times;
				break;
			case 'courier':
				styleDef.font = NSCPdfFontFamily.Courier;
				break;
			default:
				break;
		}
	}

	if (style?.overflow) {
		switch (style.overflow) {
			case 'linebreak':
				styleDef.overflow = NSCPdfOverflow.LineBreak;
				break;
			case 'ellipsize':
				styleDef.overflow = NSCPdfOverflow.Ellipsize;
				break;
			case 'visible':
				styleDef.overflow = NSCPdfOverflow.Visible;
				break;
			case 'hidden':
				styleDef.overflow = NSCPdfOverflow.Hidden;
				break;
			default:
				break;
		}
	}

	const fillColor = parseColor(style?.fillColor);
	if (fillColor) {
		styleDef.fillColor = NSCPdfColor.alloc().initA(fillColor[0], fillColor[1], fillColor[2], fillColor[3]);
	}

	const textColor = parseColor(style?.textColor);
	if (textColor) {
		styleDef.textColor = NSCPdfColor.alloc().initA(textColor[0], textColor[1], textColor[2], textColor[3]);
	}

	if (Object.hasOwn(style, 'cellWidth')) {
		switch (style.cellWidth) {
			case 'auto':
				styleDef.cellWidth = NSCPdfCellWidth.Auto;
				break;
			case 'wrap':
				styleDef.cellWidth = NSCPdfCellWidth.Wrap;
				break;
			default:
				if (typeof style.cellWidth === 'number') {
					styleDef.cellWidth = NSCPdfCellWidth.Fixed(style.cellWidth);
				}
				break;
		}
	}

	if (Object.hasOwn(style, 'minCellWidth')) {
		if (typeof style.minCellWidth === 'number') {
			styleDef.updateMinCellWidth(style.minCellWidth);
		} else {
			styleDef.updateMinCellWidth(-1);
		}
	}

	if (typeof style.minCellHeight === 'number') {
		styleDef.minCellHeight = style.minCellHeight;
	}

	const horizontalAlign = parseHorizontalAlignment(style?.horizontalAlign);
	if (typeof horizontalAlign === 'number') {
		styleDef.horizontalAlign = horizontalAlign;
	}

	const verticalAlign = parseVertialAlignment(style?.verticalAlign);
	if (typeof verticalAlign === 'number') {
		styleDef.verticalAlign = verticalAlign;
	}

	if (typeof style?.fontSize === 'number') {
		styleDef.fontSize = style.fontSize;
	}

	if (style?.fontStyle) {
		switch (style.fontStyle) {
			case 'normal':
				styleDef.fontStyle = NSCPdfFontStyle.Normal;
				break;
			case 'bold':
				styleDef.fontStyle = NSCPdfFontStyle.Bold;
				break;
			case 'italic':
				styleDef.fontStyle = NSCPdfFontStyle.Italic;
				break;
			case 'bolditalic':
				styleDef.fontStyle = NSCPdfFontStyle.BoldItalic;
				break;
			default:
				styleDef.fontStyle = NSCPdfFontStyle.Normal;
				break;
		}
	}

	const padding = parseBox(style.cellPadding);
	if (padding) {
		const [top, right, bottom, left] = padding;
		styleDef.cellPadding = NSCPdfPadding.alloc().init(top, left, bottom, right);
	}

	const lineColor = parseColor(style?.lineColor);
	if (lineColor) {
		styleDef.lineColor = NSCPdfColor.alloc().initA(lineColor[0], lineColor[1], lineColor[2], lineColor[3]);
	}

	if (typeof style?.lineWidth === 'number') {
		styleDef.lineWidth = style.lineWidth;
	}

	return styleDef;
}

function parseTableCellOrString(value: TableCellOrString[][]) {
	if (Array.isArray(value) && value.length > 0) {
		const length = value.length;
		const nativeArray = NSMutableArray.alloc().initWithCapacity(length);
		for (let i = 0; i < length; i++) {
			const innerArray = value[i];
			const innerLength = innerArray.length ?? 0;
			const nativeInnerArray = NSMutableArray.alloc().initWithCapacity(innerLength);

			for (let j = 0; j < innerLength; j++) {
				const inner = innerArray[j];
				if (inner) {
					if (inner === undefined || inner === null) {
						nativeInnerArray.addObject(NSCPdfTableCellOrString.withString(`${inner}`));
					} else {
						switch (typeof inner) {
							case 'string':
								if (inner.length === 0) {
									nativeInnerArray.addObject(NSCPdfTableCellOrString.empty());
								} else {
									nativeInnerArray.addObject(NSCPdfTableCellOrString.withString(inner as never));
								}
								break;
							case 'object':
								{
									const style = parseStyleDef((inner as TableCell).style);
									const cell = NSCPdfTableCell.alloc().init((inner as TableCell).content ?? '', (inner as TableCell).rowSpan ?? 1, (inner as TableCell).colSpan ?? 1, style);
									nativeInnerArray.addObject(NSCPdfTableCellOrString.Cell(cell));
								}
								break;
							default:
								break;
						}
					}
				}
			}
			nativeArray.addObject(nativeInnerArray);
		}
		return nativeArray;
	} else {
		return NSArray.new();
	}
}

export class HookData {
	[native_]: NSCPdfHookData;
	constructor(data: NSCPdfHookData) {
		this[native_] = data;
	}
	get index(): number {
		return this[native_]?.pageIndex ?? 0;
	}

	get x(): number {
		return this[native_]?.x ?? 0;
	}

	get y(): number {
		return this[native_]?.y ?? 0;
	}
}

export class CellHookData extends HookData {
	[native_]: NSCPdfCellHookData;
	constructor(data: NSCPdfCellHookData) {
		super(data);
		this[native_] = data;
	}

	get colSpan(): number {
		return this[native_]?.colSpan ?? 0;
	}

	get columnIndex(): number {
		return this[native_]?.columnIndex ?? 0;
	}

	get content(): string {
		return this[native_]?.content ?? '';
	}

	set content(value: string) {
		if (this[native_]) {
			this[native_].content = value;
		}
	}

	get height(): number {
		return this[native_]?.height ?? 0;
	}

	get lineCount(): number {
		return this[native_]?.lineCount ?? 0;
	}

	get rowIndex(): number {
		return this[native_]?.rowIndex ?? 0;
	}

	get rowSpan(): number {
		return this[native_]?.rowSpan ?? 0;
	}

	get section(): 'head' | 'body' | 'foot' {
		switch (this[native_]?.section) {
			case NSCPdfSection.Head:
				return 'head';
			case NSCPdfSection.Body:
				return 'body';
			case NSCPdfSection.Foot:
				return 'foot';
			default:
				return 'unknown' as never;
		}
	}

	get width(): number {
		return this[native_]?.width ?? 0;
	}
}

export class PdfImage {
	[native_]: NSCPdfImage;
	constructor(image) {
		this[native_] = image;
	}

	get width(): number {
		return this[native_]?.width ?? 0;
	}

	get height(): number {
		return this[native_]?.height ?? 0;
	}

	static from(bitmap: ImageSource | UIImage | ArrayBuffer, width: number | null | undefined, height: number | null | undefined): PdfImage {
		let image: NSCPdfImage | null = null;
		if (bitmap instanceof UIImage) {
			image = NSCPdfImage.fromImage(bitmap);
		} else if (bitmap instanceof ImageSource) {
			image = NSCPdfImage.fromImage(bitmap.ios);
		} else if (bitmap instanceof ArrayBuffer) {
			image = NSCPdfImage.fromEncodedData(NSData.dataWithData(bitmap as never));
		} else {
			if (arguments.length === 3 && typeof width === 'number' && typeof height === 'number') {
				try {
					image = NSCPdfImage.fromData(NSData.dataWithData(bitmap as never), width, height);
				} catch (e) {
					console.info(e);
				}
			} else {
				try {
					image = NSCPdfImage.fromEncodedData(NSData.dataWithData(bitmap as never));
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

	static fromAsync(bitmap: ImageSource | UIImage | ArrayBuffer, width: number | null | undefined, height: number | null | undefined): Promise<PdfImage> {
		return new Promise<PdfImage>((resolve, reject) => {
			const cb = (image) => {
				if (image) {
					resolve(new PdfImage(image));
				} else {
					reject(new Error('Could not create image'));
				}
			};
			if (bitmap instanceof UIImage) {
				NSCPdfImage.fromImageAsync(bitmap, cb);
			} else if (bitmap instanceof ImageSource) {
				NSCPdfImage.fromImageAsync(bitmap.ios, cb);
			} else if (bitmap instanceof ArrayBuffer) {
				NSCPdfImage.fromEncodedDataAsync(NSData.dataWithData(bitmap as never), cb);
			} else {
				if (arguments.length === 3 && typeof width === 'number' && typeof height === 'number') {
					NSCPdfImage.fromDataAsync(bitmap as never, width, height, cb);
				} else {
					try {
						NSCPdfImage.fromEncodedDataAsync(bitmap as never, cb);
					} catch (error) {
						reject(new Error('Could not create image'));
					}
				}
			}
		});
	}
}

export class PDFDocument implements IPDFDocument {
	[native_]: NSCPdfDocument;
	private _units: Units = 'mm';
	/** @internal */
	_policy: DocumentPolicy = DEFAULT_POLICY;
	constructor(document?: PDFDocumentOptions) {
		if (document && document instanceof NSCPdfDocument) {
			this[native_] = document;
		} else {
			this._units = document?.units ?? 'mm';
			this._policy = documentPolicy(document, false, 0);
			if (document && document.units) {
				const config = NSCPdfDocumentConfig.new();
				switch (document.units) {
					case 'cm':
						config.units = NSCPdfUnit.Cm;
						break;
					case 'inches':
						config.units = NSCPdfUnit.Inches;
						break;
					case 'points':
						config.units = NSCPdfUnit.Points;
						break;
					default:
						config.units = NSCPdfUnit.Mm;
						break;
				}

				this[native_] = NSCPdfDocument.alloc().initWithConfig(config);
			} else {
				this[native_] = NSCPdfDocument.new();
			}
		}
	}

	willDrawPage?: (HookData) => void;
	didDrawPage?: (HookData) => void;
	willDrawCell?: (CellHookData) => boolean;
	didDrawCell?: (CellHookData) => void;

	get native() {
		return this[native_];
	}

	get width(): number {
		return this[native_].width;
	}

	get height(): number {
		return this[native_].height;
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
		const opts = new NSCPdfTextOptions();
		if (options) {
			opts.align = parseTextAlignment(options?.align ?? 'left');
			opts.baseline = parseTextBaseline(options?.baseline ?? 'alphabetic');
			if (Array.isArray(options.angle)) {
				opts.angle = NSCPdfRotationOrMatrix.matrix(options.angle[0], options.angle[1], options.angle[2], options.angle[3], options.angle[4], options.angle[5]);
			} else if (typeof options.angle === 'number') {
				opts.angle = NSCPdfRotationOrMatrix.angle(options.angle);
			}
			opts.rotationDirection = options.rotationDirection ? (options.rotationDirection === 'cw' ? NSCPdfRotationDirection.Cw : NSCPdfRotationDirection.Ccw) : NSCPdfRotationDirection.Cw;
			opts.charSpace = options.charSpace ?? 0;
			opts.horizontalScale = options.horizontalScale ?? 1;
			opts.lineHeightFactor = options.lineHeightFactor ?? 1.15;
			opts.maxWidth = options.maxWidth ?? 0;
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

	addImage(bitmap: Image | ImageSource | UIImage | PdfImage, x: number, y: number, width?: number, height?: number);
	addImage(bitmap: string, mime: string, x: number, y: number, width?: number, height?: number);
	addImage(bitmap: any, xorMime: any, xOrY: number, widthOrY?: number, heightOrWidth?: number, height?: number) {
		assertWritable(this._policy, WRITE_CONTENT, 'addImage');
		if (bitmap instanceof Image) {
			const image = bitmap.imageSource?.ios ?? (bitmap.ios as UIImageView)?.image;
			if (image) {
				this[native_].addImageWidthHeight(image, xorMime, xOrY, widthOrY ?? -1, heightOrWidth ?? -1);
			}
		} else if (bitmap instanceof ImageSource) {
			this[native_].addImageWidthHeight(bitmap.ios, xorMime, xOrY, widthOrY ?? -1, heightOrWidth ?? -1);
		} else if ((bitmap as any) instanceof UIImage) {
			this[native_].addImageWidthHeight(bitmap as never, xorMime, xOrY, widthOrY ?? -1, heightOrWidth ?? -1);
		} else if (bitmap && typeof bitmap === 'string' && xorMime && typeof xorMime === 'string') {
			this[native_].addImageWithBase64WidthHeight(bitmap, xorMime.toUpperCase(), xOrY, widthOrY, heightOrWidth ?? -1, height ?? -1);
		} else if (bitmap && bitmap instanceof NSData) {
			this[native_].addImageWithDataWidthHeight(bitmap, xorMime, xOrY, widthOrY ?? -1, heightOrWidth ?? -1);
		} else if (bitmap && (bitmap instanceof Uint8Array || bitmap instanceof Uint8ClampedArray)) {
			this[native_].addImageWithDataWidthHeight(NSData.dataWithData(bitmap as never), xorMime, xOrY, widthOrY ?? -1, heightOrWidth ?? -1);
		} else if (bitmap instanceof PdfImage) {
			this[native_].addImageWithPdfWidthHeight(bitmap[native_], xorMime, xOrY, widthOrY ?? -1, heightOrWidth ?? -1);
		}
		return this;
	}

	setFontColor(r: number, g: number, b: number, a: number = 255) {
		// @ts-ignore
		this[native_].setFontColorA(r, g, b, a ?? 255);
		return this;
	}

	setFillColor(r: number, g: number, b: number, a: number = 255) {
		// @ts-ignore
		this[native_].setFillColorA(r, g, b, a ?? 255);
		return this;
	}

	setDrawColor(r: number, g: number, b: number, a: number = 255) {
		// @ts-ignore
		this[native_].setDrawColorA(r, g, b, a ?? 255);
		return this;
	}

	addPage(size?: PageSize, orientation?: 'portrait' | 'landscape') {
		assertWritable(this._policy, WRITE_ASSEMBLE, 'addPage');
		if (!size && !orientation) {
			this[native_].addPage();
		} else {
			this[native_].addPageWithSizeOrientation(parsePageSize(size), orientation === 'landscape' ? NSCPdfOrientation.Landscape : NSCPdfOrientation.Portrait);
		}
		return this;
	}

	getFontSize() {
		return this[native_].fontSize;
	}

	setFontSize(value: number) {
		this[native_].fontSize = value;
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
		return this[native_].count;
	}
	getHeight(): number {
		return this[native_].height;
	}

	setLineWidth(value: number) {
		this[native_].lineWidth = value;
		return this;
	}

	table(options?: TableOptions): { x: number; y: number } {
		assertWritable(this._policy, WRITE_CONTENT, 'table');
		const opts = NSCPdfTable.new();

		if (this.willDrawPage) {
			opts.willDrawPage = (data) => {
				this.willDrawPage(new HookData(data));
			};
		}

		if (this.didDrawPage) {
			opts.didDrawPage = (data) => {
				this.didDrawPage(new HookData(data));
			};
		}

		if (this.willDrawCell) {
			opts.willDrawCell = (data) => {
				return this.willDrawCell(new CellHookData(data)) ?? true;
			};
		}

		if (this.didDrawCell) {
			opts.didDrawCell = (data) => {
				this.didDrawCell(new CellHookData(data));
			};
		}

		if (options) {
			if (options.columns) {
				const len = options.columns.length;
				const columns = NSMutableArray.alloc().initWithCapacity(len);
				for (let i = 0; i < len; i++) {
					const column = options.columns[i];
					const newColumn = NSCPdfColumnDef.alloc().initWithHeaderDataKey(column.header, column.dataKey);
					columns.insertObjectAtIndex(newColumn, i);
				}
				opts.columns = columns;
			}

			if (options.columnStyles) {
				const keys = Object.keys(options.columnStyles);
				const columnStyles = NSMutableDictionary.alloc().initWithCapacity(keys.length);
				for (const key of keys) {
					const style = options.columnStyles[key];
					const styleDef = parseStyleDef(style);
					columnStyles.setValueForKey(styleDef, key);
				}
				opts.columnStyles = columnStyles;
			}

			if (options.styles) {
				opts.styles = parseStyleDef(options.styles);
			}

			if (options.alternateRowsStyles) {
				opts.alternateRowsStyles = parseStyleDef(options.alternateRowsStyles);
			}

			if (options.headStyles) {
				opts.headStyles = parseStyleDef(options.headStyles);
			}

			if (options.bodyStyles) {
				opts.bodyStyles = parseStyleDef(options.bodyStyles);
			}

			if (options.footStyles) {
				opts.footStyles = parseStyleDef(options.footStyles);
			}

			const margin = parseBox(options.margin);
			if (margin) {
				const [top, right, bottom, left] = margin;
				opts.margin = NSCPdfMargin.alloc().init(top, left, bottom, right);
			}

			if (options.pageBreak) {
				opts.pageBreak = parsePageBreak(options.pageBreak) as NSCPdfPageBreak;
			}

			opts.head = parseTableCellOrString(options.head) as never;

			opts.body = parseTableCellOrString(options.body) as never;

			opts.foot = parseTableCellOrString(options.foot) as never;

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
						opts.showHead = NSCPdfShowHead.EveryPage;
						break;
					case 'firstPage':
						opts.showHead = NSCPdfShowHead.FirstPage;
						break;
					case 'never':
						opts.showHead = NSCPdfShowHead.Never;
						break;
				}
			}

			if (options.showFoot) {
				switch (options.showFoot) {
					case 'everyPage':
						opts.showFoot = NSCPdfShowFoot.EveryPage;
						break;
					case 'lastPage':
						opts.showFoot = NSCPdfShowFoot.LastPage;
						break;
					case 'never':
						opts.showFoot = NSCPdfShowFoot.Never;
						break;
				}
			}

			if (options.theme) {
				switch (options.theme) {
					case 'striped':
						opts.theme = NSCPdfTableTheme.Striped;
						break;
					case 'grid':
						opts.theme = NSCPdfTableTheme.Grid;
						break;
					case 'plain':
					case 'Plain':
						opts.theme = NSCPdfTableTheme.Plain;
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

	static openSync(path: string, password?: string, options?: PDFDocumentOptions): PDFDocument {
		let native: NSCPdfDocument;
		try {
			native = NSCPdf.instance.openError(resolvePath(path), password ?? null);
		} catch (error) {
			throw nativeError(error);
		}
		return PDFDocument.wrap(native, options);
	}

	static open(path: string, password?: string, options?: PDFDocumentOptions): Promise<PDFDocument> {
		return new Promise((resolve, reject) => {
			NSCPdf.instance.openAsync(resolvePath(path), password ?? null, (document, error) => {
				if (document) {
					resolve(PDFDocument.wrap(document, options));
				} else {
					reject(nativeError(error));
				}
			});
		});
	}

	static fromBuffer(data: ArrayBuffer | Uint8Array, password?: string, options?: PDFDocumentOptions): Promise<PDFDocument> {
		const buffer = exactBuffer(data);
		return new Promise((resolve, reject) => {
			NSCPdf.instance.openDataAsync(buffer as never, password ?? null, (document, error) => {
				if (buffer && document) {
					resolve(PDFDocument.wrap(document, options));
				} else {
					reject(nativeError(error));
				}
			});
		});
	}

	/** @internal */
	static wrap(native: NSCPdfDocument, options?: PDFDocumentOptions): PDFDocument {
		const document = new PDFDocument(native as never);
		document.units = options?.units ?? 'mm';
		document._policy = options?.enforcePermissions ? documentPolicy(options, native.isEncrypted, native.permissions) : documentPolicy(options, false, 0);
		return document;
	}

	/** Unit of coordinate inputs and page sizes. */
	get units(): Units {
		return this._units;
	}

	set units(value: Units) {
		this._units = value ?? 'mm';
		this[native_].units = unitFor(this._units);
	}

	private get _scale(): number {
		return pointsPerUnit(this._units);
	}

	get pageCount(): number {
		return this[native_].pageCount;
	}

	get currentPage(): number {
		return this[native_].currentPageIndex + 1;
	}

	get isEncrypted(): boolean {
		return this[native_].isEncrypted;
	}

	get permissions(): PDFPermission[] {
		return permissionsFromBits(this[native_].permissions);
	}

	setPage(page: number) {
		this[native_].setPage(page - 1);
		return this;
	}

	getPageSize(page: number): { width: number; height: number } {
		const size = this[native_].pageSize(page - 1);
		const scale = this._scale;
		return { width: size.width / scale, height: size.height / scale };
	}

	getPageLabel(page: number): string | null {
		return this[native_].pageLabel(page - 1) ?? null;
	}

	insertPage(page: number, size?: PageSize, orientation?: 'portrait' | 'landscape') {
		assertWritable(this._policy, WRITE_ASSEMBLE, 'insertPage');
		this[native_].insertPage(page - 1, size ? parsePageSize(size) : null, orientation === 'landscape' ? NSCPdfOrientation.Landscape : NSCPdfOrientation.Portrait);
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
		this[native_].movePages(
			pages.map((page) => page - 1),
			to - 1,
		);
		return this;
	}

	getPageRotation(page: number): PDFRotation {
		const rotation = this[native_].pageRotation(page - 1);
		return (rotation < 0 ? 0 : rotation) as PDFRotation;
	}

	setPageRotation(page: number, rotation: PDFRotation) {
		assertWritable(this._policy, WRITE_ASSEMBLE, 'setPageRotation');
		this[native_].setPageRotation(page - 1, rotation);
		return this;
	}

	importPages(source: PDFDocument, pages?: number[], insertAt?: number) {
		assertWritable(this._policy, WRITE_ASSEMBLE, 'importPages');
		const at = typeof insertAt === 'number' ? insertAt - 1 : this.pageCount;
		this[native_].importPages(source[native_], pages ? pages.map((page) => page - 1) : null, at);
		return this;
	}

	append(source: PDFDocument) {
		assertWritable(this._policy, WRITE_ASSEMBLE, 'append');
		return this.importPages(source);
	}

	extractPages(pages: number[]): PDFDocument {
		const native = this[native_].extractPages(pages.map((page) => page - 1));
		if (!native) {
			throw new Error('Unable to extract pages');
		}
		return PDFDocument.wrap(native, { units: this._units });
	}

	private _addLink(page: number, x: number, y: number, width: number, height: number, target: PDFLinkTarget) {
		if ('url' in target && target.url) {
			this[native_].addUriLink(page, x, y, width, height, target.url);
		} else if (typeof (target as PDFDestination).page === 'number') {
			const destination = target as PDFDestination;
			this[native_].addPageLink(page, x, y, width, height, destination.page - 1, destination.x ?? NaN, destination.y ?? NaN, destination.zoom ?? NaN);
		}
	}

	link(x: number, y: number, width: number, height: number, target: PDFLinkTarget) {
		assertWritable(this._policy, WRITE_ANNOTATE, 'link');
		const scale = this._scale;
		this._addLink(this.currentPage - 1, x * scale, y * scale, width * scale, height * scale, target);
		return this;
	}

	textWithLink(text: string, x: number, y: number, target: PDFLinkTarget & TextOptions) {
		assertWritable(this._policy, WRITE_CONTENT | WRITE_ANNOTATE, 'textWithLink');
		this.text(text, x, y, target);
		const bounds = this[native_].lastTextBounds();
		const page = this.currentPage - 1;
		for (let i = 0, count = bounds.count - 3; i < count; i += 4) {
			const width = bounds.objectAtIndex(i + 2) as number;
			if (width > 0) {
				this._addLink(page, bounds.objectAtIndex(i) as number, bounds.objectAtIndex(i + 1) as number, width, bounds.objectAtIndex(i + 3) as number, target);
			}
		}
		return this;
	}

	getLinks(page: number): PDFLink[] {
		return parseJson<PDFLink[]>(this[native_].linksJson(page - 1), []);
	}

	linkAt(page: number, x: number, y: number): PDFLink | null {
		return parseJson<PDFLink>(this[native_].linkAt(page - 1, x, y), null);
	}

	getOutline(): PDFOutlineItem[] {
		return parseJson<PDFOutlineItem[]>(this[native_].outlineJson(), []);
	}

	setOutline(items: PDFOutlineItem[]) {
		assertWritable(this._policy, WRITE_ASSEMBLE, 'setOutline');
		const flat = flattenOutline(items ?? []);
		this[native_].setOutline(flat.titles, flat.urls, flat.depths, flat.pages, flat.coordinates, flat.open as never);
		return this;
	}

	getProperties(): PDFProperties {
		return parseProperties(this[native_].metadataJson());
	}

	setProperties(properties: PDFProperties) {
		assertWritable(this._policy, WRITE_CONTENT, 'setProperties');
		if (properties) {
			for (let i = 0; i < METADATA_KEYS.length; i++) {
				const value = metadataValue(properties, METADATA_KEYS[i]);
				if (value !== undefined) {
					this[native_].setMetadata(i, value);
				}
			}
		}
		return this;
	}

	getText(page: number): string {
		return this[native_].pageText(page - 1) ?? '';
	}

	search(query: string, options?: PDFSearchOptions): Promise<PDFSearchMatch[]> {
		const signal = options?.signal;
		if (signal?.aborted) {
			return Promise.reject(abortError());
		}
		return new Promise((resolve, reject) => {
			const matches: PDFSearchMatch[] = [];
			const pageCount = this.pageCount;
			const onPage = options?.onPage;
			const startPage = typeof options?.startPage === 'number' ? Math.max(0, options.startPage - 1) : 0;
			const task = this[native_].search(
				query ?? '',
				!!options?.matchCase,
				!!options?.wholeWord,
				startPage,
				(data) => {
					decodeSearchRecords(floats(data), (page, found, pagesSearched) => {
						for (let i = 0; i < found.length; i++) {
							matches.push(found[i]);
						}
						onPage?.(page, found, pagesSearched, pageCount);
					});
				},
				() => {
					signal?.removeEventListener('abort', onAbort);
					if (signal?.aborted) {
						reject(abortError());
					} else {
						resolve(matches);
					}
				},
			);
			const onAbort = () => task.cancel();
			signal?.addEventListener('abort', onAbort);
		});
	}

	private _renderArgs(page: number, options?: PDFRenderOptions): [number, number, number, boolean, boolean, UIColor | null] {
		const size = this[native_].pageSize(page - 1);
		if (!size || size.width <= 0 || size.height <= 0) {
			throw new Error(`Invalid page ${page}`);
		}
		const pixels = renderSize(size.width, size.height, options);
		return [page - 1, pixels.width, pixels.height, options?.annotations ?? this._policy.annotations, options?.forms ?? this._policy.forms, uiColor(renderBackground(options))];
	}

	renderPageSync(page: number, options?: PDFRenderOptions): ImageSource {
		const [index, width, height, annotations, forms, background] = this._renderArgs(page, options);
		const image = this[native_].renderPage(index, width, height, annotations, forms, background);
		if (!image) {
			throw new Error(`Unable to render page ${page}`);
		}
		return new ImageSource(image);
	}

	renderPage(page: number, options?: PDFRenderOptions): Promise<ImageSource> {
		return new Promise((resolve, reject) => {
			try {
				const [index, width, height, annotations, forms, background] = this._renderArgs(page, options);
				this[native_].renderPageAsync(index, width, height, annotations, forms, background, (image) => {
					if (image) {
						resolve(new ImageSource(image));
					} else {
						reject(new Error(`Unable to render page ${page}`));
					}
				});
			} catch (error) {
				reject(error);
			}
		});
	}

	outputSync(options?: PDFSaveOptions): ArrayBuffer {
		try {
			return interop.bufferFromData(this[native_].outputError(saveOptions(options)));
		} catch (error) {
			throw nativeError(error);
		}
	}

	output(options?: PDFSaveOptions): Promise<ArrayBuffer> {
		return new Promise((resolve, reject) => {
			this[native_].outputAsync(saveOptions(options), (data, error) => {
				if (data) {
					resolve(interop.bufferFromData(data));
				} else {
					reject(nativeError(error));
				}
			});
		});
	}

	saveSync(path: string, options?: PDFSaveOptions): boolean {
		try {
			this[native_].saveWithOptionsError(resolvePath(path), saveOptions(options));
			return true;
		} catch (error) {
			console.error('Error saving PDF document', nativeError(error).message);
			return false;
		}
	}

	save(path: string, options?: PDFSaveOptions): Promise<void> {
		return new Promise((resolve, reject) => {
			this[native_].saveWithOptionsAsync(resolvePath(path), saveOptions(options), (error) => {
				if (error) {
					reject(nativeError(error));
				} else {
					resolve();
				}
			});
		});
	}

	close() {
		this[native_].close();
	}
}
