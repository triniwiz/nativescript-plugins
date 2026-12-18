import { Utils } from '@nativescript/core';
import type { NativeViewEvent } from './native-module';
import { PDFViewDesktop } from './src/desktop';
import { Xaml } from './winui';

declare const NSWinRT: any;

export { PageBreak, RotationDirection, TextAlignment, TextBaseline } from './common';
export { CellHookData, HookData, PDFDocument, PdfImage } from './src/desktop';

const VK_A = 65;
const VK_C = 67;
const VK_ESCAPE = 27;

/**
 * A ScrollViewer over an empty canvas the size of the document owns scrolling and zooming;
 * the visible pages are drawn into a SurfaceImageSource behind it.
 */
export class PDFView extends PDFViewDesktop {
	protected readonly _mode = 'xaml';
	private _grid: any;
	private _image: any;
	private _scroller: any;
	private _spacer: any;
	private _delegates: any[] = [];
	private _surfaceWidth = 0;
	private _surfaceHeight = 0;
	private _resizePending = false;
	private _selecting = false;
	/** A programmatic ChangeView is in flight with user scrolling and zooming unlocked. */
	private _unlocked = false;

	createNativeView(): any {
		const { Controls, Media, HorizontalAlignment, VerticalAlignment } = Xaml;
		const view = this._createView();
		const grid = new Controls.Grid();
		const image = new Controls.Image();
		image.Stretch = Media.Stretch.Fill;
		image.HorizontalAlignment = HorizontalAlignment.Left;
		image.VerticalAlignment = VerticalAlignment.Top;
		image.IsHitTestVisible = false;
		const scroller = new Controls.ScrollViewer();
		scroller.HorizontalScrollBarVisibility = Controls.ScrollBarVisibility.Auto;
		scroller.VerticalScrollBarVisibility = Controls.ScrollBarVisibility.Auto;
		scroller.IsTabStop = true;
		const spacer = new Controls.Canvas();
		spacer.Background = new Media.SolidColorBrush(Microsoft.UI.Colors.Transparent);
		scroller.Content = spacer;
		grid.Children.Append(image);
		grid.Children.Append(scroller);
		this._grid = grid;
		this._image = image;
		this._scroller = scroller;
		this._spacer = spacer;
		this._surfaceWidth = this._surfaceHeight = 0;
		this._unlocked = false;
		this._applyModes(this.zoomEnabled !== false, this.scrollEnabled !== false);

		const ref = new WeakRef(this);
		const on = (target: any, event: string, type: string, handler: (sender: any, args: any) => void) => {
			const delegate = NSWinRT.asDelegate(type, (sender: any, args: any) => {
				if (ref.deref()) handler(sender, args);
			});
			this._delegates.push(delegate);
			target[event] = delegate;
		};
		on(grid, 'SizeChanged', 'Microsoft.UI.Xaml.SizeChangedEventHandler', () => ref.deref()?._scheduleResize());
		on(scroller, 'ViewChanged', 'Windows.Foundation.EventHandler`1<Microsoft.UI.Xaml.Controls.ScrollViewerViewChangedEventArgs>', (_s, args) => {
			const owner = ref.deref();
			const s = owner?._scroller;
			if (!s) return;
			owner._view?.setHostScroll(s.HorizontalOffset, s.VerticalOffset, s.ZoomFactor);
			if (owner._unlocked && !args.IsIntermediate) owner._lock();
		});
		on(scroller, 'Tapped', 'Microsoft.UI.Xaml.Input.TappedEventHandler', (_s, args) => {
			const owner = ref.deref();
			const p = args.GetPosition(owner._grid);
			owner._view?.tap(p.X, p.Y);
		});
		on(scroller, 'DoubleTapped', 'Microsoft.UI.Xaml.Input.DoubleTappedEventHandler', (_s, args) => {
			const owner = ref.deref();
			const view = owner._view;
			if (!view) return;
			const p = args.GetPosition(owner._grid);
			if (args.PointerDeviceType !== Microsoft.UI.Input.PointerDeviceType.Touch) {
				view.selectWord(p.X, p.Y);
			} else if (view.doubleTapZoom(p.X, p.Y)) {
				args.Handled = true;
			}
		});
		on(spacer, 'PointerPressed', 'Microsoft.UI.Xaml.Input.PointerEventHandler', (_s, args) => ref.deref()?._onPointer(args, 'down'));
		on(spacer, 'PointerMoved', 'Microsoft.UI.Xaml.Input.PointerEventHandler', (_s, args) => ref.deref()?._onPointer(args, 'move'));
		on(spacer, 'PointerReleased', 'Microsoft.UI.Xaml.Input.PointerEventHandler', (_s, args) => ref.deref()?._onPointer(args, 'up'));
		on(scroller, 'KeyDown', 'Microsoft.UI.Xaml.Input.KeyEventHandler', (_s, args) => ref.deref()?._onKey(args));

		view.setViewport(0, 0, 1);
		return grid;
	}

	disposeNativeView(): void {
		const scroller = this._scroller;
		if (scroller) {
			scroller.ViewChanged = null;
			scroller.Tapped = null;
			scroller.DoubleTapped = null;
			scroller.KeyDown = null;
		}
		if (this._spacer) {
			this._spacer.PointerPressed = null;
			this._spacer.PointerMoved = null;
			this._spacer.PointerReleased = null;
		}
		if (this._grid) {
			this._grid.SizeChanged = null;
		}
		this._view?.detachSurface();
		this._delegates = [];
		this._grid = this._image = this._scroller = this._spacer = null;
		super.disposeNativeView();
	}

	protected _onNativeEvent(event: NativeViewEvent): void {
		switch (event.type) {
			case 'frame':
				this._present();
				return;
			case 'scrollRequest':
				this._syncExtent();
				this._changeView(event.x, event.y, event.zoom);
				return;
			case 'loaded':
			case 'zoomChanged':
				this._syncExtent();
				break;
		}
		super._onNativeEvent(event);
	}

	protected _interactionChanged(): void {
		if (!this._unlocked) this._lock();
	}

	/** ZoomMode and ScrollMode Disabled block ChangeView too, so both are unlocked until it lands. */
	private _changeView(x: number, y: number, zoom: number) {
		const scroller = this._scroller;
		if (!scroller) return;
		if (Math.abs(scroller.HorizontalOffset - x) < 0.5 && Math.abs(scroller.VerticalOffset - y) < 0.5 && Math.abs(scroller.ZoomFactor - zoom) < 1e-4) return;
		const locked = this.zoomEnabled === false || this.scrollEnabled === false;
		if (locked) {
			this._unlocked = true;
			this._applyModes(true, true);
		}
		if (!scroller.ChangeView(x, y, zoom, true) && locked) this._lock();
	}

	private _lock() {
		this._unlocked = false;
		this._applyModes(this.zoomEnabled !== false, this.scrollEnabled !== false);
	}

	private _applyModes(zoom: boolean, scroll: boolean) {
		const scroller = this._scroller;
		if (!scroller) return;
		const { ZoomMode, ScrollMode } = Xaml.Controls;
		scroller.ZoomMode = zoom ? ZoomMode.Enabled : ZoomMode.Disabled;
		scroller.HorizontalScrollMode = scroller.VerticalScrollMode = scroll ? ScrollMode.Auto : ScrollMode.Disabled;
	}

	private _scheduleResize() {
		if (this._resizePending) return;
		this._resizePending = true;
		setTimeout(() => {
			this._resizePending = false;
			this._resize();
		}, 0);
	}

	private _resize() {
		const grid = this._grid;
		const view = this._view;
		if (!grid || !view) return;
		const width = grid.ActualWidth;
		const height = grid.ActualHeight;
		const scale = grid.XamlRoot?.RasterizationScale || 1;
		view.setViewport(width, height, scale);
		const pw = Math.max(1, Math.round(width * scale));
		const ph = Math.max(1, Math.round(height * scale));
		if (pw !== this._surfaceWidth || ph !== this._surfaceHeight) {
			const surface = new Xaml.Media.Imaging.SurfaceImageSource(pw, ph, true);
			try {
				view.attachSurface(NSWinRT.interop.pointerKey(surface), pw, ph);
			} catch (e) {
				console.error('PDFView: cannot draw into the SurfaceImageSource', e);
				return;
			}
			this._image.Source = surface;
			this._image.Width = width;
			this._image.Height = height;
			this._surfaceWidth = pw;
			this._surfaceHeight = ph;
		}
		this._syncExtent();
		this._present();
	}

	private _syncExtent() {
		const view = this._view;
		const scroller = this._scroller;
		if (!view || !scroller) return;
		const [width, height] = view.baseContentSize();
		this._spacer.Width = width;
		this._spacer.Height = height;
		const [min, max] = view.zoomBounds();
		scroller.MinZoomFactor = min;
		scroller.MaxZoomFactor = max;
	}

	private _present() {
		try {
			this._view?.present();
		} catch (e) {
			console.error('PDFView: present failed', e);
		}
	}

	private _onPointer(args: any, phase: 'down' | 'move' | 'up') {
		const view = this._view;
		const pointer = args.Pointer;
		if (!view || pointer?.PointerDeviceType !== Microsoft.UI.Input.PointerDeviceType.Mouse) return;
		const p = args.GetCurrentPoint(this._grid).Position;
		if (phase === 'down') {
			this._selecting = view.selectBegin(p.X, p.Y);
			if (this._selecting) this._spacer.CapturePointer(pointer);
			this._scroller.Focus(Xaml.FocusState.Pointer);
		} else if (this._selecting && phase === 'move') {
			view.selectUpdate(p.X, p.Y);
		} else if (this._selecting) {
			this._selecting = false;
			view.selectEnd();
			this._spacer.ReleasePointerCapture(pointer);
		}
		args.Handled = this._selecting;
	}

	private _onKey(args: any) {
		const view = this._view;
		if (!view) return;
		const ctrl = (Microsoft.UI.Input.InputKeyboardSource.GetKeyStateForCurrentThread(Windows.System.VirtualKey.Control) & 1) !== 0;
		const key = args.Key;
		if (ctrl && key === VK_C && view.copyEnabled && view.selectedText) {
			Utils.copyToClipboard(view.selectedText);
			args.Handled = true;
		} else if (ctrl && key === VK_A) {
			view.selectPage();
			args.Handled = true;
		} else if (key === VK_ESCAPE) {
			view.clearSelection();
			args.Handled = true;
		}
	}
}

declare const Microsoft: any;
declare const Windows: any;
