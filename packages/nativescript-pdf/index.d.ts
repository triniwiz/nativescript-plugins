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
}

export declare class PDFDocument implements IPDFDocument {
	constructor(options?: PDFDocumentOptions);

	readonly native: any;
	readonly width: number;
	readonly height: number;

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
	saveSync(path: string): boolean;
	save(path: string): Promise<void>;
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

export declare class PDFView extends PDFViewBase {
	static documentLoadedEvent: string;
	static documentErrorEvent: string;
	static pageChangedEvent: string;
	static zoomChangedEvent: string;
	static loadProgressEvent: string;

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

	loadFromBuffer(value: ArrayBuffer | Uint8Array, password?: string): void;

	/** 1-based. */
	goToPage(page: number, animated?: boolean): void;

	zoomTo(scale: number, animated?: boolean): void;

	on(event: 'documentLoaded', callback: (args: EventData) => void, thisArg?: any): void;
	on(event: 'documentError', callback: (args: PDFViewErrorEventData) => void, thisArg?: any): void;
	on(event: 'pageChanged', callback: (args: PDFViewPageChangedEventData) => void, thisArg?: any): void;
	on(event: 'zoomChanged', callback: (args: PDFViewZoomChangedEventData) => void, thisArg?: any): void;
	on(event: 'loadProgress', callback: (args: PDFViewLoadProgressEventData) => void, thisArg?: any): void;
	on(eventNames: string, callback: (data: EventData) => void, thisArg?: any): void;
}
