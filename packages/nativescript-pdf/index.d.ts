import { Color as CoreColor, EventData, File, Image, ImageSource } from '@nativescript/core';
import { BoxInput, PageBreak, PDFFitMode, PDFScrollDirection, PDFViewBase, RotationDirection, TextAlignment, TextBaseline } from './common';

export { BoxInput, PageBreak, PDFFitMode, PDFScrollDirection, RotationDirection, TextAlignment, TextBaseline } from './common';

export type PageSize = 'a0' | 'a1' | 'a2' | 'a3' | 'a4' | 'a5' | 'a6' | 'a7' | 'a8' | 'a9' | 'a10' | 'b0' | 'b1' | 'b2' | 'b3' | 'b4' | 'b5' | 'b6' | 'b7' | 'b8' | 'b9' | 'b10' | 'c0' | 'c1' | 'c2' | 'c3' | 'c4' | 'c5' | 'c6' | 'c7' | 'c8' | 'c9' | 'c10' | 'dl' | 'letter' | 'government-letter' | 'legal' | 'junior-legal' | 'ledger' | 'tabloid' | 'credit-card' | [number, number];

export type DrawStyle = 'S' | 'F' | 'DF' | 'FD';

export type Units = 'mm' | 'cm' | 'inches' | 'points';

export interface TextOptions {
	align?: TextAlignment | 'left' | 'center' | 'right' | 'justify';
	baseline?: TextBaseline | 'alphabetic' | 'ideographic' | 'bottom' | 'top' | 'middle' | 'hanging';
	angle?: number | [number, number, number, number, number, number];
	rotationDirection?: RotationDirection | 'cw' | 'ccw';
	charSpace?: number;
	horizontalScale?: number;
	lineHeightFactor?: number;
	maxWidth?: number;
}

export interface ColumnDef {
	header?: string;
	dataKey?: string;
}

export type FontFamily = 'helvetica' | 'times' | 'courier';

export type FontStyle = 'normal' | 'bold' | 'italic' | 'bolditalic';

export type Overflow = 'linebreak' | 'ellipsize' | 'visible' | 'hidden';

export type Color = [number, number, number] | [number, number, number, number] | number;

export type HorizontalAlign = 'left' | 'center' | 'right';

export type VerticalAlign = 'top' | 'middle' | 'bottom';

export type Padding = BoxInput;

export type CellWidth = 'auto' | 'wrap' | number;

export interface StyleDef {
	font?: FontFamily;
	fontStyle?: FontStyle;
	overflow?: Overflow;
	fillColor?: Color | null;
	textColor?: Color | null;
	cellWidth?: CellWidth;
	minCellWidth?: number;
	minCellHeight?: number;
	horizontalAlign?: HorizontalAlign;
	verticalAlign?: VerticalAlign;
	fontSize?: number;
	cellPadding?: Padding;
	lineColor?: Color | null;
	lineWidth?: number;
}

export type ColumnKey = string | number;

export interface TableCell {
	content: string;
	rowSpan?: number;
	colSpan?: number;
	style?: StyleDef;
}

export type TableCellOrString = TableCell | string;

export type TableTheme = 'striped' | 'grid' | 'plain' | 'Plain';

export type ShowHead = 'everyPage' | 'firstPage' | 'never';

export type ShowFoot = 'everyPage' | 'lastPage' | 'never';

export interface TableOptions {
	styles?: StyleDef;
	alternateRowsStyles?: StyleDef;
	columns?: Array<ColumnDef>;
	columnStyles?: Record<ColumnKey, StyleDef>;
	headStyles?: StyleDef;
	bodyStyles?: StyleDef;
	footStyles?: StyleDef;
	head?: TableCellOrString[][];
	body?: TableCellOrString[][];
	foot?: TableCellOrString[][];
	startX?: number;
	startY?: number;
	position?: [number, number];
	theme?: TableTheme;
	pageBreak?: PageBreak | 'auto' | 'avoid' | 'always';
	showHead?: ShowHead;
	showFoot?: ShowFoot;
	margin?: BoxInput;
}

export declare class HookData {
	readonly index: number;
	readonly x: number;
	readonly y: number;
}

export declare class CellHookData extends HookData {
	readonly colSpan: number;
	readonly columnIndex: number;
	content: string;
	readonly height: number;
	readonly lineCount: number;
	readonly rowIndex: number;
	readonly rowSpan: number;
	readonly section: 'head' | 'body' | 'foot';
	readonly width: number;
}

type NativeImage = any;

export declare class PdfImage {
	readonly width: number;
	readonly height: number;

	static from(source: ImageSource | NativeImage | ArrayBuffer | Uint8Array): PdfImage | null;
	static from(source: Uint8Array, width: number, height: number): PdfImage | null;

	static fromAsync(source: ImageSource | NativeImage | ArrayBuffer | Uint8Array): Promise<PdfImage>;
	static fromAsync(source: Uint8Array, width: number, height: number): Promise<PdfImage>;
}

export type FontWeight = '100' | '200' | '300' | '400' | '500' | '600' | '700' | '800' | '900' | 'normal' | 'bold';

export type FontEncoding = 'StandardEncoding' | 'MacRomanEncoding' | 'Identity-H' | 'WinAnsiEncoding';

export interface IPDFDocument {
	addFileToVFS(filename: string, filecontent: string): this;
	existsFileInVFS(filename: string): boolean;
	getFileFromVFS(filename: string): string;
	addFont(postScriptNameOrFilePath: string | File, id: string, fontStyle: string, fontWeight?: FontWeight, encoding?: FontEncoding): this;
	setFont(fontName: string, fontStyle: string, fontWeight?: string | null): this;
	text(text: string, x: number, y: number, options?: TextOptions): this;
	roundedRect(x: number, y: number, width: number, height: number, rx: number, ry: number, style?: DrawStyle): this;
	circle(x: number, y: number, r: number, style?: DrawStyle): this;
	ellipse(x: number, y: number, rx: number, ry: number, style?: DrawStyle): this;
	rect(x: number, y: number, width: number, height: number, style?: DrawStyle): this;
	addImage(image: Image | ImageSource | PdfImage | NativeImage | Uint8Array, x: number, y: number, width?: number, height?: number): this;
	addImage(data: string, mime: string, x: number, y: number, width?: number, height?: number): this;
	setFontColor(r: number, g: number, b: number, a?: number): this;
	setFillColor(r: number, g: number, b: number, a?: number): this;
	setDrawColor(r: number, g: number, b: number, a?: number): this;
	addPage(size?: PageSize, orientation?: 'portrait' | 'landscape'): this;
	setFontSize(value: number): this;
	getFontSize(): number;
	setLineWidth(value: number): this;
	count(): number;
	getHeight(): number;
	table(options?: TableOptions): { x: number; y: number };
	saveSync(path: string): boolean;
	save(path: string): Promise<void>;
}

export interface PDFDocumentOptions {
	units?: Units;
	/** Mutating ops throw; output, save and extractPages still work. Default false. */
	readOnly?: boolean;
	/** Default for renderPage, thumbnails and views showing this document. Default true. */
	annotations?: boolean;
	/** Form field widgets; same defaults as `annotations`. Default true. */
	forms?: boolean;
	/**
	 * Honour an encrypted file's restrictions. Without 'copy' views offer no Copy and
	 * `selectedText` stays empty (getText and search still work); without 'modify', 'assemble'
	 * or 'annotate' the matching ops throw. Default false.
	 */
	enforcePermissions?: boolean;
}

/** PDF points, origin at the page's top-left corner, with crop box and rotation applied. */
export interface PDFRect {
	x: number;
	y: number;
	width: number;
	height: number;
}

export interface PDFDestination {
	/** 1-based. */
	page: number;
	/** PDF points from the page's top-left corner. */
	x?: number;
	y?: number;
	zoom?: number;
}

export type PDFLinkTarget = { url: string } | PDFDestination;

export interface PDFLink {
	page: number;
	rect: PDFRect;
	url?: string;
	destination?: PDFDestination;
}

export interface PDFOutlineItem {
	title: string;
	destination?: PDFDestination;
	url?: string;
	open?: boolean;
	children?: PDFOutlineItem[];
}

export interface PDFProperties {
	title?: string;
	subject?: string;
	author?: string;
	keywords?: string;
	creator?: string;
	producer?: string;
	creationDate?: Date;
	modificationDate?: Date;
}

export interface PDFSearchOptions {
	matchCase?: boolean;
	wholeWord?: boolean;
	/** 1-based page to start from; the search wraps around. */
	startPage?: number;
	signal?: AbortSignal;
	/** Called for every page searched, with an empty array when it has no matches. */
	onPage?: (page: number, matches: PDFSearchMatch[], pagesSearched: number, pageCount: number) => void;
}

export interface PDFSearchMatch {
	page: number;
	/** Character index of the match in the page text. */
	index: number;
	length: number;
	/** One rect per line the match spans. */
	rects: PDFRect[];
}

export interface PDFRenderOptions {
	/** Pixels per PDF point; ignored when width or height is given. Default 1. */
	scale?: number;
	/** Fit inside these pixel bounds, keeping the aspect ratio. */
	width?: number;
	height?: number;
	/** Default: the document's `annotations` option. */
	annotations?: boolean;
	/** Form field widgets. Default: the document's `forms` option. */
	forms?: boolean;
	/** Default white; null for transparent. */
	background?: CoreColor | string | null;
}

export type PDFPermission = 'print' | 'modify' | 'copy' | 'annotate' | 'fillForms' | 'accessibility' | 'assemble' | 'printHighQuality';

export interface PDFEncryptionOptions {
	userPassword?: string;
	ownerPassword?: string;
	/** Default: all. */
	permissions?: PDFPermission[];
	/** Default 'aes256'. */
	algorithm?: 'aes256' | 'aes128' | 'rc4';
}

export interface PDFSaveOptions {
	/** Append changes to an opened file instead of rewriting it. */
	incremental?: boolean;
	encryption?: PDFEncryptionOptions;
	/** Save an opened encrypted file without its security. */
	removeSecurity?: boolean;
}

export type PDFRotation = 0 | 90 | 180 | 270;

export declare class PDFDocument implements IPDFDocument {
	constructor(options?: PDFDocumentOptions);

	/** Opens an existing file for reading and editing; drawing ops apply to the current page (see setPage). */
	static open(path: string, password?: string, options?: PDFDocumentOptions): Promise<PDFDocument>;
	static openSync(path: string, password?: string, options?: PDFDocumentOptions): PDFDocument;
	static fromBuffer(data: ArrayBuffer | Uint8Array, password?: string, options?: PDFDocumentOptions): Promise<PDFDocument>;

	readonly native: any;
	readonly width: number;
	readonly height: number;

	readonly pageCount: number;
	/** 1-based page that drawing ops target. */
	readonly currentPage: number;
	readonly isEncrypted: boolean;
	readonly permissions: PDFPermission[];

	setPage(page: number): this;
	/** In document units, rotation applied. */
	getPageSize(page: number): { width: number; height: number };
	getPageLabel(page: number): string | null;
	insertPage(page: number, size?: PageSize, orientation?: 'portrait' | 'landscape'): this;
	deletePage(page: number): this;
	deletePages(page: number, count: number): this;
	/** Moves the given pages, in order, so the first lands at `to`. */
	movePages(pages: number[], to: number): this;
	getPageRotation(page: number): PDFRotation;
	setPageRotation(page: number, rotation: PDFRotation): this;

	importPages(source: PDFDocument, pages?: number[], insertAt?: number): this;
	append(source: PDFDocument): this;
	extractPages(pages: number[]): PDFDocument;

	link(x: number, y: number, width: number, height: number, target: PDFLinkTarget): this;
	textWithLink(text: string, x: number, y: number, target: PDFLinkTarget & TextOptions): this;
	getLinks(page: number): PDFLink[];
	/** `x` and `y` are PDF points from the page's top-left, the space links and search rects are returned in. */
	linkAt(page: number, x: number, y: number): PDFLink | null;

	getOutline(): PDFOutlineItem[];
	setOutline(items: PDFOutlineItem[]): this;
	getProperties(): PDFProperties;
	setProperties(properties: PDFProperties): this;

	getText(page: number): string;
	search(query: string, options?: PDFSearchOptions): Promise<PDFSearchMatch[]>;

	renderPage(page: number, options?: PDFRenderOptions): Promise<ImageSource>;
	renderPageSync(page: number, options?: PDFRenderOptions): ImageSource;

	output(options?: PDFSaveOptions): Promise<ArrayBuffer>;
	outputSync(options?: PDFSaveOptions): ArrayBuffer;
	saveSync(path: string, options?: PDFSaveOptions): boolean;
	save(path: string, options?: PDFSaveOptions): Promise<void>;
	close(): void;

	willDrawPage?: (data: HookData) => void;
	didDrawPage?: (data: HookData) => void;
	willDrawCell?: (data: CellHookData) => boolean | void;
	didDrawCell?: (data: CellHookData) => void;

	addFileToVFS(filename: string, filecontent: string): this;
	existsFileInVFS(filename: string): boolean;
	getFileFromVFS(filename: string): string;
	addFont(postScriptNameOrFilePath: string | File, id: string, fontStyle: string, fontWeight?: FontWeight, encoding?: FontEncoding): this;
	setFont(fontName: string, fontStyle: string, fontWeight?: string | null): this;
	text(text: string, x: number, y: number, options?: TextOptions): this;
	roundedRect(x: number, y: number, width: number, height: number, rx: number, ry: number, style?: DrawStyle): this;
	circle(x: number, y: number, r: number, style?: DrawStyle): this;
	ellipse(x: number, y: number, rx: number, ry: number, style?: DrawStyle): this;
	rect(x: number, y: number, width: number, height: number, style?: DrawStyle): this;
	addImage(image: Image | ImageSource | PdfImage | NativeImage | Uint8Array, x: number, y: number, width?: number, height?: number): this;
	addImage(data: string, mime: string, x: number, y: number, width?: number, height?: number): this;
	setFontColor(r: number, g: number, b: number, a?: number): this;
	setFillColor(r: number, g: number, b: number, a?: number): this;
	setDrawColor(r: number, g: number, b: number, a?: number): this;
	addPage(size?: PageSize, orientation?: 'portrait' | 'landscape'): this;
	setFontSize(value: number): this;
	getFontSize(): number;
	setLineWidth(value: number): this;
	count(): number;
	getHeight(): number;
	table(options?: TableOptions): { x: number; y: number };
}

export interface PDFViewErrorEventData extends EventData {
	error: any;
}

export interface PDFViewPageChangedEventData extends EventData {
	currentPage: number;
}

export interface PDFViewZoomChangedEventData extends EventData {
	zoom: number;
}

export interface PDFViewLoadProgressEventData extends EventData {
	loaded: number;
	/** -1 when the size is unknown. */
	total: number;
	/** 0..1, or -1 when the size is unknown. */
	progress: number;
}

export interface PDFViewLinkTapEventData extends EventData {
	link: PDFLink;
	/** Set to true to stop the view from navigating or opening the URL. */
	cancel: boolean;
}

export interface PDFViewSearchProgressEventData extends EventData {
	query: string;
	pagesSearched: number;
	pageCount: number;
	matchCount: number;
}

export interface PDFViewSearchFinishedEventData extends EventData {
	query: string;
	matchCount: number;
	cancelled: boolean;
}

export interface PDFViewSearchMatchChangedEventData extends EventData {
	/** 0-based index into all matches, -1 when cleared. */
	index: number;
	match: PDFSearchMatch | null;
}

export interface PDFViewSelectionChangedEventData extends EventData {
	text: string;
	page: number;
	rects: PDFRect[];
}

export declare class PDFView extends PDFViewBase {
	static documentLoadedEvent: string;
	static documentErrorEvent: string;
	static pageChangedEvent: string;
	static zoomChangedEvent: string;
	static loadProgressEvent: string;
	static linkTapEvent: string;
	static searchProgressEvent: string;
	static searchFinishedEvent: string;
	static searchMatchChangedEvent: string;
	static selectionChangedEvent: string;

	/** 1-based. */
	readonly currentPage: number;

	readonly pageCount: number;

	document: PDFDocument;

	zoom: number;
	minZoom: number;
	maxZoom: number;
	fitMode: PDFFitMode;
	scrollDirection: PDFScrollDirection;
	pagingEnabled: boolean;
	/** DIPs. */
	pageSpacing: number;
	pageBackgroundColor: CoreColor;

	/** Options for documents the view opens itself (src, loadFromBuffer). */
	documentOptions: PDFDocumentOptions;

	loadFromBuffer(value: ArrayBuffer | Uint8Array, password?: string): void;

	/** 1-based. */
	goToPage(page: number, animated?: boolean): void;

	zoomTo(scale: number, animated?: boolean): void;

	/** Pinch and ctrl/wheel zoom; zoomTo and `zoom` still work. Default true. */
	zoomEnabled: boolean;
	/** Double-tap zoom. When off, taps are reported without waiting for a second tap. Default true. */
	doubleTapZoomEnabled: boolean;
	/** User scrolling and flinging; goToPage, goTo and match navigation still scroll. Default true. */
	scrollEnabled: boolean;
	/** Default true. */
	linksEnabled: boolean;
	/** Default true. */
	textSelectionEnabled: boolean;
	/** The Copy action and shortcut; selection still works. Default true. */
	copyEnabled: boolean;
	/** Draw search highlights; search still runs and reports. Default true. */
	searchHighlightsEnabled: boolean;
	/** Unset (undefined) until assigned, following the document's `annotations` option, which defaults to true. */
	annotationsEnabled: boolean;
	/** Form field widgets. Unset until assigned, following the document's `forms` option (default true). */
	formsEnabled: boolean;
	/** Empty while the document's permissions deny copying and `enforcePermissions` is set. */
	readonly selectedText: string;
	clearSelection(): void;

	/** CSS `search-highlight-color`. */
	searchHighlightColor: CoreColor;
	/** CSS `search-current-color`. */
	searchCurrentColor: CoreColor;
	readonly searchMatches: PDFSearchMatch[];
	/** 0-based, -1 when none. */
	readonly searchMatchIndex: number;
	/** Starts a search, replacing any running one; matches are highlighted as pages are searched. */
	search(query: string, options?: Omit<PDFSearchOptions, 'signal' | 'onPage'>): void;
	cancelSearch(): void;
	clearSearch(): void;
	nextMatch(animated?: boolean): void;
	previousMatch(animated?: boolean): void;
	/** Scrolls so the destination is visible. */
	goTo(destination: PDFDestination, animated?: boolean): void;

	getOutline(): PDFOutlineItem[];
	renderThumbnail(page: number, maxWidth: number, maxHeight: number): Promise<ImageSource>;

	on(event: 'documentLoaded', callback: (args: EventData) => void, thisArg?: any): void;
	on(event: 'linkTap', callback: (args: PDFViewLinkTapEventData) => void, thisArg?: any): void;
	on(event: 'searchProgress', callback: (args: PDFViewSearchProgressEventData) => void, thisArg?: any): void;
	on(event: 'searchFinished', callback: (args: PDFViewSearchFinishedEventData) => void, thisArg?: any): void;
	on(event: 'searchMatchChanged', callback: (args: PDFViewSearchMatchChangedEventData) => void, thisArg?: any): void;
	on(event: 'selectionChanged', callback: (args: PDFViewSelectionChangedEventData) => void, thisArg?: any): void;
	on(event: 'documentError', callback: (args: PDFViewErrorEventData) => void, thisArg?: any): void;
	on(event: 'pageChanged', callback: (args: PDFViewPageChangedEventData) => void, thisArg?: any): void;
	on(event: 'zoomChanged', callback: (args: PDFViewZoomChangedEventData) => void, thisArg?: any): void;
	on(event: 'loadProgress', callback: (args: PDFViewLoadProgressEventData) => void, thisArg?: any): void;
	on(eventNames: string, callback: (data: EventData) => void, thisArg?: any): void;
}
