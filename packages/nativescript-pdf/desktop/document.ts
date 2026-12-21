import { Color, File, Image, ImageSource, knownFolders } from '@nativescript/core';
import { assertWritable, DEFAULT_POLICY, documentPolicy, exactBuffer, parseBox, WRITE_ANNOTATE, WRITE_ASSEMBLE, WRITE_CONTENT } from '../../common';
import type { DocumentPolicy } from '../../common';
import type {
	CellWidth,
	DrawStyle,
	FontEncoding,
	FontWeight,
	IPDFDocument,
	PageSize,
	PDFDestination,
	PDFDocumentOptions,
	PDFLink,
	PDFLinkTarget,
	PDFOutlineItem,
	PDFPermission,
	PDFProperties,
	PDFRect,
	PDFRenderOptions,
	PDFRotation,
	PDFSaveOptions,
	PDFSearchMatch,
	PDFSearchOptions,
	StyleDef,
	TableCellOrString,
	TableOptions,
	TextOptions,
	Units,
} from '../..';
import { Native } from '../../native-module';
import type { NSCPdfDocument, NSCPdfImage, NSCPdfSaveOptions, NSCPdfSearch } from '../../native-module';

export const native_ = Symbol('[[native]]');

const TEXT_OPTION_COUNT = 15;

const BASE64 = new Uint8Array(128).fill(255);
'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/'.split('').forEach((c, i) => (BASE64[c.charCodeAt(0)] = i));
BASE64['-'.charCodeAt(0)] = 62;
BASE64['_'.charCodeAt(0)] = 63;

export function decodeBase64(value: string): Uint8Array {
	const comma = value.startsWith('data:') ? value.indexOf(',') : -1;
	const start = comma + 1;
	const out = new Uint8Array(Math.floor(((value.length - start) * 3) / 4));
	let bits = 0;
	let acc = 0;
	let n = 0;
	for (let i = start; i < value.length; i++) {
		const code = value.charCodeAt(i);
		const v = code < 128 ? BASE64[code] : 255;
		if (v === 255) {
			continue;
		}
		acc = (acc << 6) | v;
		bits += 6;
		if (bits >= 8) {
			bits -= 8;
			out[n++] = (acc >> bits) & 0xff;
		}
	}
	return n === out.length ? out : out.subarray(0, n);
}

export function toBytes(value: ArrayBuffer | ArrayBufferView): Uint8Array {
	if (value instanceof Uint8Array) {
		return value;
	}
	if (value instanceof ArrayBuffer) {
		return new Uint8Array(value);
	}
	return new Uint8Array(value.buffer, value.byteOffset, value.byteLength);
}

export function resolvePath(path: string): string {
	return path.startsWith('~/') ? path.replace('~', knownFolders.currentApp().path) : path;
}

function imageSourceBytes(source: ImageSource): Uint8Array | null {
	const encoded = source?.toBase64String('png');
	return encoded ? decodeBase64(encoded) : null;
}

function unitCode(units?: Units): number {
	switch (units) {
		case 'points':
			return 1;
		case 'cm':
			return 2;
		case 'inches':
			return 3;
		default:
			return 0;
	}
}

function styleCode(style?: DrawStyle): number {
	switch (style) {
		case 'F':
			return 1;
		case 'DF':
			return 2;
		case 'FD':
			return 3;
		default:
			return 0;
	}
}

const ALIGN = { left: 0, center: 1, right: 2, justify: 3 };
const BASELINE = { alphabetic: 0, ideographic: 1, bottom: 2, top: 3, middle: 4, hanging: 5 };

function textOptions(options: TextOptions | undefined, out: Float64Array): Float64Array | null {
	if (!options) {
		return null;
	}
	out.fill(0);
	out[0] = ALIGN[options.align as string] ?? 0;
	out[1] = BASELINE[options.baseline as string] ?? 0;
	if (Array.isArray(options.angle) && options.angle.length === 6) {
		out[2] = 2;
		out.set(options.angle, 4);
	} else if (typeof options.angle === 'number') {
		out[2] = 1;
		out[3] = options.angle;
	}
	out[10] = options.rotationDirection === 'ccw' ? 1 : 0;
	out[11] = options.charSpace ?? 0;
	out[12] = options.horizontalScale ?? 1;
	out[13] = options.lineHeightFactor ?? 1.15;
	out[14] = options.maxWidth ?? 0;
	return out;
}

function pageSize(size: PageSize | undefined): { name: string | null; width: number | null; height: number | null } {
	if (Array.isArray(size) && size.length === 2) {
		return { name: null, width: size[0], height: size[1] };
	}
	return { name: typeof size === 'string' ? size : null, width: null, height: null };
}

function color(value: StyleDef['fillColor']): number[] | null | undefined {
	if (value === null) {
		return null;
	}
	if (typeof value === 'number') {
		return [value, value, value, 255];
	}
	if (Array.isArray(value) && (value.length === 3 || value.length === 4)) {
		return [value[0], value[1], value[2], value[3] ?? 255];
	}
	return undefined;
}

function cellWidth(value: CellWidth | undefined): CellWidth | undefined {
	return value === 'auto' || value === 'wrap' || typeof value === 'number' ? value : undefined;
}

function styleJson(style: StyleDef | undefined): Record<string, unknown> | undefined {
	if (!style) {
		return undefined;
	}
	const padding = style.cellPadding === undefined ? undefined : parseBox(style.cellPadding);
	return {
		font: style.font,
		fontStyle: style.fontStyle,
		overflow: style.overflow,
		fillColor: color(style.fillColor),
		textColor: color(style.textColor),
		lineColor: color(style.lineColor),
		cellWidth: cellWidth(style.cellWidth),
		minCellWidth: Object.hasOwn(style, 'minCellWidth') ? (typeof style.minCellWidth === 'number' ? style.minCellWidth : -1) : undefined,
		minCellHeight: style.minCellHeight,
		horizontalAlign: style.horizontalAlign,
		verticalAlign: style.verticalAlign,
		fontSize: style.fontSize,
		cellPadding: padding ?? undefined,
		lineWidth: style.lineWidth,
	};
}

function rowsJson(rows: TableCellOrString[][] | undefined) {
	if (!Array.isArray(rows)) {
		return undefined;
	}
	return rows.map((row) =>
		(row ?? []).map((cell) => {
			if (cell === null || cell === undefined) {
				return '';
			}
			if (typeof cell === 'object') {
				return { content: cell.content ?? '', rowSpan: cell.rowSpan ?? 1, colSpan: cell.colSpan ?? 1, style: styleJson(cell.style) };
			}
			return String(cell);
		}),
	);
}

function tableJson(options: TableOptions = {}): string {
	let position: [number, number] | undefined;
	if (typeof options.startX === 'number' || typeof options.startY === 'number' || Array.isArray(options.position)) {
		position = [options.position?.[0] ?? options.startX ?? 0, options.position?.[1] ?? options.startY ?? 0];
	}
	let columnStyles: Record<string, unknown> | undefined;
	if (options.columnStyles) {
		columnStyles = {};
		for (const key of Object.keys(options.columnStyles)) {
			columnStyles[key] = styleJson(options.columnStyles[key]);
		}
	}
	return JSON.stringify({
		columns: options.columns?.map((c) => ({ header: c.header, dataKey: c.dataKey })),
		columnStyles,
		styles: styleJson(options.styles),
		alternateRowsStyles: styleJson(options.alternateRowsStyles),
		headStyles: styleJson(options.headStyles),
		bodyStyles: styleJson(options.bodyStyles),
		footStyles: styleJson(options.footStyles),
		head: rowsJson(options.head),
		body: rowsJson(options.body),
		foot: rowsJson(options.foot),
		position,
		theme: options.theme === 'Plain' ? 'plain' : options.theme,
		pageBreak: options.pageBreak,
		showHead: options.showHead,
		showFoot: options.showFoot,
		margin: options.margin === undefined ? undefined : parseBox(options.margin) ?? undefined,
	});
}

interface NativeHookData {
	index: number;
	x: number;
	y: number;
}

interface NativeCellHookData extends NativeHookData {
	section: 'head' | 'body' | 'foot';
	rowIndex: number;
	columnIndex: number;
	width: number;
	height: number;
	colSpan: number;
	rowSpan: number;
	lineCount: number;
	content: string;
}

export class HookData {
	[native_]: NativeHookData;

	constructor(data: NativeHookData) {
		this[native_] = data;
	}

	get index(): number {
		return this[native_].index;
	}

	get x(): number {
		return this[native_].x;
	}

	get y(): number {
		return this[native_].y;
	}
}

export class CellHookData extends HookData {
	declare [native_]: NativeCellHookData;

	get colSpan(): number {
		return this[native_].colSpan;
	}

	get columnIndex(): number {
		return this[native_].columnIndex;
	}

	get content(): string {
		return this[native_].content;
	}

	set content(value: string) {
		this[native_].content = value ?? '';
	}

	get height(): number {
		return this[native_].height;
	}

	get lineCount(): number {
		return this[native_].lineCount;
	}

	get rowIndex(): number {
		return this[native_].rowIndex;
	}

	get rowSpan(): number {
		return this[native_].rowSpan;
	}

	get section(): 'head' | 'body' | 'foot' {
		return this[native_].section;
	}

	get width(): number {
		return this[native_].width;
	}
}

export class PdfImage {
	[native_]: NSCPdfImage;

	constructor(image: NSCPdfImage) {
		this[native_] = image;
	}

	get width(): number {
		return this[native_]?.width ?? 0;
	}

	get height(): number {
		return this[native_]?.height ?? 0;
	}

	static from(source: ImageSource | ArrayBuffer | ArrayBufferView, width?: number, height?: number): PdfImage | null {
		try {
			if (source instanceof ImageSource) {
				const bytes = imageSourceBytes(source);
				return bytes ? new PdfImage(Native.NSCPdfImage.fromEncoded(bytes)) : null;
			}
			const bytes = toBytes(source);
			if (typeof width === 'number' && typeof height === 'number') {
				return new PdfImage(Native.NSCPdfImage.fromRgba(bytes, width, height));
			}
			return new PdfImage(Native.NSCPdfImage.fromEncoded(bytes));
		} catch (e) {
			console.info(e);
			return null;
		}
	}

	static async fromAsync(source: ImageSource | ArrayBuffer | ArrayBufferView, width?: number, height?: number): Promise<PdfImage> {
		let image: NSCPdfImage;
		if (source instanceof ImageSource) {
			const encoded = await source.toBase64StringAsync('png');
			if (!encoded) {
				throw new Error('Could not create image');
			}
			image = await Native.NSCPdfImage.fromEncodedAsync(decodeBase64(encoded));
		} else if (typeof width === 'number' && typeof height === 'number') {
			image = await Native.NSCPdfImage.fromRgbaAsync(toBytes(source), width, height);
		} else {
			image = await Native.NSCPdfImage.fromEncodedAsync(toBytes(source));
		}
		return new PdfImage(image);
	}
}

const POINTS_PER_UNIT = [72 / 25.4, 1, 72 / 2.54, 72];

const PERMISSIONS: [PDFPermission, number][] = [
	['print', 4],
	['modify', 8],
	['copy', 16],
	['annotate', 32],
	['fillForms', 256],
	['accessibility', 512],
	['assemble', 1024],
	['printHighQuality', 2048],
];

const PROPERTY_KEYS = ['title', 'subject', 'author', 'keywords', 'creator', 'producer'] as const;

export function argb(value: Color): number {
	return ((value.a << 24) | (value.r << 16) | (value.g << 8) | value.b) >>> 0;
}

function pageIndices(pages: number[]): Uint32Array {
	const out = new Uint32Array(pages.length);
	for (let i = 0; i < pages.length; i++) {
		out[i] = pages[i] - 1;
	}
	return out;
}

export function rectAt(flat: ArrayLike<number>, offset: number): PDFRect {
	const left = flat[offset];
	const top = flat[offset + 1];
	return { x: left, y: top, width: flat[offset + 2] - left, height: flat[offset + 3] - top };
}

export function rectsOf(flat: ArrayLike<number> | undefined, start = 0, count = flat ? flat.length / 4 : 0): PDFRect[] {
	const out: PDFRect[] = new Array(count);
	for (let i = 0; i < count; i++) {
		out[i] = rectAt(flat, (start + i) * 4);
	}
	return out;
}

function finite(value: number | null | undefined): value is number {
	return typeof value === 'number' && isFinite(value);
}

/** A destination from PDF user space of the target page. */
export function destinationFrom(doc: NSCPdfDocument, pageIndex: number, x?: number | null, y?: number | null, zoom?: number | null): PDFDestination {
	const destination: PDFDestination = { page: pageIndex + 1 };
	if (finite(x) || finite(y)) {
		try {
			const [vx, vy] = doc.pageToView(pageIndex, finite(x) ? x : 0, finite(y) ? y : 0);
			if (finite(x)) {
				destination.x = vx;
			}
			if (finite(y)) {
				destination.y = vy;
			}
		} catch (e) {
			// target page outside the document
		}
	}
	if (finite(zoom) && zoom > 0) {
		destination.zoom = zoom;
	}
	return destination;
}

function destinationTo(doc: NSCPdfDocument, destination: PDFDestination): { pageIndex: number; x?: number; y?: number; zoom?: number } {
	const pageIndex = Math.max(0, (destination.page ?? 1) - 1);
	const out: { pageIndex: number; x?: number; y?: number; zoom?: number } = { pageIndex };
	if (finite(destination.x) || finite(destination.y)) {
		let point = [destination.x ?? 0, destination.y ?? 0];
		try {
			point = doc.viewToPage(pageIndex, point[0], point[1]);
		} catch (e) {
			// target page added later
		}
		if (finite(destination.x)) {
			out.x = point[0];
		}
		if (finite(destination.y)) {
			out.y = point[1];
		}
	}
	if (finite(destination.zoom) && destination.zoom > 0) {
		out.zoom = destination.zoom;
	}
	return out;
}

function parsePdfDate(value: string | null | undefined): Date | undefined {
	if (!value) {
		return undefined;
	}
	const s = value.startsWith('D:') ? value.slice(2) : value;
	const num = (start: number, length: number, fallback: number) => {
		const n = parseInt(s.substr(start, length), 10);
		return isNaN(n) ? fallback : n;
	};
	const year = num(0, 4, NaN);
	if (isNaN(year)) {
		return undefined;
	}
	let time = Date.UTC(year, num(4, 2, 1) - 1, num(6, 2, 1), num(8, 2, 0), num(10, 2, 0), num(12, 2, 0));
	const tz = s.charAt(14);
	if (tz === '+' || tz === '-') {
		const offset = (num(15, 2, 0) * 60 + num(18, 2, 0)) * 60000;
		time += tz === '+' ? -offset : offset;
	}
	return new Date(time);
}

function formatPdfDate(date: Date): string {
	const pad = (n: number, width = 2) => String(n).padStart(width, '0');
	return `D:${pad(date.getUTCFullYear(), 4)}${pad(date.getUTCMonth() + 1)}${pad(date.getUTCDate())}${pad(date.getUTCHours())}${pad(date.getUTCMinutes())}${pad(date.getUTCSeconds())}Z`;
}

interface OutlineJson {
	title: string;
	kind?: string;
	pageIndex?: number;
	x?: number;
	y?: number;
	zoom?: number;
	uri?: string;
	open?: boolean;
	children?: OutlineJson[];
}

function outlineTo(doc: NSCPdfDocument, item: PDFOutlineItem): OutlineJson {
	const out: OutlineJson = { title: item.title ?? '', open: !!item.open };
	if (item.url) {
		out.kind = 'uri';
		out.uri = item.url;
	} else {
		Object.assign(out, destinationTo(doc, item.destination ?? { page: 1 }));
	}
	if (item.children?.length) {
		out.children = item.children.map((child) => outlineTo(doc, child));
	}
	return out;
}

function saveOptions(options: PDFSaveOptions | undefined): NSCPdfSaveOptions | null {
	if (!options) {
		return null;
	}
	const out: NSCPdfSaveOptions = {};
	if (options.incremental) {
		out.incremental = true;
	}
	if (options.removeSecurity) {
		out.removeSecurity = true;
	}
	const encryption = options.encryption;
	if (encryption) {
		out.userPassword = encryption.userPassword ?? '';
		out.ownerPassword = encryption.ownerPassword ?? '';
		out.algorithm = encryption.algorithm ?? 'aes256';
		if (Array.isArray(encryption.permissions)) {
			let bits = 0;
			for (const [name, bit] of PERMISSIONS) {
				if (encryption.permissions.includes(name)) {
					bits |= bit;
				}
			}
			out.permissions = bits;
		}
	}
	return out;
}

function renderArgs(page: number, options: PDFRenderOptions = {}, policy: DocumentPolicy): [number, number | null, number | null, number | null, boolean, number | null, boolean] {
	const background = options.background;
	let color: number | null = null;
	if (background === null) {
		color = 0;
	} else if (background !== undefined) {
		color = argb(background instanceof Color ? background : new Color(background));
	}
	const size = (v?: number) => (finite(v) && v > 0 ? Math.round(v) : null);
	return [page - 1, finite(options.scale) && options.scale > 0 ? options.scale : null, size(options.width), size(options.height), options.annotations ?? policy.annotations, color, options.forms ?? policy.forms];
}

function abortError(signal: AbortSignal): any {
	if (signal.reason !== undefined) {
		return signal.reason;
	}
	const error = new Error('The search was aborted');
	error.name = 'AbortError';
	return error;
}

export class PDFDocument implements IPDFDocument {
	[native_]: NSCPdfDocument;
	private _vfs = new Map<string, string>();
	private _textOptions = new Float64Array(TEXT_OPTION_COUNT);
	_policy: DocumentPolicy = DEFAULT_POLICY;

	willDrawPage?: (data: HookData) => void;
	didDrawPage?: (data: HookData) => void;
	willDrawCell?: (data: CellHookData) => boolean | void;
	didDrawCell?: (data: CellHookData) => void;

	constructor(options?: PDFDocumentOptions | NSCPdfDocument) {
		if (options instanceof Native.NSCPdfDocument) {
			this[native_] = options as NSCPdfDocument;
		} else {
			this[native_] = new Native.NSCPdfDocument(unitCode((options as PDFDocumentOptions)?.units));
			this._policy = documentPolicy(options as PDFDocumentOptions, false, 0);
		}
	}

	static _wrap(doc: NSCPdfDocument, options?: PDFDocumentOptions): PDFDocument {
		if (options?.units) {
			doc.units = unitCode(options.units);
		}
		const document = new PDFDocument(doc);
		if (options) {
			document._policy = documentPolicy(options, doc.isEncrypted, doc.permissions);
		}
		return document;
	}

	static async open(path: string, password?: string, options?: PDFDocumentOptions): Promise<PDFDocument> {
		return PDFDocument._wrap(await Native.NSCPdfDocument.openAsync(resolvePath(path), password ?? null), options);
	}

	static openSync(path: string, password?: string, options?: PDFDocumentOptions): PDFDocument {
		return PDFDocument._wrap(Native.NSCPdfDocument.open(resolvePath(path), password ?? null), options);
	}

	static async fromBuffer(data: ArrayBuffer | Uint8Array, password?: string, options?: PDFDocumentOptions): Promise<PDFDocument> {
		return PDFDocument._wrap(await Native.NSCPdfDocument.fromBytesAsync(toBytes(data), password ?? null), options);
	}

	get native(): NSCPdfDocument {
		return this[native_];
	}

	get width(): number {
		return this[native_].width;
	}

	get height(): number {
		return this[native_].height;
	}

	get pageCount(): number {
		return this[native_].pageCount;
	}

	get currentPage(): number {
		return this[native_].pageCount > 0 ? this[native_].currentPage + 1 : 0;
	}

	get isEncrypted(): boolean {
		return this[native_].isEncrypted;
	}

	get permissions(): PDFPermission[] {
		const bits = this[native_].permissions;
		const out: PDFPermission[] = [];
		for (const [name, bit] of PERMISSIONS) {
			if (bits & bit) {
				out.push(name);
			}
		}
		return out;
	}

	setPage(page: number) {
		this[native_].setPage(page - 1);
		return this;
	}

	getPageSize(page: number): { width: number; height: number } {
		const size = this[native_].pageSize(page - 1);
		if (!size) {
			return { width: 0, height: 0 };
		}
		const k = POINTS_PER_UNIT[this[native_].units] ?? 1;
		return { width: size[0] / k, height: size[1] / k };
	}

	getPageLabel(page: number): string | null {
		return this[native_].pageLabel(page - 1) ?? null;
	}

	insertPage(page: number, size?: PageSize, orientation?: 'portrait' | 'landscape') {
		assertWritable(this._policy, WRITE_ASSEMBLE, 'insertPage');
		const { name, width, height } = pageSize(size);
		this[native_].insertPage(page - 1, name, width, height, orientation === 'landscape');
		return this;
	}

	deletePage(page: number) {
		assertWritable(this._policy, WRITE_ASSEMBLE, 'deletePage');
		this[native_].removePage(page - 1);
		return this;
	}

	deletePages(page: number, count: number) {
		assertWritable(this._policy, WRITE_ASSEMBLE, 'deletePages');
		this[native_].removePages(page - 1, count);
		return this;
	}

	movePages(pages: number[], to: number) {
		assertWritable(this._policy, WRITE_ASSEMBLE, 'movePages');
		this[native_].movePages(pageIndices(pages), to - 1);
		return this;
	}

	getPageRotation(page: number): PDFRotation {
		return ((((this[native_].pageRotation(page - 1) % 360) + 360) % 360) as PDFRotation);
	}

	setPageRotation(page: number, rotation: PDFRotation) {
		assertWritable(this._policy, WRITE_ASSEMBLE, 'setPageRotation');
		this[native_].setPageRotation(page - 1, rotation);
		return this;
	}

	importPages(source: PDFDocument, pages?: number[], insertAt?: number) {
		assertWritable(this._policy, WRITE_ASSEMBLE, 'importPages');
		this[native_].importPages(source[native_], pages ? pageIndices(pages) : null, typeof insertAt === 'number' ? insertAt - 1 : null);
		return this;
	}

	append(source: PDFDocument) {
		assertWritable(this._policy, WRITE_ASSEMBLE, 'append');
		this[native_].appendDocument(source[native_]);
		return this;
	}

	extractPages(pages: number[]): PDFDocument {
		return new PDFDocument(this[native_].extractPages(pageIndices(pages)));
	}

	private _addLink(left: number, top: number, right: number, bottom: number, target: PDFLinkTarget) {
		const doc = this[native_];
		const page = doc.currentPage;
		if ('url' in target && typeof target.url === 'string') {
			doc.addUriLink(page, left, top, right, bottom, target.url);
		} else {
			const { pageIndex, x, y, zoom } = destinationTo(doc, target as PDFDestination);
			doc.addPageLink(page, left, top, right, bottom, pageIndex, x ?? null, y ?? null, zoom ?? null);
		}
	}

	/** x, y, width and height are in document units. */
	link(x: number, y: number, width: number, height: number, target: PDFLinkTarget) {
		assertWritable(this._policy, WRITE_ANNOTATE, 'link');
		const k = POINTS_PER_UNIT[this[native_].units] ?? 1;
		this._addLink(x * k, y * k, (x + width) * k, (y + height) * k, target);
		return this;
	}

	textWithLink(text: string, x: number, y: number, target: PDFLinkTarget & TextOptions) {
		assertWritable(this._policy, WRITE_CONTENT | WRITE_ANNOTATE, 'textWithLink');
		this.text(text, x, y, target);
		const bounds = this[native_].lastTextBounds();
		for (let i = 0; i + 3 < bounds.length; i += 4) {
			const left = bounds[i];
			const top = bounds[i + 1];
			if (bounds[i + 2] > 0) {
				this._addLink(left, top, left + bounds[i + 2], top + bounds[i + 3], target);
			}
		}
		return this;
	}

	getLinks(page: number): PDFLink[] {
		return JSON.parse(this[native_].linksJson(page - 1) || '[]');
	}

	linkAt(page: number, x: number, y: number): PDFLink | null {
		const json = this[native_].linkAtJson(page - 1, x, y);
		return json ? JSON.parse(json) : null;
	}

	getOutline(): PDFOutlineItem[] {
		return JSON.parse(this[native_].outlineJson() || '[]');
	}

	setOutline(items: PDFOutlineItem[]) {
		assertWritable(this._policy, WRITE_ASSEMBLE, 'setOutline');
		const doc = this[native_];
		doc.setOutline(JSON.stringify((items ?? []).map((item) => outlineTo(doc, item))));
		return this;
	}

	getProperties(): PDFProperties {
		const raw = JSON.parse(this[native_].metadata() || '{}');
		const out: PDFProperties = {};
		for (const key of PROPERTY_KEYS) {
			if (typeof raw[key] === 'string' && raw[key]) {
				out[key] = raw[key];
			}
		}
		const creationDate = parsePdfDate(raw.creationDate);
		if (creationDate) {
			out.creationDate = creationDate;
		}
		const modificationDate = parsePdfDate(raw.modificationDate);
		if (modificationDate) {
			out.modificationDate = modificationDate;
		}
		return out;
	}

	setProperties(properties: PDFProperties) {
		assertWritable(this._policy, WRITE_CONTENT, 'setProperties');
		const out: Record<string, string | null> = {};
		for (const key of PROPERTY_KEYS) {
			if (key in properties && properties[key] !== undefined) {
				out[key] = properties[key] === null ? null : String(properties[key]);
			}
		}
		for (const key of ['creationDate', 'modificationDate'] as const) {
			const value = properties[key];
			if (value instanceof Date && !isNaN(value.getTime())) {
				out[key] = formatPdfDate(value);
			} else if (value === null) {
				out[key] = null;
			}
		}
		this[native_].setMetadata(JSON.stringify(out));
		return this;
	}

	getText(page: number): string {
		return this[native_].pageText(page - 1);
	}

	/** Runs off the UI thread on a second instance of the document, or a snapshot of it once edited. */
	search(query: string, options: PDFSearchOptions = {}): Promise<PDFSearchMatch[]> {
		const signal = options.signal;
		if (signal?.aborted) {
			return Promise.reject(abortError(signal));
		}
		const flags = (options.matchCase ? 1 : 0) | (options.wholeWord ? 2 : 0);
		const startPage = typeof options.startPage === 'number' ? Math.max(0, options.startPage - 1) : null;
		const onPage = options.onPage;
		return new Promise((resolve, reject) => {
			const all: PDFSearchMatch[] = [];
			let handle: NSCPdfSearch;
			const onAbort = () => handle?.cancel();
			handle = this[native_].search(query, flags, startPage, (batch) => {
				const results = batch.results;
				const firstSearched = batch.pagesSearched - results.length;
				for (let r = 0; r < results.length; r++) {
					const result = results[r];
					const page = result.pageIndex + 1;
					const { matches, rects } = result;
					const found: PDFSearchMatch[] = [];
					for (let i = 0, count = matches ? matches.length : 0; i + 3 < count; i += 4) {
						found.push({ page, index: matches[i], length: matches[i + 1], rects: rectsOf(rects, matches[i + 2], matches[i + 3]) });
					}
					for (const match of found) {
						all.push(match);
					}
					if (onPage && !signal?.aborted) {
						try {
							onPage(page, found, firstSearched + r + 1, batch.pageCount);
						} catch (e) {
							console.error(e);
						}
					}
				}
				if (batch.done) {
					signal?.removeEventListener('abort', onAbort);
					if (batch.cancelled || signal?.aborted) {
						reject(signal ? abortError(signal) : new Error('The search was cancelled'));
					} else {
						resolve(all);
					}
				}
			});
			signal?.addEventListener('abort', onAbort);
		});
	}

	async renderPage(page: number, options?: PDFRenderOptions): Promise<ImageSource> {
		const args = renderArgs(page, options, this._policy);
		return ImageSource.fromData(await this[native_].renderPageAsync(...args));
	}

	renderPageSync(page: number, options?: PDFRenderOptions): ImageSource {
		return ImageSource.fromDataSync(this[native_].renderPage(...renderArgs(page, options, this._policy)));
	}

	async output(options?: PDFSaveOptions): Promise<ArrayBuffer> {
		return exactBuffer(await this[native_].saveAsync(saveOptions(options)));
	}

	outputSync(options?: PDFSaveOptions): ArrayBuffer {
		return exactBuffer(this[native_].save(saveOptions(options)));
	}

	saveSync(path: string, options?: PDFSaveOptions): boolean {
		try {
			this[native_].saveToPath(resolvePath(path), saveOptions(options));
			return true;
		} catch (e) {
			console.error('Error saving PDF document', e);
			return false;
		}
	}

	save(path: string, options?: PDFSaveOptions): Promise<void> {
		return this[native_].saveToPathAsync(resolvePath(path), saveOptions(options));
	}

	close() {
		this[native_].close();
	}

	addFileToVFS(filename: string, filecontent: string) {
		this._vfs.set(filename, filecontent);
		return this;
	}

	existsFileInVFS(filename: string): boolean {
		return this._vfs.has(filename);
	}

	getFileFromVFS(filename: string): string {
		return this._vfs.get(filename);
	}

	addFont(postScriptNameOrFilePath: string | File, id: string, fontStyle: string, fontWeight: FontWeight = 'normal', encoding: FontEncoding = 'Identity-H') {
		const weight = fontWeight ?? 'normal';
		const enc = encoding ?? 'Identity-H';
		if (postScriptNameOrFilePath instanceof File) {
			this[native_].addFont(postScriptNameOrFilePath.path, id, fontStyle, weight, enc);
		} else if (typeof postScriptNameOrFilePath === 'string') {
			const vfs = this._vfs.get(postScriptNameOrFilePath);
			if (vfs !== undefined) {
				this[native_].addFontBytes(decodeBase64(vfs), id, fontStyle, weight, enc);
			} else {
				this[native_].addFont(resolvePath(postScriptNameOrFilePath), id, fontStyle, weight, enc);
			}
		}
		return this;
	}

	setFont(fontName: string, fontStyle: string, fontWeight: string | null = null) {
		this[native_].setFont(fontName, fontStyle, fontWeight ?? null);
		return this;
	}

	text(text: string, x: number, y: number, options?: TextOptions) {
		assertWritable(this._policy, WRITE_CONTENT, 'text');
		this[native_].text(text, x, y, textOptions(options, this._textOptions));
		return this;
	}

	roundedRect(x: number, y: number, width: number, height: number, rx: number, ry: number, style: DrawStyle = 'S') {
		assertWritable(this._policy, WRITE_CONTENT, 'roundedRect');
		this[native_].roundedRect(x, y, width, height, rx, ry, styleCode(style));
		return this;
	}

	circle(x: number, y: number, r: number, style: DrawStyle = 'S') {
		assertWritable(this._policy, WRITE_CONTENT, 'circle');
		this[native_].circle(x, y, r, styleCode(style));
		return this;
	}

	ellipse(x: number, y: number, rx: number, ry: number, style: DrawStyle = 'S') {
		assertWritable(this._policy, WRITE_CONTENT, 'ellipse');
		this[native_].ellipse(x, y, rx, ry, styleCode(style));
		return this;
	}

	rect(x: number, y: number, width: number, height: number, style: DrawStyle = 'S') {
		assertWritable(this._policy, WRITE_CONTENT, 'rect');
		this[native_].rect(x, y, width, height, styleCode(style));
		return this;
	}

	addImage(image: Image | ImageSource | PdfImage | Uint8Array | ArrayBuffer, x: number, y: number, width?: number, height?: number): this;
	addImage(data: string, mime: string, x: number, y: number, width?: number, height?: number): this;
	addImage(source: any, a: any, b: number, c?: number, d?: number, e?: number) {
		assertWritable(this._policy, WRITE_CONTENT, 'addImage');
		const doc = this[native_];
		if (typeof source === 'string' && typeof a === 'string') {
			doc.addImage(decodeBase64(source), b, c, d ?? null, e ?? null);
		} else if (source instanceof PdfImage) {
			doc.addPdfImage(source[native_], a, b, c ?? null, d ?? null);
		} else if (source instanceof Image || source instanceof ImageSource) {
			const imageSource = source instanceof Image ? source.imageSource : source;
			const bytes = imageSource ? imageSourceBytes(imageSource) : null;
			if (bytes) {
				doc.addImage(bytes, a, b, c ?? null, d ?? null);
			}
		} else if (source instanceof ArrayBuffer || ArrayBuffer.isView(source)) {
			doc.addImage(toBytes(source), a, b, c ?? null, d ?? null);
		}
		return this;
	}

	setFontColor(r: number, g: number, b: number, a = 255) {
		this[native_].setFontColor(r, g, b, a ?? 255);
		return this;
	}

	setFillColor(r: number, g: number, b: number, a = 255) {
		this[native_].setFillColor(r, g, b, a ?? 255);
		return this;
	}

	setDrawColor(r: number, g: number, b: number, a = 255) {
		this[native_].setDrawColor(r, g, b, a ?? 255);
		return this;
	}

	addPage(size?: PageSize, orientation?: 'portrait' | 'landscape') {
		assertWritable(this._policy, WRITE_ASSEMBLE, 'addPage');
		if (!size && !orientation) {
			this[native_].addPage();
		} else {
			const { name, width, height } = pageSize(size);
			this[native_].addPage(name, width, height, orientation === 'landscape');
		}
		return this;
	}

	getFontSize(): number {
		return this[native_].fontSize;
	}

	setFontSize(value: number) {
		this[native_].fontSize = value;
		return this;
	}

	setLineWidth(value: number) {
		this[native_].lineWidth = value;
		return this;
	}

	count(): number {
		return this[native_].pageCount;
	}

	getHeight(): number {
		return this[native_].height;
	}

	table(options?: TableOptions): { x: number; y: number } {
		assertWritable(this._policy, WRITE_CONTENT, 'table');
		const page = (fn?: (data: HookData) => void) => (fn ? (data: NativeHookData) => fn.call(this, new HookData(data)) : null);
		const cell = <T>(fn?: (data: CellHookData) => T) => (fn ? (data: NativeCellHookData) => fn.call(this, new CellHookData(data)) : null);
		const willDrawCell = cell(this.willDrawCell);
		const [x, y] = this[native_].table(tableJson(options), page(this.willDrawPage), page(this.didDrawPage), willDrawCell ? (data: NativeCellHookData) => willDrawCell(data) !== false : null, cell(this.didDrawCell));
		return { x: x ?? 0, y: y ?? 0 };
	}
}
