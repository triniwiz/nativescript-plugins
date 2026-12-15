import { View, Property, CssProperty, Style, booleanConverter, Color } from '@nativescript/core';

export enum FillMode {
	FULL = 'full',
	HALF = 'half',
	PRECISE = 'precise',
}

export abstract class StarRatingBase extends View {
	max: number;
	value: number;
    starSize: number;
    starMargin: number;
	fillMode: FillMode;
	indicator: boolean;
	updateOnTouch: boolean;

	get emptyBorderColor(): Color {
		return this.style.emptyBorderColor;
	}
	set emptyBorderColor(value: Color | string) {
		this.style.emptyBorderColor = value as Color;
	}

	get filledBorderColor(): Color {
		return this.style.filledBorderColor;
	}
	set filledBorderColor(value: Color | string) {
		this.style.filledBorderColor = value as Color;
	}

	get emptyColor(): Color {
		return this.style.emptyColor;
	}
	set emptyColor(value: Color | string) {
		this.style.emptyColor = value as Color;
	}

	get filledColor(): Color {
		return this.style.filledColor;
	}
	set filledColor(value: Color | string) {
		this.style.filledColor = value as Color;
	}
}

function colorConverter(value: string | Color): Color {
	return value instanceof Color ? value : new Color(value);
}

export const maxProperty = new Property<StarRatingBase, number>({
	name: 'max',
	defaultValue: 5,
	valueConverter: (value) => parseInt(value, 10),
});
export const valueProperty = new Property<StarRatingBase, number>({
	name: 'value',
	defaultValue: 1,
	valueConverter: parseFloat,
});
export const starSize = new Property<StarRatingBase, number>({
	name: 'starSize',
	defaultValue: 20,
	valueConverter: parseFloat,
});
export const starMargin = new Property<StarRatingBase, number>({
	name: 'starMargin',
	defaultValue: 5,
	valueConverter: parseFloat,
});
export const fillModeProperty = new Property<StarRatingBase, FillMode | 'full' | 'half' | 'precise'>({
	name: 'fillMode',
	defaultValue: FillMode.FULL,
});
export const emptyBorderColorProperty = new CssProperty<Style, Color>({
	name: 'emptyBorderColor',
	cssName: 'empty-border-color',
	equalityComparer: Color.equals,
	valueConverter: colorConverter,
});
export const filledBorderColorProperty = new CssProperty<Style, Color>({
	name: 'filledBorderColor',
	cssName: 'filled-border-color',
	equalityComparer: Color.equals,
	valueConverter: colorConverter,
});
export const emptyColorProperty = new CssProperty<Style, Color>({
	name: 'emptyColor',
	cssName: 'empty-color',
	equalityComparer: Color.equals,
	valueConverter: colorConverter,
});
export const filledColorProperty = new CssProperty<Style, Color>({
	name: 'filledColor',
	cssName: 'filled-color',
	equalityComparer: Color.equals,
	valueConverter: colorConverter,
});
export const indicatorProperty = new Property<StarRatingBase, boolean>({
	name: 'indicator',
	defaultValue: false,
	valueConverter: booleanConverter,
});
export const updateOnTouch = new Property<StarRatingBase, boolean>({
    name: 'updateOnTouch',
    defaultValue: false,
    valueConverter: booleanConverter,
});
declare module '@nativescript/core/ui/styling/style' {
	interface Style {
		emptyBorderColor: Color;
		filledBorderColor: Color;
		emptyColor: Color;
		filledColor: Color;
	}
}

starSize.register(StarRatingBase);
starMargin.register(StarRatingBase);
updateOnTouch.register(StarRatingBase);
indicatorProperty.register(StarRatingBase);
fillModeProperty.register(StarRatingBase);
emptyBorderColorProperty.register(Style);
filledBorderColorProperty.register(Style);
emptyColorProperty.register(Style);
filledColorProperty.register(Style);
maxProperty.register(StarRatingBase);
valueProperty.register(StarRatingBase);
