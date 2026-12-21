/** The NativeScript Windows runtime's WinRT projections this plugin uses. */

declare const NSWinRT: {
	asDelegate(type: string, fn: (...args: any[]) => any): any;
};
declare const Microsoft: any;
declare const Windows: any;
