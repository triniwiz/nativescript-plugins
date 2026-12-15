import { PopupOptions } from './common';

export * from './common';

export declare class Popup {
	constructor(options?: PopupOptions);
	/**
	 * Resolves with the value passed to `hidePopup`, or `undefined` when the user dismisses the popup.
	 */
	showPopup<T = any>(source: any, view: any): Promise<T>;
	hidePopup(data?: any): void;
}
