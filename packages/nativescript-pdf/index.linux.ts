import { PDFViewDesktop } from './src/desktop';

declare const interop: any;

export { PageBreak, RotationDirection, TextAlignment, TextBaseline } from './common';
export { CellHookData, HookData, PDFDocument, PdfImage } from './src/desktop';

export class PDFView extends PDFViewDesktop {
	protected readonly _mode = 'gtk';

	createNativeView(): any {
		return new interop.Pointer(this._createView().widget);
	}
}
