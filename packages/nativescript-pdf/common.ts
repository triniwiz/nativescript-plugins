import { Property, View } from '@nativescript/core';
export class PDFViewBase extends View {
	src: string;
}

export const srcProperty = new Property<PDFViewBase, string>({
	name: 'src',
	defaultValue: '',
});

srcProperty.register(PDFViewBase);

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
