import { StarRatingBase, maxProperty, valueProperty, fillModeProperty, FillMode, indicatorProperty, filledColorProperty, emptyColorProperty } from './common';
import { Color } from '@nativescript/core';

export { FillMode };

const defaultFilledColor = new Color('blue');
const defaultEmptyColor = new Color('white');

function stepSizeFor(fillMode: FillMode | string): number {
	switch (fillMode) {
		case FillMode.HALF:
			return 0.5;
		case FillMode.PRECISE:
			return 0.1;
		default:
			return 1;
	}
}

function tint(drawable: android.graphics.drawable.Drawable, color: Color) {
	if (!drawable) {
		return;
	}
	if (android.os.Build.VERSION.SDK_INT >= 29) {
		drawable.setColorFilter(new android.graphics.BlendModeColorFilter(color.android, android.graphics.BlendMode.SRC_ATOP));
	} else {
		drawable.setColorFilter(color.android, android.graphics.PorterDuff.Mode.SRC_ATOP);
	}
}

export class StarRating extends StarRatingBase {
	// eslint-disable-next-line @typescript-eslint/ban-ts-comment
	// @ts-ignore
	nativeView: android.widget.LinearLayout;
	private _ratingBar: android.widget.RatingBar;
	private _stars: android.graphics.drawable.LayerDrawable;

	public createNativeView() {
		this._ratingBar = new android.widget.RatingBar(this._context);
		this._ratingBar.setLayoutParams(new android.widget.LinearLayout.LayoutParams(android.widget.LinearLayout.LayoutParams.WRAP_CONTENT, android.widget.LinearLayout.LayoutParams.WRAP_CONTENT));
		this._stars = this._ratingBar.getProgressDrawable() as android.graphics.drawable.LayerDrawable;
		const nativeView = new android.widget.LinearLayout(this._context);
		nativeView.addView(this._ratingBar);
		return nativeView;
	}

	public initNativeView() {
		super.initNativeView();
		this._applyFilledColor(this.filledColor ?? defaultFilledColor);
		this._applyEmptyColor(this.emptyColor ?? defaultEmptyColor);
		this._ratingBar.setIsIndicator(Boolean(this.indicator));
		this._applyStars();
		const ref = new WeakRef(this);
		this._ratingBar.setOnRatingBarChangeListener(
			new android.widget.RatingBar.OnRatingBarChangeListener({
				onRatingChanged: function (ratingBar: android.widget.RatingBar, rating: number, fromUser: boolean) {
					const owner = ref.deref();
					if (owner && fromUser) {
						valueProperty.nativeValueChange(owner, rating);
					}
				},
			}),
		);
	}

	public disposeNativeView() {
		this._ratingBar?.setOnRatingBarChangeListener(null);
		this._ratingBar = null;
		this._stars = null;
		super.disposeNativeView();
	}

	// RatingBar.setStepSize rescales the progress max from the current star count, so star count,
	// step size and rating have to be applied in this order.
	private _applyStars() {
		const ratingBar = this._ratingBar;
		if (!ratingBar) {
			return;
		}
		ratingBar.setNumStars(Number(this.max));
		ratingBar.setStepSize(stepSizeFor(this.fillMode));
		ratingBar.setRating(Number(this.value));
	}

	private _applyEmptyColor(color: Color) {
		tint(this._stars?.getDrawable(0), color);
	}

	private _applyFilledColor(color: Color) {
		if (this._stars) {
			tint(this._stars.getDrawable(1), color);
			tint(this._stars.getDrawable(2), color);
		}
	}

	[emptyColorProperty.setNative](value: Color) {
		this._applyEmptyColor(value instanceof Color ? value : defaultEmptyColor);
	}

	[filledColorProperty.setNative](value: Color) {
		this._applyFilledColor(value instanceof Color ? value : defaultFilledColor);
	}

	[fillModeProperty.setNative](value: FillMode) {
		this._applyStars();
	}

	[indicatorProperty.setNative](value: boolean) {
		this._ratingBar?.setIsIndicator(value);
	}

	[valueProperty.setNative](value: number) {
		this._ratingBar?.setRating(Number(value));
	}

	[maxProperty.setNative](max: number) {
		this._applyStars();
	}
}
