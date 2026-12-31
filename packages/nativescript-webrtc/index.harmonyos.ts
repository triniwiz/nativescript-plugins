import { WebRTCViewBase } from './desktop/legacy';

export { IceConnectionState, IceServer, IceGatheringState, Quality, SignalingState, WebRTCDataChannelMessageType, WebRTCDataChannelState, WebRTCIceCandidate, WebRTCOptions, WebRTCSdp, WebRTCSdpType, WebRTCState } from './common';
export * from './desktop';
export * from './web';
export { WebRTC, TNSRTCScaling } from './desktop/legacy';

export class WebRTCView extends WebRTCViewBase {
	createNativeView(): any {
		return (this._renderer as any).createNode();
	}

	disposeNativeView(): void {
		super.disposeNativeView();
		this._renderer.dispose();
	}
}
