import { Color, Image, ImageSource, knownFolders, Utils, View, File } from '@nativescript/core';
import { exactBuffer, fitModeProperty, maxZoomProperty, minZoomProperty, pageBackgroundColorProperty, pageSpacingProperty, pagingEnabledProperty, parseBox, parsePageBreak, parseTablePosition, PDFFitMode, PDFScrollDirection, PDFViewBase, scrollDirectionProperty, srcProperty, TextAlignment, TextBaseline, toNumber } from './common';
import { IPDFDocument, PageSize, StyleDef, TableCell, TableCellOrString, TableOptions, TextOptions } from '.';

export { PageBreak, RotationDirection, TextAlignment, TextBaseline } from './common';

declare const kotlin: any;
const native_ = Symbol('[[native]]');
let emptyArray = null;

export class PDFView extends PDFViewBase {
	static documentLoadedEvent = 'documentLoaded';
	static documentErrorEvent = 'documentError';
	static pageChangedEvent = 'pageChanged';
	static zoomChangedEvent = 'zoomChanged';
	static loadProgressEvent = 'loadProgress';

	_currentPage: number;
	private _document: PDFDocument;
	private _pendingZoom: number;
	private _loadingBuffer: ArrayBuffer;

	createNativeView(): Object {
		return new io.github.triniwiz.plugins.pdf.PdfView(this._context);
	}

	get currentPage(): number {
		return this._currentPage ?? 0;
	}

	get pageCount(): number {
		return (this.nativeViewProtected as io.github.triniwiz.plugins.pdf.PdfView)?.getPageCount() ?? this._document?.count?.() ?? 0;
	}

	get zoom(): number {
		return (this.nativeViewProtected as io.github.triniwiz.plugins.pdf.PdfView)?.getZoom() ?? this._pendingZoom ?? 1;
	}

	set zoom(value: number) {
		this.zoomTo(toNumber(value, 1), false);
	}

	initNativeView(): void {
		super.initNativeView();
		const nativeView = this.nativeViewProtected as io.github.triniwiz.plugins.pdf.PdfView;
		const ref = new WeakRef(this);
		nativeView.setListener(
			new io.github.triniwiz.plugins.pdf.PdfView.Listener({
				onLoad(document) {
					const view = ref.get();
					if (!view) {
						return;
					}
					view._loadingBuffer = null;
					view._document = new PDFDocument(document as never);
					view.applyPendingZoom();
					view.notify({ eventName: PDFView.documentLoadedEvent, object: view });
				},
				onError(error) {
					const view = ref.get();
					if (!view) {
						return;
					}
					view._loadingBuffer = null;
					view.notify({ eventName: PDFView.documentErrorEvent, object: view, error });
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
			}),
		);
		if (this._document) {
			nativeView.setDocument(this._document[native_]);
			this.applyPendingZoom();
		}
	}

	disposeNativeView(): void {
		const nativeView = this.nativeViewProtected as io.github.triniwiz.plugins.pdf.PdfView;
		if (nativeView) {
			nativeView.setListener(null);
			nativeView.release();
		}
		this._loadingBuffer = null;
		super.disposeNativeView();
	}

	private applyPendingZoom() {
		if (this._pendingZoom !== undefined) {
			const scale = this._pendingZoom;
			this._pendingZoom = undefined;
			(this.nativeViewProtected as io.github.triniwiz.plugins.pdf.PdfView)?.zoomTo(scale, false);
		}
	}

	get document(): PDFDocument {
		return this._document;
	}

	set document(value: PDFDocument) {
		if (value && value instanceof PDFDocument) {
			this._document = value;
			const nativeView = this.nativeViewProtected as io.github.triniwiz.plugins.pdf.PdfView;
			if (nativeView) {
				nativeView.setDocument(value[native_]);
				this.applyPendingZoom();
			}
		}
	}

	goToPage(page: number, animated = true) {
		(this.nativeViewProtected as io.github.triniwiz.plugins.pdf.PdfView)?.goToPage(page, animated);
	}

	zoomTo(scale: number, animated = true) {
		const nativeView = this.nativeViewProtected as io.github.triniwiz.plugins.pdf.PdfView;
		if (nativeView && nativeView.getPageCount() > 0) {
			nativeView.zoomTo(scale, animated);
		} else {
			this._pendingZoom = scale;
		}
	}

	[srcProperty.setNative](value: string) {
		const nativeView = this.nativeViewProtected as io.github.triniwiz.plugins.pdf.PdfView;
		if (nativeView) {
			this._loadingBuffer = null;
			if (value && value.length > 0) {
				if (value.startsWith('https://') || value.startsWith('http://')) {
					nativeView.loadFromUrl(value);
				} else if (value.startsWith('~/')) {
					nativeView.loadFromPath(value.replace('~', knownFolders.currentApp().path));
				} else {
					nativeView.loadFromPath(value);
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

	/** The bytes are written to a temporary file and opened from disk. */
	loadFromBuffer(value: ArrayBuffer | Uint8Array, password?: string) {
		const nativeView = this.nativeViewProtected as io.github.triniwiz.plugins.pdf.PdfView;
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
	constructor(document?: { units: 'mm' | 'cm' | 'inches' | 'points' }) {
		if (document && document instanceof io.github.triniwiz.plugins.pdf.PdfDocument) {
			this[native_] = document;
		} else {
			const config = new io.github.triniwiz.plugins.pdf.PdfDocumentConfig();
			switch (document?.units) {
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
			this[native_] = new io.github.triniwiz.plugins.pdf.PdfDocument(config);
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
			opts.setLineHeightFactor(options.lineHeightFactor ?? 1);
			opts.setMaxWidth(options.maxWidth ?? 0);
		}
		this[native_].addText(text, x, y, opts);
		return this;
	}

	roundedRect(x: number, y: number, width: number, height: number, rx: number, ry: number, style: 'S' | 'F' | 'DF' | 'FD' = 'S') {
		this[native_].roundedRect(x, y, width, height, rx, ry, parseStyle(style));
		return this;
	}

	circle(x: number, y: number, r: number, style: 'S' | 'F' | 'DF' | 'FD' = 'S') {
		this[native_].circle(x, y, r, parseStyle(style));
		return this;
	}

	addImage(bitmap: Image | ImageSource | PdfImage, x: number, y: number, width?: number, height?: number);
	addImage(bitmap: string, mime: string, x: number, y: number, width?: number, height?: number);
	addImage(bitmap: any, xorMime: any, xOrY: number, widthOrY?: number, heightOrWidth?: number, height?: number) {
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
		this[native_].ellipse(x, y, rx, ry, parseStyle(style));
		return this;
	}
	rect(x: number, y: number, width: number, height: number, style: 'S' | 'F' | 'DF' | 'FD' = 'S') {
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

	saveSync(path: string): boolean {
		try {
			this.native.saveSync(path);
			return true;
		} catch (error) {
			console.error('Error saving PDF document', error);
			return false;
		}
	}

	save(path: string): Promise<void> {
		return new Promise((resolve, reject) => {
			this.native.save(
				path,
				new kotlin.jvm.functions.Function1({
					invoke(result) {
						if (result == null) {
							resolve();
						} else {
							reject(new Error(result.toString()));
						}
					},
				}),
			);
		});
	}
}
