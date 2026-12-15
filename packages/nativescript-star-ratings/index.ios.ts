import { StarRatingBase, maxProperty, valueProperty, emptyBorderColorProperty, filledBorderColorProperty, emptyColorProperty, filledColorProperty, fillModeProperty, indicatorProperty, FillMode, starSize, starMargin, updateOnTouch } from './common';
import { Color } from '@nativescript/core';

export { FillMode };

const defaultEmptyBorderColor = new Color('blue');
const defaultFilledBorderColor = new Color('blue');
const defaultEmptyColor = new Color('white');
const defaultFilledColor = new Color('blue');

function toUIColor(value: Color | string, fallback: Color): UIColor {
	if (value instanceof Color) {
		return value.ios;
	}
	if (typeof value === 'string' && Color.isValid(value)) {
		return new Color(value).ios;
	}
	return fallback.ios;
}

export class StarRating extends StarRatingBase {
	nativeViewProtected: CosmosView;

	createNativeView() {
		const nativeView = CosmosView.new();
		nativeView.settings = CosmosSettings.new();
		nativeView.settings.emptyBorderColor = defaultEmptyBorderColor.ios;
		nativeView.settings.emptyColor = defaultEmptyColor.ios;
		nativeView.settings.filledBorderColor = defaultFilledBorderColor.ios;
		nativeView.settings.filledColor = defaultFilledColor.ios;
		nativeView.rating = 0;
		nativeView.settings.minTouchRating = 0;
		nativeView.settings.updateOnTouch = true;
		nativeView.settings.starSize = 30;
		nativeView.settings.starMargin = 5;
		return nativeView;
	}

	initNativeView() {
		super.initNativeView();
		this._handleSize(this.starSize);
		this._handleMargin(this.starMargin);
		this._handleMax(this.max);
		this._handleValue(this.value);
		this._handleFillMode(this.fillMode);
		this._handleUpdateOnTouch();
	}

	public onLoaded() {
		super.onLoaded();
		const ref = new WeakRef(this);
		this.nativeViewProtected.didFinishTouchingCosmos = (value) => {
			const owner = ref.deref();
			if (owner) {
				valueProperty.nativeValueChange(owner, value);
			}
		};
	}

	public onUnloaded() {
		if (this.nativeViewProtected) {
			this.nativeViewProtected.didFinishTouchingCosmos = null;
		}
		super.onUnloaded();
	}

	private _refresh() {
		this.nativeViewProtected?.update();
	}

	[emptyBorderColorProperty.setNative](value: Color) {
		this.nativeViewProtected.settings.emptyBorderColor = toUIColor(value, defaultEmptyBorderColor);
		this._refresh();
	}

	[filledBorderColorProperty.setNative](value: Color) {
		this.nativeViewProtected.settings.filledBorderColor = toUIColor(value, defaultFilledBorderColor);
		this._refresh();
	}

	[emptyColorProperty.setNative](value: Color) {
		this.nativeViewProtected.settings.emptyColor = toUIColor(value, defaultEmptyColor);
		this._refresh();
	}

	[filledColorProperty.setNative](value: Color) {
		this.nativeViewProtected.settings.filledColor = toUIColor(value, defaultFilledColor);
		this._refresh();
	}

	private _handleFillMode(value) {
		if (this.nativeViewProtected) {
			switch (value) {
				case FillMode.HALF:
					this.nativeViewProtected.settings.fillMode = StarFillMode.Half;
					break;
				case FillMode.PRECISE:
					this.nativeViewProtected.settings.fillMode = StarFillMode.Precise;
					break;
				default:
					this.nativeViewProtected.settings.fillMode = StarFillMode.Full;
					break;
			}
			this._refresh();
		}
	}

	[fillModeProperty.setNative](value: FillMode) {
		this._handleFillMode(value);
	}

	private _handleValue(value) {
		if (this.nativeViewProtected) {
			this.nativeViewProtected.rating = Number(value);
		}
	}

	[valueProperty.setNative](value: number) {
		this._handleValue(value);
	}

	private _handleMax(max) {
		if (this.nativeViewProtected) {
			this.nativeViewProtected.settings.totalStars = Number(max);
			this._updateSize();
		}
	}

	private _updateSize() {
		const nativeView = this.nativeViewProtected;
		if (nativeView) {
			nativeView.update();
			this.width = nativeView.intrinsicContentSize.width;
			this.height = nativeView.intrinsicContentSize.height;
		}
	}

	[maxProperty.setNative](max: number) {
		this._handleMax(max);
	}

	[starSize.setNative](value) {
		this._handleSize(value);
	}

	private _handleSize(value) {
		if (this.nativeViewProtected) {
			this.nativeViewProtected.settings.starSize = Number(value);
			this._updateSize();
		}
	}

	[starMargin.setNative](value) {
		this._handleMargin(value);
	}

	private _handleMargin(value) {
		if (this.nativeViewProtected) {
			this.nativeViewProtected.settings.starMargin = Number(value);
			this._updateSize();
		}
	}

	[updateOnTouch.setNative](value) {
		this._handleUpdateOnTouch();
	}

	[indicatorProperty.setNative](value) {
		this._handleUpdateOnTouch();
	}

	private _handleUpdateOnTouch() {
		if (this.nativeViewProtected) {
			this.nativeViewProtected.settings.updateOnTouch = !!this.updateOnTouch && !this.indicator;
		}
	}
}
