import { Color, Http, ImageSource, knownFolders, path as fsPath, Utils } from '@nativescript/core';
import {
	annotationsEnabledProperty,
	copyEnabledProperty,
	documentOptionsProperty,
	documentPolicy,
	doubleTapZoomEnabledProperty,
	exactBuffer,
	fitModeProperty,
	formsEnabledProperty,
	linksEnabledProperty,
	maxZoomProperty,
	minZoomProperty,
	pageBackgroundColorProperty,
	pageSpacingProperty,
	pagingEnabledProperty,
	PDFFitMode,
	PDFScrollDirection,
	PDFViewBase,
	scrollDirectionProperty,
	scrollEnabledProperty,
	searchCurrentColorProperty,
	searchHighlightColorProperty,
	searchHighlightsEnabledProperty,
	srcProperty,
	textSelectionEnabledProperty,
	toNumber,
	viewAnnotations,
	viewCopy,
	viewForms,
	zoomEnabledProperty,
} from '../../common';
import type { DocumentPolicy } from '../../common';
import type { PDFDestination, PDFLink, PDFOutlineItem, PDFSearchMatch, PDFSearchOptions } from '../..';
import { Native } from '../../native-module';
import type { NativeViewEvent, NSCPdfView } from '../../native-module';
import { argb, destinationFrom, native_, PDFDocument, rectAt, rectsOf, resolvePath } from './document';

let downloads = 0;

/** The shared Linux/Windows PDFView; hosts provide the native widget around `_view`. */
export abstract class PDFViewDesktop extends PDFViewBase {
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

	protected _view: NSCPdfView;
	private _document: PDFDocument;
	/** The wrapper passed to `document`, kept when the view reports it loaded. */
	private _assigned: PDFDocument;
	private _pendingZoom: number;
	private _loadToken = 0;
	private _query = '';

	protected abstract readonly _mode: 'gtk' | 'xaml';

	protected _createView(): NSCPdfView {
		const view = new Native.NSCPdfView(this._mode) as NSCPdfView;
		const ref = new WeakRef(this);
		view.setEventHandler((event) => ref.deref()?._onNativeEvent(event));
		view.setZoomLimits(this.minZoom, this.maxZoom, true);
		view.pageSpacing = toNumber(this.pageSpacing, 16);
		view.linksEnabled = this.linksEnabled !== false;
		view.textSelectionEnabled = this.textSelectionEnabled !== false;
		view.zoomEnabled = this.zoomEnabled !== false;
		view.doubleTapZoomEnabled = this.doubleTapZoomEnabled !== false;
		view.scrollEnabled = this.scrollEnabled !== false;
		view.searchHighlightsEnabled = this.searchHighlightsEnabled !== false;
		this._view = view;
		this._applyPolicy();
		return view;
	}

	/** The loaded document's policy, or the one `documentOptions` gives while the view opens a file itself. */
	private get _policy(): DocumentPolicy {
		return this._document?._policy ?? documentPolicy(this.documentOptions, false, 0);
	}

	private _applyPolicy() {
		const view = this._view;
		if (!view) {
			return;
		}
		const policy = this._policy;
		view.copyEnabled = viewCopy(this, policy);
		view.setLayers(viewAnnotations(this, policy), viewForms(this, policy));
	}

	/** Called after `zoomEnabled` or `scrollEnabled` changes. */
	protected _interactionChanged(): void {}

	initNativeView(): void {
		super.initNativeView();
		if (this._document) {
			this._view.setDocument(this._document[native_]);
		}
	}

	disposeNativeView(): void {
		this._loadToken++;
		this._view?.setEventHandler(null);
		this._view?.dispose();
		this._view = null;
		super.disposeNativeView();
	}

	protected _onNativeEvent(event: NativeViewEvent): void {
		switch (event.type) {
			case 'loaded': {
				const document = this._view?.document;
				if (document && !this._assigned && this._document?.native !== document) {
					this._document = PDFDocument._wrap(document, this.documentOptions);
				}
				this._applyPolicy();
				this._applyPendingZoom();
				this.notify({ eventName: PDFViewDesktop.documentLoadedEvent, object: this });
				break;
			}
			case 'error':
				this.notify({ eventName: PDFViewDesktop.documentErrorEvent, object: this, error: new Error(event.text) });
				break;
			case 'pageChanged':
				this.notify({ eventName: PDFViewDesktop.pageChangedEvent, object: this, currentPage: (event.page ?? 0) + 1 });
				break;
			case 'zoomChanged':
				this.notify({ eventName: PDFViewDesktop.zoomChangedEvent, object: this, zoom: this.zoom });
				break;
			case 'linkTap':
				this._onLinkTap(event);
				break;
			case 'searchProgress':
				this.notify({ eventName: PDFViewDesktop.searchProgressEvent, object: this, query: this._query, pagesSearched: event.value ?? 0, pageCount: event.page ?? 0, matchCount: event.count ?? 0 });
				break;
			case 'searchDone':
				this.notify({ eventName: PDFViewDesktop.searchFinishedEvent, object: this, query: this._query, matchCount: event.count ?? 0, cancelled: !!event.cancelled });
				break;
			case 'searchMatch':
				this.notify({
					eventName: PDFViewDesktop.searchMatchChangedEvent,
					object: this,
					index: event.value ?? -1,
					match: { page: (event.page ?? 0) + 1, index: event.index ?? 0, length: event.length ?? 0, rects: rectsOf(event.rects) },
				});
				break;
			case 'selectionChanged':
				this.notify({ eventName: PDFViewDesktop.selectionChangedEvent, object: this, text: this._policy.copyAllowed ? event.text ?? '' : '', page: typeof event.page === 'number' ? event.page + 1 : 0, rects: rectsOf(event.rects) });
				break;
			case 'frame':
			case 'scrollRequest':
				break;
			default:
				if (this.hasListeners(event.type)) {
					this.notify({ ...event, eventName: event.type, object: this } as never);
				}
		}
	}

	private _onLinkTap(event: NativeViewEvent) {
		const doc = this._view?.document;
		const link: PDFLink = { page: (event.page ?? 0) + 1, rect: event.rects ? rectAt(event.rects, 0) : { x: 0, y: 0, width: 0, height: 0 } };
		if (typeof event.target === 'number' && doc) {
			link.destination = destinationFrom(doc, event.target, event.x, event.y, event.zoom);
		} else if (event.uri) {
			link.url = event.uri;
		}
		const data = { eventName: PDFViewDesktop.linkTapEvent, object: this, link, cancel: false };
		this.notify(data);
		if (data.cancel) {
			return;
		}
		if (link.destination) {
			this.goTo(link.destination);
		} else if (link.url) {
			Utils.openUrl(link.url);
		}
	}

	get currentPage(): number {
		const view = this._view;
		return view && view.pageCount > 0 ? view.currentPage + 1 : 0;
	}

	get pageCount(): number {
		return this._view?.pageCount || this._document?.count() || 0;
	}

	/** Relative to the fit mode's scale, as on iOS and Android. */
	get zoom(): number {
		const view = this._view;
		if (!view || view.pageCount === 0) {
			return this._pendingZoom ?? 1;
		}
		return view.zoom / (view.fitZoom || 1);
	}

	set zoom(value: number) {
		this.zoomTo(toNumber(value, 1), false);
	}

	get document(): PDFDocument {
		return this._document;
	}

	set document(value: PDFDocument) {
		if (value instanceof PDFDocument) {
			this._loadToken++;
			this._document = this._assigned = value;
			this._applyPolicy();
			this._view?.setDocument(value[native_]);
		}
	}

	goToPage(page: number, animated = true) {
		this._view?.goToPage(Math.max(0, toNumber(page, 1) - 1));
	}

	goTo(destination: PDFDestination, animated = true) {
		if (!destination) {
			return;
		}
		const page = Math.max(0, toNumber(destination.page, 1) - 1);
		const hasPoint = typeof destination.x === 'number' || typeof destination.y === 'number';
		if (hasPoint) {
			this._view?.goToPage(page, destination.x ?? 0, destination.y ?? 0);
		} else {
			this._view?.goToPage(page);
		}
	}

	get selectedText(): string {
		return this._policy.copyAllowed ? this._view?.selectedText ?? '' : '';
	}

	clearSelection() {
		this._view?.clearSelection();
	}

	get searchMatches(): PDFSearchMatch[] {
		const view = this._view;
		if (!view) {
			return [];
		}
		const { matches, rects } = view.searchMatches();
		const out: PDFSearchMatch[] = new Array(matches.length / 5);
		for (let i = 0, n = 0; i + 4 < matches.length; i += 5) {
			out[n++] = { page: matches[i] + 1, index: matches[i + 1], length: matches[i + 2], rects: rectsOf(rects, matches[i + 3], matches[i + 4]) };
		}
		return out;
	}

	get searchMatchIndex(): number {
		return this._view?.searchState()[5] ?? -1;
	}

	search(query: string, options: Omit<PDFSearchOptions, 'signal' | 'onPage'> = {}) {
		const view = this._view;
		if (!view) {
			return;
		}
		this._query = query ?? '';
		const flags = (options.matchCase ? 1 : 0) | (options.wholeWord ? 2 : 0);
		view.search(this._query, flags, typeof options.startPage === 'number' ? Math.max(0, options.startPage - 1) : null);
	}

	cancelSearch() {
		this._view?.cancelSearch();
	}

	clearSearch() {
		const view = this._view;
		if (!view) {
			return;
		}
		const had = view.searchState()[5] >= 0;
		view.clearSearch();
		this._query = '';
		if (had) {
			this.notify({ eventName: PDFViewDesktop.searchMatchChangedEvent, object: this, index: -1, match: null });
		}
	}

	nextMatch(animated = true) {
		this._view?.searchNext();
	}

	previousMatch(animated = true) {
		this._view?.searchPrevious();
	}

	getOutline(): PDFOutlineItem[] {
		return this.document?.getOutline() ?? [];
	}

	renderThumbnail(page: number, maxWidth: number, maxHeight: number): Promise<ImageSource> {
		const document = this.document;
		if (!document) {
			return Promise.reject(new Error('No document loaded'));
		}
		const policy = document._policy;
		return document.renderPage(page, { width: maxWidth, height: maxHeight, annotations: viewAnnotations(this, policy), forms: viewForms(this, policy) });
	}

	zoomTo(scale: number, animated = true) {
		const view = this._view;
		if (view && view.pageCount > 0) {
			view.zoomTo(scale * (view.fitZoom || 1));
		} else {
			this._pendingZoom = scale;
		}
	}

	/** Large buffers are copied once into native memory and parsed off the UI thread. */
	loadFromBuffer(value: ArrayBuffer | Uint8Array, password?: string) {
		this._loadToken++;
		this._assigned = undefined;
		this._view?.loadBytes(new Uint8Array(exactBuffer(value)), password ?? null);
	}

	private _applyPendingZoom() {
		if (this._pendingZoom !== undefined) {
			const scale = this._pendingZoom;
			this._pendingZoom = undefined;
			this.zoomTo(scale, false);
		}
	}

	private async _load(src: string) {
		const view = this._view;
		const token = ++this._loadToken;
		this._assigned = undefined;
		if (!src) {
			view.setDocument(null);
			return;
		}
		if (!src.startsWith('https://') && !src.startsWith('http://')) {
			view.loadFile(resolvePath(src), null);
			return;
		}
		const target = fsPath.join(knownFolders.temp().path, `nsc-pdf-${Date.now()}-${downloads++}.pdf`);
		try {
			const file = await Http.getFile(src, target);
			if (token === this._loadToken && this._view) {
				this._view.loadFile(file?.path ?? target, null);
			}
		} catch (error) {
			if (token === this._loadToken) {
				this.notify({ eventName: PDFViewDesktop.documentErrorEvent, object: this, error });
			}
		}
	}

	[srcProperty.setNative](value: string) {
		this._load(value);
	}

	[minZoomProperty.setNative](value: number) {
		this._view.setZoomLimits(value, this.maxZoom, true);
	}

	[maxZoomProperty.setNative](value: number) {
		this._view.setZoomLimits(this.minZoom, value, true);
	}

	[fitModeProperty.setNative](value: PDFFitMode) {
		this._view.setFitMode(value === 'page' ? 'page' : 'width');
	}

	[scrollDirectionProperty.setNative](value: PDFScrollDirection) {
		this._view.setScrollDirection(value === 'horizontal' ? 'horizontal' : 'vertical');
	}

	[pagingEnabledProperty.setNative](value: boolean) {
		this._view.pagingEnabled = !!value;
	}

	[pageSpacingProperty.setNative](value: number) {
		this._view.pageSpacing = toNumber(value, 16);
	}

	[pageBackgroundColorProperty.setNative](value: Color) {
		this._view.setColors(value instanceof Color ? argb(value) : 0xffffffff, null);
	}

	[linksEnabledProperty.setNative](value: boolean) {
		this._view.linksEnabled = value !== false;
	}

	[textSelectionEnabledProperty.setNative](value: boolean) {
		this._view.textSelectionEnabled = value !== false;
	}

	[zoomEnabledProperty.setNative](value: boolean) {
		this._view.zoomEnabled = value !== false;
		this._interactionChanged();
	}

	[doubleTapZoomEnabledProperty.setNative](value: boolean) {
		this._view.doubleTapZoomEnabled = value !== false;
	}

	[scrollEnabledProperty.setNative](value: boolean) {
		this._view.scrollEnabled = value !== false;
		this._interactionChanged();
	}

	[copyEnabledProperty.setNative](value: boolean) {
		this._applyPolicy();
	}

	[searchHighlightsEnabledProperty.setNative](value: boolean) {
		this._view.searchHighlightsEnabled = value !== false;
	}

	[annotationsEnabledProperty.setNative](value: boolean) {
		this._applyPolicy();
	}

	[formsEnabledProperty.setNative](value: boolean) {
		this._applyPolicy();
	}

	[documentOptionsProperty.setNative](value: unknown) {
		this._applyPolicy();
	}

	[searchHighlightColorProperty.setNative](value: Color) {
		this._view.setSearchColors(value instanceof Color ? argb(value) : argb(searchHighlightColorProperty.defaultValue), null);
	}

	[searchCurrentColorProperty.setNative](value: Color) {
		this._view.setSearchColors(null, value instanceof Color ? argb(value) : argb(searchCurrentColorProperty.defaultValue));
	}
}
