import { TNSRTCScaling, WebRTCViewBase } from './src/desktop/legacy';
import { Xaml } from './winui';

declare const NSWinRT: any;

export { IceConnectionState, IceServer, IceGatheringState, Quality, SignalingState, WebRTCDataChannelMessageType, WebRTCDataChannelState, WebRTCIceCandidate, WebRTCOptions, WebRTCSdp, WebRTCSdpType, WebRTCState } from './common';
export * from './src/desktop';
export * from './src/web';
export { WebRTC, TNSRTCScaling } from './src/desktop/legacy';

export class WebRTCView extends WebRTCViewBase {
	private _grid: any;
	private _image: any;
	private _surface: any;
	private _surfaceWidth = 0;
	private _surfaceHeight = 0;

	createNativeView(): any {
		const { Controls } = Xaml;
		const grid = new Controls.Grid();
		const image = new Controls.Image();
		grid.Children.Append(image);
		this._grid = grid;
		this._image = image;
		this._surfaceWidth = this._surfaceHeight = 0;
		const ref = new WeakRef(this);
		this._renderer.setEventHandler((e) => {
			if (e.type === 'frame') ref.deref()?._present();
		});
		return grid;
	}

	disposeNativeView(): void {
		this._renderer.setEventHandler(null);
		this._renderer.detachSurfaceImageSource();
		this._grid = this._image = this._surface = null;
		super.disposeNativeView();
	}

	protected _applyScaling() {
		super._applyScaling();
		const image = this._image;
		if (!image) return;
		const { Stretch } = Xaml.Media;
		image.Stretch = this._scaling === TNSRTCScaling.FILL ? Stretch.UniformToFill : this._scaling === TNSRTCScaling.NONE ? Stretch.None : Stretch.Uniform;
	}

	private _present() {
		const renderer = this._renderer;
		const image = this._image;
		if (!image) {
			renderer.acknowledge();
			return;
		}
		const width = renderer.videoWidth;
		const height = renderer.videoHeight;
		if (!width || !height) {
			renderer.acknowledge();
			return;
		}
		if (width !== this._surfaceWidth || height !== this._surfaceHeight) {
			const surface = new Xaml.Media.Imaging.SurfaceImageSource(width, height, true);
			try {
				renderer.attachSurfaceImageSource(NSWinRT.interop.pointerKey(surface), width, height);
			} catch (e) {
				console.error('WebRTCView: cannot draw into the SurfaceImageSource', e);
				renderer.acknowledge();
				return;
			}
			image.Source = surface;
			this._surface = surface;
			this._surfaceWidth = width;
			this._surfaceHeight = height;
		}
		try {
			renderer.present();
		} catch (e) {
			console.error('WebRTCView: present failed', e);
		}
	}
}
