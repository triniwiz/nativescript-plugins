import { booleanConverter, Color, CssProperty, Property, Style, View } from '@nativescript/core';
import type { PDFDocumentOptions, PDFOutlineItem, PDFPermission, PDFProperties, PDFRect, PDFRenderOptions, PDFSearchMatch, PDFEncryptionOptions, Units } from '.';

export type PDFFitMode = 'width' | 'page';
export type PDFScrollDirection = 'vertical' | 'horizontal';

export class PDFViewBase extends View {
	src: string;
	minZoom: number;
	maxZoom: number;
	fitMode: PDFFitMode;
	scrollDirection: PDFScrollDirection;
	pagingEnabled: boolean;
	linksEnabled: boolean;
	textSelectionEnabled: boolean;
	zoomEnabled: boolean;
	doubleTapZoomEnabled: boolean;
	scrollEnabled: boolean;
	copyEnabled: boolean;
	searchHighlightsEnabled: boolean;
	annotationsEnabled: boolean;
	formsEnabled: boolean;
	documentOptions: PDFDocumentOptions;

	get searchHighlightColor(): Color {
		return this.style.searchHighlightColor;
	}

	set searchHighlightColor(value: Color) {
		this.style.searchHighlightColor = value;
	}

	get searchCurrentColor(): Color {
		return this.style.searchCurrentColor;
	}

	set searchCurrentColor(value: Color) {
		this.style.searchCurrentColor = value;
	}

	get pageSpacing(): number {
		return this.style.pageSpacing;
	}

	set pageSpacing(value: number) {
		this.style.pageSpacing = value;
	}

	get pageBackgroundColor(): Color {
		return this.style.pageBackgroundColor;
	}

	set pageBackgroundColor(value: Color) {
		this.style.pageBackgroundColor = value;
	}
}

declare module '@nativescript/core/ui/styling/style' {
	interface Style {
		pageSpacing: number;
		pageBackgroundColor: Color;
		searchHighlightColor: Color;
		searchCurrentColor: Color;
	}
}

export function toNumber(value: number | string, fallback: number): number {
	const n = typeof value === 'number' ? value : parseFloat(value);
	return isNaN(n) ? fallback : n;
}

export const srcProperty = new Property<PDFViewBase, string>({
	name: 'src',
	defaultValue: '',
});
srcProperty.register(PDFViewBase);

export const minZoomProperty = new Property<PDFViewBase, number>({
	name: 'minZoom',
	defaultValue: 1,
	valueConverter: (v) => toNumber(v, 1),
});
minZoomProperty.register(PDFViewBase);

export const maxZoomProperty = new Property<PDFViewBase, number>({
	name: 'maxZoom',
	defaultValue: 5,
	valueConverter: (v) => toNumber(v, 5),
});
maxZoomProperty.register(PDFViewBase);

export const fitModeProperty = new Property<PDFViewBase, PDFFitMode>({
	name: 'fitMode',
	defaultValue: 'width',
	valueConverter: (v) => (v === 'page' ? 'page' : 'width'),
});
fitModeProperty.register(PDFViewBase);

export const scrollDirectionProperty = new Property<PDFViewBase, PDFScrollDirection>({
	name: 'scrollDirection',
	defaultValue: 'vertical',
	valueConverter: (v) => (v === 'horizontal' ? 'horizontal' : 'vertical'),
});
scrollDirectionProperty.register(PDFViewBase);

export const pagingEnabledProperty = new Property<PDFViewBase, boolean>({
	name: 'pagingEnabled',
	defaultValue: false,
	valueConverter: booleanConverter,
});
pagingEnabledProperty.register(PDFViewBase);

/** Device-independent pixels. */
export const pageSpacingProperty = new CssProperty<Style, number>({
	name: 'pageSpacing',
	cssName: 'page-spacing',
	defaultValue: 16,
	valueConverter: (v) => toNumber(v, 16),
});
pageSpacingProperty.register(Style);

export const pageBackgroundColorProperty = new CssProperty<Style, Color>({
	name: 'pageBackgroundColor',
	cssName: 'page-background-color',
	equalityComparer: Color.equals,
	valueConverter: (v) => new Color(v),
});
pageBackgroundColorProperty.register(Style);

export const linksEnabledProperty = new Property<PDFViewBase, boolean>({
	name: 'linksEnabled',
	defaultValue: true,
	valueConverter: booleanConverter,
});
linksEnabledProperty.register(PDFViewBase);

export const textSelectionEnabledProperty = new Property<PDFViewBase, boolean>({
	name: 'textSelectionEnabled',
	defaultValue: true,
	valueConverter: booleanConverter,
});
textSelectionEnabledProperty.register(PDFViewBase);

function toggle(name: string, unset = false) {
	const property = new Property<PDFViewBase, boolean>({
		name,
		defaultValue: unset ? undefined : true,
		valueConverter: booleanConverter,
	});
	property.register(PDFViewBase);
	return property;
}

export const zoomEnabledProperty = toggle('zoomEnabled');
export const doubleTapZoomEnabledProperty = toggle('doubleTapZoomEnabled');
export const scrollEnabledProperty = toggle('scrollEnabled');
export const copyEnabledProperty = toggle('copyEnabled');
export const searchHighlightsEnabledProperty = toggle('searchHighlightsEnabled');
/** Unset until assigned, so the document's option applies. */
export const annotationsEnabledProperty = toggle('annotationsEnabled', true);
export const formsEnabledProperty = toggle('formsEnabled', true);

export const documentOptionsProperty = new Property<PDFViewBase, PDFDocumentOptions>({
	name: 'documentOptions',
});
documentOptionsProperty.register(PDFViewBase);

export const searchHighlightColorProperty = new CssProperty<Style, Color>({
	name: 'searchHighlightColor',
	cssName: 'search-highlight-color',
	defaultValue: new Color(102, 255, 214, 0),
	equalityComparer: Color.equals,
	valueConverter: (v) => new Color(v),
});
searchHighlightColorProperty.register(Style);

export const searchCurrentColorProperty = new CssProperty<Style, Color>({
	name: 'searchCurrentColor',
	cssName: 'search-current-color',
	defaultValue: new Color(140, 255, 120, 0),
	equalityComparer: Color.equals,
	valueConverter: (v) => new Color(v),
});
searchCurrentColorProperty.register(Style);

/** A buffer that covers exactly the given bytes, without copying when possible. */
export function exactBuffer(value: ArrayBuffer | ArrayBufferView): ArrayBuffer {
	if (value instanceof ArrayBuffer) {
		return value;
	}
	const buffer = value.buffer as ArrayBuffer;
	if (value.byteOffset === 0 && value.byteLength === buffer.byteLength) {
		return buffer;
	}
	return buffer.slice(value.byteOffset, value.byteOffset + value.byteLength);
}

export enum PageBreak {
	Auto = 'auto',
	Avoid = 'avoid',
	Always = 'always',
}

export enum TextAlignment {
	Left = 'left',
	Center = 'center',
	Right = 'right',
	Justify = 'justify',
}

export enum TextBaseline {
	Alphabetic = 'alphabetic',
	Ideographic = 'ideographic',
	Bottom = 'bottom',
	Top = 'top',
	Middle = 'middle',
	Hanging = 'hanging',
}

export enum RotationDirection {
	CW = 'cw',
	CCW = 'ccw',
}

export type BoxInput = number | [number] | [number, number] | [number, number, number] | [number, number, number, number];

// CSS / jsPDF-AutoTable shorthand order, normalized to [top, right, bottom, left].
export function parseBox(value: BoxInput): [number, number, number, number] | null {
	if (typeof value === 'number') {
		return [value, value, value, value];
	}
	if (!Array.isArray(value)) {
		return null;
	}
	switch (value.length) {
		case 1:
			return [value[0], value[0], value[0], value[0]];
		case 2:
			return [value[0], value[1], value[0], value[1]];
		case 3:
			return [value[0], value[1], value[2], value[1]];
		case 4:
			return [value[0], value[1], value[2], value[3]];
		default:
			return null;
	}
}

// Older Android builds formatted the table position with the device locale (comma decimals).
export function parseTablePosition(value: string): { x: number; y: number } | null {
	if (!value) {
		return null;
	}
	try {
		const position = JSON.parse(value);
		return { x: Number(position.x), y: Number(position.y) };
	} catch (e) {
		const x = /"x"\s*:\s*(-?\d+(?:[.,]\d+)?)/.exec(value);
		const y = /"y"\s*:\s*(-?\d+(?:[.,]\d+)?)/.exec(value);
		if (x && y) {
			return { x: Number(x[1].replace(',', '.')), y: Number(y[1].replace(',', '.')) };
		}
	}
	return null;
}

export function parsePageBreak(value: PageBreak | 'auto' | 'avoid' | 'always'): 0 | 1 | 2 {
	switch (value) {
		case 'avoid':
			return 1;
		case 'always':
			return 2;
		default:
			return 0;
	}
}

const POINTS_PER_UNIT: Record<Units, number> = { mm: 72 / 25.4, cm: 72 / 2.54, inches: 72, points: 1 };

export function pointsPerUnit(units?: Units): number {
	return POINTS_PER_UNIT[units] ?? POINTS_PER_UNIT.mm;
}

/** Native unit codes: mm 0, points 1, cm 2, inches 3. */
export function unitCode(units?: Units): number {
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

/** Op classes checked by {@link assertWritable}. */
export const WRITE_CONTENT = 1;
export const WRITE_ASSEMBLE = 2;
export const WRITE_ANNOTATE = 4;

const PERMISSION_MODIFY = 1 << 3;
const PERMISSION_COPY = 1 << 4;
const PERMISSION_ANNOTATE = 1 << 5;
const PERMISSION_ASSEMBLE = 1 << 10;

/** Write state of an opened document, resolved once from its options and permissions. */
export interface DocumentPolicy {
	/** WRITE_* bits that throw. */
	denied: number;
	readOnly: boolean;
	copyAllowed: boolean;
	annotations: boolean;
	forms: boolean;
}

export const DEFAULT_POLICY: DocumentPolicy = { denied: 0, readOnly: false, copyAllowed: true, annotations: true, forms: true };

/** `permissions` are the FPDF_GetDocPermissions bits, only read for encrypted files. */
export function documentPolicy(options: PDFDocumentOptions | undefined, encrypted: boolean, permissions: number): DocumentPolicy {
	if (!options) {
		return DEFAULT_POLICY;
	}
	const readOnly = !!options.readOnly;
	let denied = readOnly ? WRITE_CONTENT | WRITE_ASSEMBLE | WRITE_ANNOTATE : 0;
	let copyAllowed = true;
	if (options.enforcePermissions && encrypted) {
		if (!(permissions & PERMISSION_MODIFY)) denied |= WRITE_CONTENT;
		if (!(permissions & PERMISSION_ASSEMBLE)) denied |= WRITE_ASSEMBLE;
		if (!(permissions & PERMISSION_ANNOTATE)) denied |= WRITE_ANNOTATE;
		copyAllowed = (permissions & PERMISSION_COPY) !== 0;
	}
	return { denied, readOnly, copyAllowed, annotations: options.annotations !== false, forms: options.forms !== false };
}

/** Throws when `policy` denies any of the `op` bits; `name` is only read to build the message. */
export function assertWritable(policy: DocumentPolicy, op: number, name: string): void {
	if (policy.denied & op) {
		throw writeError(policy, op, name);
	}
}

function writeError(policy: DocumentPolicy, op: number, name: string): Error {
	if (policy.readOnly) {
		return new Error(`PDFDocument is read-only: ${name}() is not allowed`);
	}
	const denied = policy.denied & op;
	const permission = denied & WRITE_CONTENT ? 'modify' : denied & WRITE_ASSEMBLE ? 'assemble' : 'annotate';
	return new Error(`The document's permissions do not allow '${permission}': ${name}() is not allowed`);
}

/** The view's own value once assigned, otherwise the document's. */
export function viewAnnotations(view: PDFViewBase, policy: DocumentPolicy | undefined): boolean {
	const value = view.annotationsEnabled;
	return value === undefined || value === null ? (policy ?? DEFAULT_POLICY).annotations : value !== false;
}

export function viewForms(view: PDFViewBase, policy: DocumentPolicy | undefined): boolean {
	const value = view.formsEnabled;
	return value === undefined || value === null ? (policy ?? DEFAULT_POLICY).forms : value !== false;
}

export function viewCopy(view: PDFViewBase, policy: DocumentPolicy | undefined): boolean {
	return view.copyEnabled !== false && (policy ?? DEFAULT_POLICY).copyAllowed;
}

const PERMISSION_BITS: [PDFPermission, number][] = [
	['print', 1 << 2],
	['modify', 1 << 3],
	['copy', 1 << 4],
	['annotate', 1 << 5],
	['fillForms', 1 << 8],
	['accessibility', 1 << 9],
	['assemble', 1 << 10],
	['printHighQuality', 1 << 11],
];

export function permissionsFromBits(bits: number): PDFPermission[] {
	return PERMISSION_BITS.filter(([, bit]) => (bits & bit) !== 0).map(([name]) => name);
}

export function permissionBits(permissions?: PDFPermission[]): number {
	const list = permissions ?? PERMISSION_BITS.map(([name]) => name);
	let bits = 0;
	for (const [name, bit] of PERMISSION_BITS) {
		if (list.includes(name)) {
			bits |= bit;
		}
	}
	return bits;
}

/** Native codes: AES-256 0, AES-128 1, RC4 2. */
export function encryptionAlgorithmCode(encryption?: PDFEncryptionOptions): number {
	switch (encryption?.algorithm) {
		case 'aes128':
			return 1;
		case 'rc4':
			return 2;
		default:
			return 0;
	}
}

/** Native metadata key order. */
export const METADATA_KEYS: (keyof PDFProperties)[] = ['title', 'author', 'subject', 'keywords', 'creator', 'producer', 'creationDate', 'modificationDate'];

function pad(value: number, width = 2): string {
	return String(value).padStart(width, '0');
}

/** A PDF date string in UTC, e.g. `D:20240102030405Z`. */
export function pdfDate(date: Date): string {
	return `D:${pad(date.getUTCFullYear(), 4)}${pad(date.getUTCMonth() + 1)}${pad(date.getUTCDate())}${pad(date.getUTCHours())}${pad(date.getUTCMinutes())}${pad(date.getUTCSeconds())}Z`;
}

/** `undefined` leaves the key unchanged, `null` removes it. */
export function metadataValue(properties: PDFProperties, key: keyof PDFProperties): string | null | undefined {
	if (!(key in properties) || properties[key] === undefined) {
		return undefined;
	}
	const value = properties[key];
	if (value === null || value === '') {
		return null;
	}
	return value instanceof Date ? pdfDate(value) : String(value);
}

export function parseJson<T>(json: string | null | undefined, fallback: T): T {
	if (!json) {
		return fallback;
	}
	try {
		return JSON.parse(json);
	} catch (e) {
		return fallback;
	}
}

export function parseProperties(json: string | null | undefined): PDFProperties {
	const properties = parseJson<PDFProperties & { creationDate?: any; modificationDate?: any }>(json, {});
	if (typeof properties.creationDate === 'string') {
		properties.creationDate = new Date(properties.creationDate);
	}
	if (typeof properties.modificationDate === 'string') {
		properties.modificationDate = new Date(properties.modificationDate);
	}
	return properties;
}

export function decodeRects(data: ArrayLike<number>, offset: number, count: number): PDFRect[] {
	const rects: PDFRect[] = new Array(count);
	for (let i = 0; i < count; i++) {
		const o = offset + i * 4;
		rects[i] = { x: data[o], y: data[o + 1], width: data[o + 2], height: data[o + 3] };
	}
	return rects;
}

/** Decodes `matchCount` entries of `[start, count, rectCount, (x, y, width, height)...]` into `out`; returns the next offset. */
export function decodeMatches(data: ArrayLike<number>, offset: number, matchCount: number, page: number, out: PDFSearchMatch[]): number {
	for (let i = 0; i < matchCount; i++) {
		const rectCount = data[offset + 2];
		out.push({ page, index: data[offset], length: data[offset + 1], rects: decodeRects(data, offset + 3, rectCount) });
		offset += 3 + rectCount * 4;
	}
	return offset;
}

/** Native search records: `[page index, pages searched, match count, matches...]` repeated. */
export function decodeSearchRecords(data: ArrayLike<number>, onPage: (page: number, matches: PDFSearchMatch[], pagesSearched: number) => void): void {
	let offset = 0;
	const length = data.length;
	while (offset + 3 <= length) {
		const page = data[offset] + 1;
		const pagesSearched = data[offset + 1];
		const count = data[offset + 2];
		const matches: PDFSearchMatch[] = [];
		offset = decodeMatches(data, offset + 3, count, page, matches);
		onPage(page, matches, pagesSearched);
	}
}

/** Pixel size for rendering a `width`x`height` point page. */
export function renderSize(width: number, height: number, options?: PDFRenderOptions): { width: number; height: number } {
	const maxWidth = options?.width;
	const maxHeight = options?.height;
	let scale: number;
	if (maxWidth > 0 || maxHeight > 0) {
		scale = Math.min(maxWidth > 0 ? maxWidth / width : Infinity, maxHeight > 0 ? maxHeight / height : Infinity);
	} else {
		scale = options?.scale > 0 ? options.scale : 1;
	}
	return { width: Math.max(1, Math.round(width * scale)), height: Math.max(1, Math.round(height * scale)) };
}

/** `null` for transparent, otherwise 0xAARRGGBB (unsigned). */
export function renderBackground(options?: PDFRenderOptions): number | null {
	if (options?.background === null) {
		return null;
	}
	const background = options?.background;
	if (background === undefined) {
		return 0xffffffff;
	}
	const color = background instanceof Color ? background : new Color(background);
	return color.argb >>> 0;
}

export interface FlatOutline {
	titles: string[];
	/** Empty when the item has no URL. */
	urls: string[];
	depths: number[];
	/** 0-based, -1 without a destination. */
	pages: number[];
	/** x, y, zoom per item, NaN when absent. */
	coordinates: number[];
	open: boolean[];
}

export function flattenOutline(items: PDFOutlineItem[]): FlatOutline {
	const out: FlatOutline = { titles: [], urls: [], depths: [], pages: [], coordinates: [], open: [] };
	const visit = (list: PDFOutlineItem[], depth: number) => {
		for (const item of list ?? []) {
			const destination = item.destination;
			out.titles.push(item.title ?? '');
			out.urls.push(destination ? '' : (item.url ?? ''));
			out.depths.push(depth);
			out.pages.push(destination && destination.page >= 1 ? destination.page - 1 : -1);
			out.coordinates.push(destination?.x ?? NaN, destination?.y ?? NaN, destination?.zoom ?? NaN);
			out.open.push(!!item.open);
			visit(item.children, depth + 1);
		}
	};
	visit(items, 0);
	return out;
}

export function abortError(): Error {
	const error = new Error('The operation was aborted.');
	error.name = 'AbortError';
	return error;
}

/** Messages for native open error codes. */
export function openError(code: number, source: string): Error {
	switch (code) {
		case 1:
			return new Error(`Unable to read ${source}`);
		case 3:
			return new Error('Incorrect password');
		case 4:
			return new Error('Unsupported security handler');
		default:
			return new Error(`Invalid or corrupt PDF: ${source}`);
	}
}
