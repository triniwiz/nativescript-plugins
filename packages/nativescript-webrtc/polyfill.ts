import './index';
import * as web from './src/web';

const SPEC_GLOBALS = [
	'RTCPeerConnection',
	'RTCSessionDescription',
	'RTCIceCandidate',
	'RTCDataChannel',
	'RTCDataChannelEvent',
	'RTCRtpSender',
	'RTCRtpReceiver',
	'RTCRtpTransceiver',
	'RTCTrackEvent',
	'RTCPeerConnectionIceEvent',
	'RTCPeerConnectionIceErrorEvent',
	'RTCStatsReport',
	'MediaStream',
	'MediaStreamTrack',
	'MediaStreamTrackEvent',
	'MediaDevices',
	'MediaDeviceInfo',
];

const IF_MISSING = ['Event', 'EventTarget', 'MessageEvent', 'DOMException'];

function define(target: any, name: string, value: any) {
	Object.defineProperty(target, name, { value, configurable: true, writable: true, enumerable: false });
}

// On iOS these names are the WebRTC framework's ObjC classes; the plugin keeps its own references to those.
for (const name of SPEC_GLOBALS) define(globalThis, name, web[name]);
for (const name of IF_MISSING) {
	if (typeof globalThis[name] !== 'function') define(globalThis, name, web[name]);
}

let navigator = (globalThis as any).navigator;
if (navigator == null) {
	navigator = {};
	define(globalThis, 'navigator', navigator);
}
Object.defineProperty(navigator, 'mediaDevices', { value: web.mediaDevices, configurable: true, enumerable: true });
