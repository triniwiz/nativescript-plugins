// pdf.node (src-native/desktop)

export interface NativeViewEvent {
	type: 'frame' | 'loaded' | 'error' | 'pageChanged' | 'zoomChanged' | 'scrollRequest' | 'tap' | 'linkTap' | 'selectionChanged' | 'searchProgress' | 'searchDone' | 'searchMatch';
	page?: number;
	value?: number;
	x?: number;
	y?: number;
	zoom?: number;
	count?: number;
	text?: string;
	uri?: string;
	/** Flat [left, top, right, bottom] rects in view space. */
	rects?: number[];
	index?: number;
	length?: number;
	/** Destination page index of a link. */
	target?: number;
	cancelled?: boolean;
}

/** Typed arrays come back as a plain `[]` when empty. */
export type F32List = Float32Array | number[];
export type U32List = Uint32Array | number[];

export interface NSCPdfLink {
	/** [left, top, right, bottom] in view space (points, top-left origin). */
	rect: number[];
	kind: 'page' | 'uri' | 'external' | 'unsupported';
	pageIndex?: number;
	x?: number;
	y?: number;
	zoom?: number;
	uri?: string;
}

export interface NSCPdfPageMatches {
	pageIndex: number;
	/** [charStart, charCount, rectStart, rectCount] per match. */
	matches: U32List;
	/** [left, top, right, bottom] per rect. */
	rects: F32List;
}

export interface NSCPdfSearchBatch {
	results: NSCPdfPageMatches[];
	pagesSearched: number;
	pageCount: number;
	totalMatches: number;
	done: boolean;
	cancelled: boolean;
}

export interface NSCPdfSaveOptions {
	incremental?: boolean;
	version?: number;
	removeSecurity?: boolean;
	userPassword?: string;
	ownerPassword?: string;
	permissions?: number;
	algorithm?: 'rc4' | 'aes128' | 'aes256';
	encryptMetadata?: boolean;
}

export interface NSCPdfViewMatches {
	/** [page, charStart, charCount, rectStart, rectCount] per match. */
	matches: U32List;
	/** [left, top, right, bottom] per rect. */
	rects: F32List;
}

export interface NSCPdfFrame {
	width: number;
	height: number;
	data: Uint8Array;
	ops: number;
}

export declare class NSCPdfImage {
	static fromEncoded(data: Uint8Array): NSCPdfImage;
	static fromRgba(data: Uint8Array, width: number, height: number): NSCPdfImage;
	static fromEncodedAsync(data: Uint8Array): Promise<NSCPdfImage>;
	static fromRgbaAsync(data: Uint8Array, width: number, height: number): Promise<NSCPdfImage>;
	readonly width: number;
	readonly height: number;
}

export declare class NSCPdfSearch {
	cancel(): void;
}

export declare class NSCPdfDocument {
	/** units: 0 mm, 1 pt, 2 cm, 3 in. */
	constructor(units?: number, size?: string, landscape?: boolean);
	static open(path: string, password?: string | null): NSCPdfDocument;
	static openAsync(path: string, password?: string | null): Promise<NSCPdfDocument>;
	static fromBytes(data: Uint8Array, password?: string | null): NSCPdfDocument;
	static fromBytesAsync(data: Uint8Array, password?: string | null): Promise<NSCPdfDocument>;
	static createEmpty(): NSCPdfDocument;

	readonly closed: boolean;
	readonly revision: number;
	units: number;
	readonly pageCount: number;
	readonly currentPage: number;
	readonly width: number;
	readonly height: number;
	readonly permissions: number;
	readonly isEncrypted: boolean;
	lineWidth: number;
	fontSize: number;
	close(): void;
	/** View-space [left, top, right, bottom] of the object drawn last on the current page. */
	lastObjectBounds(): number[] | null;
	/** View-space [x, y, width, height] per line drawn by the last text call. */
	lastTextBounds(): number[];
	/** [width, height] in points. */
	pageSize(index: number): number[] | null;
	/** width/height in document units. */
	insertPage(index: number, size?: string | null, width?: number | null, height?: number | null, landscape?: boolean | null): void;
	/** PNG bytes; background 0xAARRGGBB, 0 for transparent. */
	renderPage(index: number, scale?: number | null, width?: number | null, height?: number | null, annotations?: boolean | null, background?: number | null, forms?: boolean | null): Uint8Array;
	renderPageAsync(index: number, scale?: number | null, width?: number | null, height?: number | null, annotations?: boolean | null, background?: number | null, forms?: boolean | null): Promise<Uint8Array>;

	addFont(path: string, id: string, style: string, weight: string, encoding: string): boolean;
	addFontBytes(data: Uint8Array, id: string, style: string, weight: string, encoding: string): boolean;
	setFont(name: string, style: string, weight?: string | null): void;
	/** options: packed text layout, see TEXT_OPTION_COUNT in document.rs. */
	text(text: string, x: number, y: number, options?: Float64Array | null): void;
	/** style: 0 S, 1 F, 2 DF, 3 FD. */
	rect(x: number, y: number, width: number, height: number, style?: number): void;
	roundedRect(x: number, y: number, width: number, height: number, rx: number, ry: number, style?: number): void;
	circle(x: number, y: number, r: number, style?: number): void;
	ellipse(x: number, y: number, rx: number, ry: number, style?: number): void;
	addImage(data: Uint8Array, x: number, y: number, width?: number | null, height?: number | null): void;
	addImageRaw(data: Uint8Array, imageWidth: number, imageHeight: number, x: number, y: number, width?: number | null, height?: number | null): void;
	addPdfImage(image: NSCPdfImage, x: number, y: number, width?: number | null, height?: number | null): void;
	setFontColor(r: number, g: number, b: number, a?: number): void;
	setFillColor(r: number, g: number, b: number, a?: number): void;
	setDrawColor(r: number, g: number, b: number, a?: number): void;
	addPage(size?: string | null, width?: number | null, height?: number | null, landscape?: boolean | null): void;
	setPage(index: number): void;
	table(json: string, willDrawPage?: ((data: any) => void) | null, didDrawPage?: ((data: any) => void) | null, willDrawCell?: ((data: any) => boolean | void) | null, didDrawCell?: ((data: any) => void) | null): number[];

	/** [width, height] per page in points. */
	pageSizes(): F32List;
	pageLabel(index: number): string | null;
	pageRotation(index: number): number;
	pageToView(index: number, x: number, y: number): number[];
	viewToPage(index: number, x: number, y: number): number[];
	setPageCacheCapacity(capacity: number): void;
	charCount(index: number): number;
	pageText(index: number): string;
	textRange(index: number, start: number, count: number): string;
	textInRect(index: number, left: number, top: number, right: number, bottom: number): string;
	charIndexAtPoint(index: number, x: number, y: number, tolerance?: number): number;
	charBox(index: number, charIndex: number): number[] | null;
	charBoxes(index: number): F32List;
	textRects(index: number, start: number, count: number): F32List;
	wordAt(index: number, charIndex: number): number[] | null;
	wordBoxes(index: number): F32List;
	/** flags: 1 match case, 2 whole word, 4 consecutive. */
	searchPage(index: number, query: string, flags?: number): NSCPdfPageMatches;
	search(query: string, flags: number | undefined | null, startPage: number | undefined | null, onProgress: (batch: NSCPdfSearchBatch) => void): NSCPdfSearch;
	pageLinks(index: number): NSCPdfLink[];
	linkAtPoint(index: number, x: number, y: number): NSCPdfLink | null;
	webLinks(index: number): { url: string; start: number; count: number; rects: F32List }[];
	outline(): string;
	/** PDFLink[] JSON with view-space rects and destinations. */
	linksJson(index: number): string;
	linkAtJson(index: number, x: number, y: number): string | null;
	/** PDFOutlineItem[] JSON with view-space destinations. */
	outlineJson(): string;
	setOutline(json: string): void;
	metadata(): string;
	setMetadata(json: string): void;

	/** format: 0 RGBA, 1 BGRA; background 0xAARRGGBB; flags: 1 annotations, 2 LCD text, 4 grayscale, 8 limited cache, 16 printing. */
	renderTile(index: number, scale: number, x: number, y: number, width: number, height: number, buffer: Uint8Array, stride?: number | null, format?: number, background?: number, flags?: number): void;
	renderTileAsync(index: number, scale: number, x: number, y: number, width: number, height: number, buffer: Uint8Array, stride?: number | null, format?: number, background?: number, flags?: number): Promise<void>;
	renderedPageSize(index: number, scale: number): number[] | null;
	renderThumbnail(index: number, maxWidth: number, maxHeight: number, buffer: Uint8Array, format?: number, background?: number, flags?: number): number[];
	thumbnailSize(index: number, maxWidth: number, maxHeight: number): number[] | null;

	insertBlankPage(index: number, width: number, height: number): void;
	removePage(index: number): void;
	removePages(start: number, count: number): void;
	setPageRotation(index: number, degrees: number): void;
	movePages(indices: Uint32Array, destination: number): void;
	reorderPages(order: Uint32Array): void;
	importPages(source: NSCPdfDocument, pages?: Uint32Array | null, insertAt?: number | null): void;
	appendDocument(source: NSCPdfDocument): void;
	extractPages(pages: Uint32Array): NSCPdfDocument;
	addUriLink(index: number, left: number, top: number, right: number, bottom: number, uri: string): void;
	addPageLink(index: number, left: number, top: number, right: number, bottom: number, page: number, x?: number | null, y?: number | null, zoom?: number | null): void;

	save(options?: NSCPdfSaveOptions | null): Uint8Array;
	saveAsync(options?: NSCPdfSaveOptions | null): Promise<Uint8Array>;
	saveToPath(path: string, options?: NSCPdfSaveOptions | null): void;
	saveToPathAsync(path: string, options?: NSCPdfSaveOptions | null): Promise<void>;
}

export declare class NSCPdfView {
	constructor(mode?: 'gtk' | 'xaml' | 'offscreen');
	readonly mode: string;
	/** Linux: the GtkWidget* to hand to NativeScript. */
	readonly widget: number;
	readonly loading: boolean;
	readonly document: NSCPdfDocument | null;
	readonly pageCount: number;
	readonly currentPage: number;
	readonly scrollX: number;
	readonly scrollY: number;
	readonly contentWidth: number;
	readonly contentHeight: number;
	readonly zoom: number;
	/** The zoom the fit mode asks for, ignoring limits. */
	readonly fitZoom: number;
	readonly minZoom: number;
	readonly maxZoom: number;
	readonly fitMode: string;
	readonly scrollDirection: string;
	readonly selectedText: string;
	readonly pending: number;
	pagingEnabled: boolean;
	pageSpacing: number;

	setEventHandler(handler: ((event: NativeViewEvent) => void) | null): void;
	setDocument(document: NSCPdfDocument | null): void;
	loadFile(path: string, password?: string | null): void;
	loadBytes(data: Uint8Array, password?: string | null): void;
	setViewport(width: number, height: number, scale?: number): void;
	setHostScroll(x: number, y: number, zoom?: number): void;
	scrollTo(x: number, y: number): void;
	scrollBy(dx: number, dy: number): void;
	/** Content size at zoom 1. */
	baseContentSize(): number[];
	zoomTo(zoom: number, x?: number, y?: number): void;
	/** relative: limits are multiples of fitZoom. */
	setZoomLimits(min: number, max: number, relative?: boolean): void;
	/** Absolute [min, max]. */
	zoomBounds(): number[];
	goToPage(page: number, x?: number, y?: number): void;
	setFitMode(mode: 'none' | 'width' | 'height' | 'page' | 'auto'): void;
	setScrollDirection(direction: 'vertical' | 'horizontal'): void;
	/** 0xAARRGGBB. */
	setColors(pageBackground?: number | null, background?: number | null): void;
	snapTarget(): number[] | null;
	search(query: string, flags?: number | null, startPage?: number | null): void;
	cancelSearch(): void;
	searchMatches(): NSCPdfViewMatches;
	/** 0xAARRGGBB. */
	setSearchColors(highlight?: number | null, current?: number | null): void;
	linksEnabled: boolean;
	textSelectionEnabled: boolean;
	/** User zoom gestures; zoomTo still works when off. */
	zoomEnabled: boolean;
	doubleTapZoomEnabled: boolean;
	/** User scrolling; goToPage and scrollTo still work when off. */
	scrollEnabled: boolean;
	copyEnabled: boolean;
	searchHighlightsEnabled: boolean;
	readonly annotationsEnabled: boolean;
	readonly formsEnabled: boolean;
	setLayers(annotations: boolean, forms: boolean): void;
	/** Toggles between the fit zoom and 2.5× it; false when disabled or nothing is loaded. */
	doubleTapZoom(x: number, y: number): boolean;
	searchNext(): boolean;
	searchPrevious(): boolean;
	clearSearch(): void;
	/** [total, pagesSearched, done, currentPage, currentIndex, ordinal]; -1 when there is no current match. */
	searchState(): number[];
	tap(x: number, y: number): boolean;
	linkAt(x: number, y: number): NSCPdfLink | null;
	hitTest(x: number, y: number): number[] | null;
	selectBegin(x: number, y: number): boolean;
	selectUpdate(x: number, y: number): boolean;
	selectEnd(): void;
	selectWord(x: number, y: number): boolean;
	selectPage(page?: number): void;
	clearSelection(): void;
	selectionRects(): F32List;
	pump(): boolean;
	present(): boolean;
	renderFrame(): NSCPdfFrame;
	attachSurface(pointerKey: string, width: number, height: number): void;
	detachSurface(): void;
	stats(): number[];
	dispose(): void;
}

export declare const Native: {
	init(libraryPath?: string | null): void;
	version(): string;
	NSCPdfDocument: typeof NSCPdfDocument;
	NSCPdfView: typeof NSCPdfView;
	NSCPdfImage: typeof NSCPdfImage;
};
