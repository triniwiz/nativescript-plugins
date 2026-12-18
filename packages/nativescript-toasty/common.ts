import { Color, CoreTypes } from '@nativescript/core';

export enum ToastDuration {
	'SHORT' = 'short',
	'LONG' = 'long',
}

export enum ToastPosition {
	'BOTTOM' = 'bottom',
	'BOTTOM_LEFT' = 'bottomLeft',
	'BOTTOM_RIGHT' = 'bottomRight',
	'CENTER' = 'center',
	'CENTER_LEFT' = 'centerLeft',
	'CENTER_RIGHT' = 'centerRight',
	'TOP' = 'top',
	'TOP_LEFT' = 'topLeft',
	'TOP_RIGHT' = 'topRight',
}

export interface ToastyOptions {
	/**
	 * Message text of the Toast.
	 */
	text: string;

	/**
	 * Duration to show the Toast.
	 */
	duration?: ToastDuration;

	/**
	 * Position of the Toast.
	 */
	position?: ToastPosition;

	/**
	 * Text color of the Toast message.
	 */
	textColor?: Color | string;

	/**
	 * Background Color of the Toast.
	 */
	backgroundColor?: Color | string;

	/**
	 *  Y Position
	 */
	yAxisOffset?: CoreTypes.LengthType | number;
	/**
	 *  X Position
	 */
	xAxisOffset?: CoreTypes.LengthType | number;

	/**
	 *  Tap toast to dismiss
	 */
	tapToDismiss?: boolean;

	/**
	 * View to anchor the toast to: a NativeScript `View` or a native `UIView` / `android.view.View`.
	 * iOS shows the toast inside this view; Android shows it above the view.
	 */
	anchorView?: any;

	/**
	 * Android specific configuration options.
	 */
	android?: {
		/**
		 *   Called when the toast is shown.
		 */
		onShown?: () => void;
		/**
		 *   Called when the toast is hidden.
		 */
		onHidden?: () => void;
	};

	/**
	 * iOS Specific configuration options.
	 */
	ios?: {
		/**
		 * The number of lines to allow for the toast message.
		 */
		messageNumberOfLines?: number;

		/**
		 * The corner radius of the Toast.
		 */
		cornerRadius?: number;

		/**
		 * True to display a shadow for the Toast.
		 */
		displayShadow?: boolean;

		/**
		 * The color of the shadow. Only visible if `displayShadow` is true.
		 */
		shadowColor?: Color | string;
	};
}
