import { fromObject, View } from '@nativescript/core';
import { Native } from '../../native-module';
import type { NSCMediaStreamTrack } from '../../native-module';
import { Common, IceConnectionState, IceServer, IceGatheringState, Quality, SignalingState, WebRTCDataChannelMessageType, WebRTCDataChannelState, WebRTCIceCandidate, WebRTCOptions, WebRTCSdp, WebRTCSdpType } from '../../common';
import { TNSRTCConfiguration, TNSRTCDataChannel, TNSRTCIceCandidate, TNSRTCIceServer, TNSRTCMediaDevices, TNSRTCMediaStream, TNSRTCMediaStreamConstraints, TNSRTCMediaStreamTrack, TNSRTCPeerConnection, TNSRTCRtpSender, TNSRTCSessionDescription } from './webrtc';
import { resolveViewSource } from '../web/view-source';

const BASE64 = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';

export function bytesToBase64(bytes: Uint8Array): string {
	let out = '';
	for (let i = 0; i < bytes.length; i += 3) {
		const n = (bytes[i] << 16) | ((bytes[i + 1] ?? 0) << 8) | (bytes[i + 2] ?? 0);
		out += BASE64[(n >> 18) & 63] + BASE64[(n >> 12) & 63];
		out += i + 1 < bytes.length ? BASE64[(n >> 6) & 63] : '=';
		out += i + 2 < bytes.length ? BASE64[n & 63] : '=';
	}
	return out;
}

export function base64ToBytes(value: string): Uint8Array {
	const clean = value.replace(/[^A-Za-z0-9+/]/g, '');
	const out = new Uint8Array(Math.floor((clean.length * 3) / 4));
	let bits = 0;
	let buffer = 0;
	let o = 0;
	for (let i = 0; i < clean.length; i++) {
		buffer = (buffer << 6) | BASE64.indexOf(clean[i]);
		bits += 6;
		if (bits >= 8) {
			bits -= 8;
			out[o++] = (buffer >> bits) & 0xff;
		}
	}
	return out.subarray(0, o);
}

function qualityConstraints(quality: Quality) {
	switch (quality) {
		case Quality.MAX_480P:
			return { width: 640, height: 480 };
		case Quality.MAX_720P:
			return { width: 1280, height: 720 };
		case Quality.MAX_1080P:
			return { width: 1920, height: 1080 };
		case Quality.MAX_2160P:
		case Quality.HIGHEST:
			return { width: 3840, height: 2160 };
		default:
			return { width: 320, height: 240 };
	}
}

export class WebRTC extends Common {
	private _options: WebRTCOptions;
	private _configuration: TNSRTCConfiguration;
	private _connection: TNSRTCPeerConnection | null = null;
	private _channels = new Map<string, TNSRTCDataChannel>();
	private _localStreams: TNSRTCMediaStream[] = [];
	private _senders = new Map<string, TNSRTCRtpSender>();
	private _remoteAudio: TNSRTCMediaStreamTrack[] = [];
	private _speakerEnabled = true;

	constructor(options: WebRTCOptions = { enableAudio: true, enableVideo: true }) {
		super();
		this._options = options;
		const iceServers: IceServer[] = options.iceServers && options.iceServers.length ? options.iceServers : this.defaultServers.map((url) => ({ url }));
		this._configuration = new TNSRTCConfiguration({
			iceServers: iceServers.map((s) => new TNSRTCIceServer([s.url], s.username, s.password)) as any,
		});
	}

	/** No runtime prompt on desktop; Windows/Xbox use manifest capabilities. */
	static requestPermissions(explanation?: string): Promise<any> {
		return Promise.resolve(true);
	}

	static hasPermissions(): boolean {
		return true;
	}

	static init(): void {}

	private _notifyClient(eventName: string, data: any = {}) {
		this.notify({ eventName, object: fromObject({ client: this, ...data }) });
	}

	private _error(error: any) {
		this._notifyClient('webRTCClientDidReceiveError', { error: error?.message ?? String(error) });
	}

	connect(): void {
		if (this._connection) return;
		const pc = new TNSRTCPeerConnection(this._configuration);
		this._connection = pc;
		const ref = new WeakRef(this);
		pc.onIceCandidate((candidate) => {
			ref.deref()?._notifyClient('webRTCClientDidGenerateIceCandidate', {
				iceCandidate: <WebRTCIceCandidate>{ sdp: candidate.sdp, sdpMid: candidate.sdpMid, sdpMLineIndex: candidate.sdpMLineIndex, serverUrl: candidate.serverUrl } as any,
			});
		});
		pc.onNegotiationNeeded(() => ref.deref()?._notifyClient('webRTCClientOnRenegotiationNeeded'));
		pc.onIceConnectionStateChange(() => ref.deref()?._notifyClient('webRTCClientOnIceConnectionChange', { state: pc.iceConnectionState as IceConnectionState }));
		pc.onIceGatheringStateChange(() => ref.deref()?._notifyClient('webRTCClientOnIceGatheringChange', { state: pc.iceGatheringState as IceGatheringState }));
		pc.onSignalingStateChange(() => ref.deref()?._notifyClient('webRTCClientOnSignalingChange', { state: pc.signalingState as SignalingState }));
		pc.onTrack((event) => {
			const owner = ref.deref();
			if (!owner) return;
			const track = event.mediaTrack;
			if (track.kind === 'audio') {
				track.enabled = owner._speakerEnabled;
				owner._remoteAudio.push(track);
			} else {
				owner._notifyClient('webRTCClientDidReceiveRemoteVideoTrackStream', { remoteVideoTrack: track, stream: event.streams[0] ?? null });
			}
		});
		pc.onDataChannel((event) => ref.deref()?._addChannel(event.channel));
		for (const stream of this._localStreams) this._addStreamTracks(stream);
	}

	disconnect(): void {
		for (const stream of this._localStreams) {
			for (const track of stream.tracks) track.stop();
		}
		this._localStreams = [];
		this._senders.clear();
		this._channels.clear();
		this._remoteAudio = [];
		this._connection?.dispose();
		this._connection = null;
	}

	private _addChannel(channel: TNSRTCDataChannel) {
		const name = channel.label;
		this._channels.set(name, channel);
		const ref = new WeakRef(this);
		const state = (s: WebRTCDataChannelState) => () => ref.deref()?._notifyClient('webRTCClientDataChannelStateChanged', { name, state: s });
		channel.onOpen(state(WebRTCDataChannelState.OPEN));
		channel.onClosing(state(WebRTCDataChannelState.CLOSING));
		channel.onClose(() => {
			state(WebRTCDataChannelState.CLOSED)();
			ref.deref()?._channels.delete(name);
		});
		channel.onMessage((data) => {
			const binary = typeof data !== 'string';
			ref.deref()?._notifyClient('webRTCClientDataChannelMessageType', {
				name,
				message: binary ? bytesToBase64(new Uint8Array(data as ArrayBuffer)) : data,
				type: binary ? WebRTCDataChannelMessageType.BINARY : WebRTCDataChannelMessageType.TEXT,
			});
		});
	}

	dataChannelCreate(name: string) {
		if (!this._connection) this.connect();
		try {
			this._addChannel(this._connection.createDataChannel(name, {}));
		} catch (e) {
			this._error(e);
		}
	}

	/** BINARY `data` is base64, as on iOS/Android. */
	dataChannelSend(name: string, data: string, type: WebRTCDataChannelMessageType) {
		const channel = this._channels.get(name);
		if (!channel) return;
		try {
			channel.send(type === WebRTCDataChannelMessageType.BINARY ? base64ToBytes(data) : data);
		} catch (e) {
			this._error(e);
		}
	}

	dataChannelClose(name: string) {
		this._channels.get(name)?.close();
	}

	private _addStreamTracks(stream: TNSRTCMediaStream) {
		const pc = this._connection;
		if (!pc) return;
		for (const track of stream.tracks) {
			if (this._senders.has(track.id)) continue;
			try {
				this._senders.set(track.id, pc.addTrack(track, [stream.id]));
			} catch (e) {
				this._error(e);
			}
		}
	}

	addLocalStream(stream: TNSRTCMediaStream) {
		if (!(stream instanceof TNSRTCMediaStream)) return;
		if (!this._localStreams.includes(stream)) this._localStreams.push(stream);
		this._addStreamTracks(stream);
	}

	makeOffer() {
		if (!this._connection) this.connect();
		const pc = this._connection;
		pc.createOffer({})
			.then((offer) => pc.setLocalDescription(offer).then(() => offer))
			.then((offer) => this._notifyClient('webRTCClientStartCallWithSdp', { sdp: offer.sdp, type: WebRTCSdpType.OFFER }))
			.catch((e) => this._error(e));
	}

	createAnswerForOfferReceived(sdp: WebRTCSdp) {
		if (!this._connection) this.connect();
		const pc = this._connection;
		pc.setRemoteDescription(new TNSRTCSessionDescription('offer', sdp.sdp))
			.then(() => pc.createAnswer({}))
			.then((answer) => pc.setLocalDescription(answer).then(() => answer))
			.then((answer) => this._notifyClient('webRTCClientStartCallWithSdp', { sdp: answer.sdp, type: WebRTCSdpType.ANSWER }))
			.catch((e) => this._error(e));
	}

	handleAnswerReceived(answer: WebRTCSdp) {
		if (!this._connection) return;
		const type = answer.type === WebRTCSdpType.PRANSWER ? 'pranswer' : 'answer';
		this._connection.setRemoteDescription(new TNSRTCSessionDescription(type, answer.sdp)).catch((e) => this._error(e));
	}

	addIceCandidate(iceCandidate: WebRTCIceCandidate) {
		if (!this._connection) return;
		this._connection.addIceCandidate(new TNSRTCIceCandidate(iceCandidate.sdp, iceCandidate.sdpMid, iceCandidate.sdpMLineIndex)).catch((e) => this._error(e));
	}

	private _localTrack(trackId: string): TNSRTCMediaStreamTrack | undefined {
		for (const stream of this._localStreams) {
			const track = stream.tracks.find((t) => t.id === trackId);
			if (track) return track;
		}
		return undefined;
	}

	enableTrack(trackId: string, enable: boolean) {
		const track = this._localTrack(trackId);
		if (track) track.enabled = enable;
	}

	micEnabled(enabled: boolean) {
		for (const stream of this._localStreams) {
			for (const track of stream.audioTracks) track.enabled = enabled;
		}
	}

	toggleMic(): void {
		const tracks = this._localStreams.flatMap((s) => s.audioTracks);
		const enabled = !tracks.some((t) => t.enabled);
		for (const track of tracks) track.enabled = enabled;
	}

	speakerEnabled(enabled: boolean) {
		this._speakerEnabled = enabled;
		for (const track of this._remoteAudio) track.enabled = enabled;
	}

	switchCamera(trackId: string) {
		const stream = this._localStreams.find((s) => s.tracks.some((t) => t.id === trackId));
		const old = stream?.videoTracks.find((t) => t.id === trackId);
		if (!stream || !old) {
			this._notifyClient('webRTCClientOnCameraSwitchError', { message: `No local video track ${trackId}` });
			return;
		}
		TNSRTCMediaDevices.enumerateDevices()
			.then((devices) => {
				const cameras = devices.filter((d) => d.kind === 'videoinput');
				if (cameras.length < 2) throw new Error('No other camera');
				const index = cameras.findIndex((c) => c.deviceId === old.settings.deviceId);
				const next = cameras[(index + 1) % cameras.length];
				const settings = old.settings;
				return TNSRTCMediaDevices.getUserMedia(new TNSRTCMediaStreamConstraints(false, { deviceId: next.deviceId, width: settings.width, height: settings.height, frameRate: settings.frameRate }));
			})
			.then((replacement) => {
				const track = replacement.videoTracks[0];
				const sender = this._senders.get(old.id);
				if (sender) {
					sender.replaceTrack(track);
					this._senders.delete(old.id);
					this._senders.set(track.id, sender);
				}
				stream.removeTrack(old);
				stream.addTrack(track);
				old.stop();
				this._notifyClient('webRTCClientOnCameraSwitchDone', { done: true });
			})
			.catch((e) => this._notifyClient('webRTCClientOnCameraSwitchError', { message: e?.message ?? String(e) }));
	}

	getUserMedia(quality?: Quality): Promise<any> {
		const video = this._options.enableVideo !== false ? qualityConstraints(quality) : false;
		const audio = this._options.enableAudio !== false;
		return TNSRTCMediaDevices.getUserMedia(new TNSRTCMediaStreamConstraints(audio, video));
	}
}

export enum TNSRTCScaling {
	FIT = 'fit',
	FILL = 'fill',
	NONE = 'none',
}

export abstract class WebRTCViewBase extends View {
	protected _renderer = new Native.NSCVideoRenderer();
	private _track: NSCMediaStreamTrack | null = null;
	private _stream: any;
	protected _scaling: TNSRTCScaling = TNSRTCScaling.FIT;

	protected get _objectFit(): 'contain' | 'cover' | 'fill' {
		return this._scaling === TNSRTCScaling.FILL ? 'cover' : 'contain';
	}

	protected _applyScaling() {
		this._renderer.objectFit = this._objectFit;
	}

	initNativeView(): void {
		super.initNativeView();
		this._applyScaling();
		this._renderer.setTrack(this._track);
	}

	disposeNativeView(): void {
		this._renderer.setTrack(null);
		super.disposeNativeView();
	}

	set mirror(mirror: boolean) {
		this._renderer.mirror = typeof mirror === 'string' ? mirror !== '' && mirror !== 'false' && mirror !== '0' : !!mirror;
	}

	get mirror(): boolean {
		return this._renderer.mirror;
	}

	set scaling(scaling: TNSRTCScaling) {
		this._scaling = scaling;
		this._applyScaling();
	}

	get scaling(): TNSRTCScaling {
		return this._scaling;
	}

	private _setTrack(track: NSCMediaStreamTrack | null) {
		this._track = track && track.kind === 'video' ? track : null;
		if (this.nativeViewProtected) {
			this._renderer.setTrack(this._track);
		}
	}

	set videoTrack(track: any) {
		this.srcObject = track;
	}

	set stream(stream: any) {
		this._stream = stream;
		this.srcObject = stream;
	}

	get stream() {
		return this._stream;
	}

	private _srcObject: any = null;

	get srcObject(): any {
		return this._srcObject;
	}

	set srcObject(value: any) {
		this._srcObject = value ?? null;
		value = resolveViewSource(this, value, () => (this.srcObject = this._srcObject));
		if (value instanceof TNSRTCMediaStream) {
			this._setTrack(value.instance.getVideoTracks()[0] ?? null);
		} else if (value instanceof TNSRTCMediaStreamTrack) {
			this._setTrack(value.instance);
		} else if (value instanceof Native.NSCMediaStream) {
			this._setTrack(value.getVideoTracks()[0] ?? null);
		} else if (value instanceof Native.NSCMediaStreamTrack) {
			this._setTrack(value);
		} else {
			this._setTrack(null);
		}
	}

	get videoWidth(): number {
		return this._renderer.videoWidth;
	}

	get videoHeight(): number {
		return this._renderer.videoHeight;
	}
}
