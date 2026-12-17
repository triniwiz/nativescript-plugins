import { booleanConverter, Color, CssProperty, Property, Style, View } from '@nativescript/core';

export type PDFFitMode = 'width' | 'page';
export type PDFScrollDirection = 'vertical' | 'horizontal';

export class PDFViewBase extends View {
	src: string;
	minZoom: number;
	maxZoom: number;
	fitMode: PDFFitMode;
	scrollDirection: PDFScrollDirection;
	pagingEnabled: boolean;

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
