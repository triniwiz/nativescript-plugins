import { WebRTCViewBase } from './src/desktop/legacy';

declare const interop: any;

export { IceConnectionState, IceServer, IceGatheringState, Quality, SignalingState, WebRTCDataChannelMessageType, WebRTCDataChannelState, WebRTCIceCandidate, WebRTCOptions, WebRTCSdp, WebRTCSdpType, WebRTCState } from './common';
export * from './src/desktop';
export * from './src/web';
export { WebRTC, TNSRTCScaling } from './src/desktop/legacy';

export class WebRTCView extends WebRTCViewBase {
	createNativeView(): any {
		const widget = this._renderer.widget;
		return widget ? new interop.Pointer(widget) : null;
	}
}
