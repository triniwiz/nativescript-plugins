import { host, load, withHandle } from 'ns:arkts';
import type { NativeConfiguration, NativeDataChannelInit, NativeEventHandler, NativeIceCandidate, NativeMediaDeviceInfo, NativeMediaStreamConstraints, NativeModule, NativeOfferOptions, NativeRtpCapabilities, NativeRtpCodecCapability, NativeRtpParameters, NativeSessionDescription, NativeTrackSettings } from './native-module';

const { default: webrtc, VideoRenderController } = load('@ohos/webrtc');
const { typeNode } = load('@ohos.arkui.node');
const { stringify } = load('@ohos.util.json');

declare const interop: any;
declare const NativeWindowOperation: any;
declare function OH_NativeWindow_CreateNativeWindowFromSurfaceId(surface: bigint, window: any): number;
declare function OH_NativeWindow_NativeWindowHandleOpt(window: any, operation: number, ...values: any[]): number;
declare function OH_NativeWindow_DestroyNativeWindow(window: any): void;
declare function OH_ArkUI_GetNodeHandleFromNapiValue(env: any, value: any, handle: any): number;

const SURFACE = 0;
const FITS = { fill: 0, cover: 1, contain: 2 };

type Fit = keyof typeof FITS;

type Emit = (type: string, details?: Record<string, any>) => void;

function emitter(owner: { _handler: NativeEventHandler }): Emit {
	return (type, details) => owner._handler?.({ type, ...details });
}

function wrap<T>(value: any, Type: new (native: any) => T): T | null {
	return value ? new Type(value) : null;
}

function list<T>(values: any, Type: new (native: any) => T): T[] {
	return Array.from(values ?? [], (value) => new Type(value));
}

function description(value: any): NativeSessionDescription | null {
	return value ? { type: value.type, sdp: value.sdp } : null;
}

function capabilities(value: any): NativeRtpCapabilities | null {
	return value ? { codecs: value.codecs, headerExtensions: value.headerExtensions } : null;
}

function parameters(value: any): NativeRtpParameters {
	return { codecs: value.codecs, encodings: value.encodings, rtcpCname: value.rtcp?.cname ?? '', rtcpReducedSize: !!value.rtcp?.reducedSize };
}

async function statsOf(owner: any): Promise<string> {
	const { stats } = await owner.getStats();
	const entries: any[] = [];
	stats.forEach((entry: any) => {
		const copy = JSON.parse(stringify(entry));
		copy.timestamp *= 1000;
		entries.push(copy);
	});
	return JSON.stringify(entries);
}

class MediaStreamTrack {
	_handler: NativeEventHandler = null;

	constructor(
		readonly native: any,
		readonly remote = false,
		private _settings: NativeTrackSettings = {},
		readonly label = '',
	) {}

	setEventHandler(handler: NativeEventHandler) {
		this._handler = handler;
	}

	get id(): string {
		return this.native.id;
	}

	get kind(): 'audio' | 'video' {
		return this.native.kind;
	}

	get enabled(): boolean {
		return this.native.enabled;
	}

	set enabled(value: boolean) {
		this.native.enabled = value;
	}

	get muted(): boolean {
		return false;
	}

	get readyState(): 'live' | 'ended' {
		return this.native.readyState;
	}

	getSettings(): NativeTrackSettings {
		return this._settings;
	}

	setVolume(value: number) {
		this.native.getSource()?.setVolume?.(value);
	}

	stop() {
		this.native.stop();
	}
}

const streams = new Map<string, WeakRef<any>>();

function nativeStreams(ids: string[] = []): any[] {
	return ids.map((id) => {
		const known = streams.get(id)?.deref();
		if (known) return known;
		const stream = new webrtc.MediaStream();
		streams.set(id, new WeakRef(stream));
		return stream;
	});
}

class MediaStream {
	readonly native: any;
	private _tracks: MediaStreamTrack[];

	constructor(source: MediaStreamTrack[] | { stream: any; tracks: MediaStreamTrack[] } = []) {
		if (Array.isArray(source)) {
			this._tracks = [...source];
			this.native = new webrtc.MediaStream(source.map((track) => track.native));
		} else {
			this._tracks = source.tracks;
			this.native = source.stream;
		}
		streams.set(this.native.id, new WeakRef(this.native));
	}

	get id(): string {
		return this.native.id;
	}

	get active(): boolean {
		return this._tracks.some((track) => track.readyState === 'live');
	}

	getTracks() {
		return [...this._tracks];
	}

	getAudioTracks() {
		return this._tracks.filter((track) => track.kind === 'audio');
	}

	getVideoTracks() {
		return this._tracks.filter((track) => track.kind === 'video');
	}

	getTrackById(id: string) {
		return this._tracks.find((track) => track.id === id) ?? null;
	}

	addTrack(track: MediaStreamTrack) {
		if (this.getTrackById(track.id)) return;
		this._tracks.push(track);
		this.native.addTrack(track.native);
	}

	removeTrack(track: MediaStreamTrack) {
		const index = this._tracks.findIndex((other) => other.id === track.id);
		if (index < 0) return;
		this._tracks.splice(index, 1);
		this.native.removeTrack(track.native);
	}
}

class RTCDataChannel {
	_handler: NativeEventHandler = null;

	constructor(readonly native: any) {
		const emit = emitter(this);
		native.binaryType = 'arraybuffer';
		native.onopen = () => emit('open');
		native.onclosing = () => emit('closing');
		native.onclose = () => emit('close');
		native.onbufferedamountlow = () => emit('bufferedamountlow');
		native.onmessage = (event: any) => emit('message', { data: event.data });
	}

	setEventHandler(handler: NativeEventHandler) {
		this._handler = handler;
	}

	get label(): string {
		return this.native.label;
	}

	get id(): number | null {
		return this.native.id ?? null;
	}

	get readyState() {
		return this.native.readyState;
	}

	get bufferedAmount(): number {
		return this.native.bufferedAmount;
	}

	get bufferedAmountLowThreshold(): number {
		return this.native.bufferedAmountLowThreshold;
	}

	set bufferedAmountLowThreshold(value: number) {
		this.native.bufferedAmountLowThreshold = value;
	}

	send(data: string | Uint8Array) {
		if (typeof data === 'string') this.native.send(data);
		else this.native.send(data.byteLength === data.buffer.byteLength ? data.buffer : data.slice().buffer);
	}

	close() {
		this.native.close();
	}
}

class RTCRtpSender {
	constructor(readonly native: any) {}

	static getCapabilities(kind: string) {
		return capabilities(webrtc.RTCRtpSender.getCapabilities(kind));
	}

	get track() {
		return wrap(this.native.track, MediaStreamTrack);
	}

	replaceTrack(track: MediaStreamTrack | null) {
		this.native.replaceTrack(track?.native ?? null);
	}

	getParameters() {
		return parameters(this.native.getParameters());
	}

	setParameters(value: NativeRtpParameters) {
		const current = this.native.getParameters();
		current.encodings = current.encodings.map((encoding: any, i: number) => ({ ...encoding, ...value.encodings[i] }));
		this.native.setParameters(current);
	}

	getStats() {
		return statsOf(this.native);
	}
}

class RTCRtpReceiver {
	constructor(
		readonly native: any,
		private _streams: MediaStream[] = [],
	) {}

	static getCapabilities(kind: string) {
		return capabilities(webrtc.RTCRtpReceiver.getCapabilities(kind));
	}

	get track() {
		return new MediaStreamTrack(this.native.track, true);
	}

	get streamIds() {
		return this._streams.map((stream) => stream.id);
	}

	getStreams() {
		return this._streams;
	}

	getParameters() {
		return parameters(this.native.getParameters());
	}

	getStats() {
		return statsOf(this.native);
	}
}

class RTCRtpTransceiver {
	constructor(readonly native: any) {}

	get mid(): string | null {
		return this.native.mid ?? null;
	}

	get direction(): string {
		return this.native.direction;
	}

	get currentDirection(): string | null {
		return this.native.currentDirection ?? null;
	}

	get stopped(): boolean {
		return this.native.direction === 'stopped';
	}

	get sender() {
		return new RTCRtpSender(this.native.sender);
	}

	get receiver() {
		return new RTCRtpReceiver(this.native.receiver);
	}

	stop() {
		this.native.stop();
	}

	setCodecPreferences(codecs: NativeRtpCodecCapability[]) {
		this.native.setCodecPreferences(codecs);
	}
}

const STATE_EVENTS = ['connectionstatechange', 'iceconnectionstatechange', 'icegatheringstatechange', 'signalingstatechange', 'negotiationneeded'];

class RTCPeerConnection {
	_handler: NativeEventHandler = null;
	readonly native: any;

	constructor(configuration: NativeConfiguration = {}) {
		const native = (this.native = new webrtc.RTCPeerConnection(nativeConfiguration(configuration)));
		const emit = emitter(this);
		for (const type of STATE_EVENTS) {
			native[`on${type}`] = () => emit(type);
		}
		native.onicecandidate = ({ candidate }: any) => {
			emit('icecandidate', candidate?.candidate ? { candidate: candidate.candidate, sdpMid: candidate.sdpMid, sdpMLineIndex: candidate.sdpMLineIndex } : { candidate: null });
		};
		native.onicecandidateerror = ({ address, port, url, errorCode, errorText }: any) => emit('icecandidateerror', { address, port, url, errorCode, errorText });
		native.ondatachannel = ({ channel }: any) => emit('datachannel', { channel: new RTCDataChannel(channel) });
		native.ontrack = (event: any) => {
			const track = new MediaStreamTrack(event.track, true);
			const received = Array.from(event.streams ?? [], (stream: any) => new MediaStream({ stream, tracks: Array.from(stream.getTracks(), (other: any) => new MediaStreamTrack(other, true)) }));
			emit('track', { track, streams: received, receiver: new RTCRtpReceiver(event.receiver, received), transceiver: new RTCRtpTransceiver(event.transceiver) });
		};
	}

	setEventHandler(handler: NativeEventHandler) {
		this._handler = handler;
	}

	setConfiguration(configuration: NativeConfiguration) {
		this.native.setConfiguration(nativeConfiguration(configuration));
	}

	async createOffer({ iceRestart, offerToReceiveAudio, offerToReceiveVideo }: NativeOfferOptions = {}) {
		for (const [kind, wanted] of [
			['audio', offerToReceiveAudio],
			['video', offerToReceiveVideo],
		] as const) {
			if (wanted && !this.getTransceivers().some(({ receiver }) => receiver.track.kind === kind)) {
				this.native.addTransceiver(kind, { direction: 'recvonly' });
			}
		}
		return description(await this.native.createOffer({ iceRestart: !!iceRestart }))!;
	}

	async createAnswer() {
		return description(await this.native.createAnswer())!;
	}

	async setLocalDescription(value: NativeSessionDescription) {
		await this.native.setLocalDescription({ type: value.type, sdp: value.sdp });
	}

	async setRemoteDescription(value: NativeSessionDescription) {
		await this.native.setRemoteDescription({ type: value.type, sdp: value.sdp });
	}

	async addIceCandidate({ candidate, sdpMid, sdpMLineIndex }: NativeIceCandidate) {
		await this.native.addIceCandidate({ candidate, sdpMid: sdpMid ?? undefined, sdpMLineIndex: sdpMLineIndex ?? undefined });
	}

	get localDescription() {
		return description(this.native.localDescription);
	}

	get remoteDescription() {
		return description(this.native.remoteDescription);
	}

	get connectionState(): string {
		return this.native.connectionState;
	}

	get iceConnectionState(): string {
		return this.native.iceConnectionState;
	}

	get iceGatheringState(): string {
		return this.native.iceGatheringState;
	}

	get signalingState(): string {
		return this.native.signalingState;
	}

	createDataChannel(label: string, init: NativeDataChannelInit = {}) {
		const given = Object.fromEntries(Object.entries(init).filter(([, value]) => value != null));
		return new RTCDataChannel(this.native.createDataChannel(label, given));
	}

	addTrack(track: MediaStreamTrack, streamIds?: string[]) {
		return new RTCRtpSender(this.native.addTrack(track.native, ...nativeStreams(streamIds)));
	}

	removeTrack(sender: RTCRtpSender) {
		this.native.removeTrack(sender.native);
	}

	addTransceiver(trackOrKind: MediaStreamTrack | 'audio' | 'video', { direction = 'sendrecv', streamIds }: { direction?: string; streamIds?: string[] } = {}) {
		const target = typeof trackOrKind === 'string' ? trackOrKind : trackOrKind.native;
		return new RTCRtpTransceiver(this.native.addTransceiver(target, { direction, streams: nativeStreams(streamIds) }));
	}

	getSenders() {
		return list(this.native.getSenders(), RTCRtpSender);
	}

	getReceivers() {
		return list(this.native.getReceivers(), RTCRtpReceiver);
	}

	getTransceivers() {
		return list(this.native.getTransceivers(), RTCRtpTransceiver);
	}

	getStats() {
		return statsOf(this.native);
	}

	restartIce() {
		this.native.restartIce();
	}

	close() {
		this.native.close();
	}
}

function nativeConfiguration({ iceServers, iceTransportPolicy }: NativeConfiguration) {
	return { iceServers: iceServers ?? [], iceTransportPolicy: iceTransportPolicy ?? 'all' };
}

let devices: any;
const mediaDevices = () => (devices ??= new webrtc.MediaDevices());

async function capture(start: Promise<any>, constraints?: NativeMediaStreamConstraints): Promise<MediaStream> {
	const stream = await start;
	const settings = (kind: string) => {
		const given = kind === 'video' ? constraints?.video : constraints?.audio;
		return given && typeof given === 'object' ? { ...given } : {};
	};
	const tracks = Array.from(stream.getTracks(), (track: any) => new MediaStreamTrack(track, false, settings(track.kind)));
	return new MediaStream({ stream, tracks });
}

class MediaDevices {
	static async enumerateDevices(): Promise<NativeMediaDeviceInfo[]> {
		const found = await mediaDevices().enumerateDevices();
		return Array.from(found, ({ deviceId, groupId, kind, label }: any) => ({ deviceId, groupId, kind, label }));
	}

	static getUserMedia(constraints: NativeMediaStreamConstraints) {
		return capture(mediaDevices().getUserMedia(constraints), constraints);
	}

	static getDisplayMedia(constraints: NativeMediaStreamConstraints = { video: true }) {
		return capture(mediaDevices().getDisplayMedia(constraints), constraints);
	}
}

const renderers = new Set<object>();

function setBufferSize(surface: string, width: number, height: number) {
	const window = new interop.Reference(interop.types.pointer, null);
	if (OH_NativeWindow_CreateNativeWindowFromSurfaceId(BigInt(surface), window) !== 0) return;
	OH_NativeWindow_NativeWindowHandleOpt(window.value, NativeWindowOperation.SET_BUFFER_GEOMETRY, Math.round(width), Math.round(height));
	OH_NativeWindow_DestroyNativeWindow(window.value);
}

class VideoRenderer {
	private _handler: NativeEventHandler = null;
	private _controller = new VideoRenderController();
	private _node: any = null;
	private _mirror = false;
	private _fit: Fit = 'contain';
	videoWidth = 0;
	videoHeight = 0;

	constructor() {
		const owner = new WeakRef(this);
		this._controller.onFrameSizeChanged = (width: number, height: number) => owner.deref()?._resized(width, height);
		const { onSurfaceCreated, onSurfaceChanged, onSurfaceDestroyed } = this._controller;
		let ready = false;
		this._controller.onSurfaceCreated = () => {
			ready = false;
		};
		this._controller.onSurfaceChanged = (id: string, rect: any) => {
			const controller = owner.deref()?._controller;
			if (!controller || !(rect.surfaceWidth > 0 && rect.surfaceHeight > 0)) return;
			if (!ready) {
				setBufferSize(id, rect.surfaceWidth, rect.surfaceHeight);
				onSurfaceCreated.call(controller, id);
			}
			ready = true;
			onSurfaceChanged.call(controller, id, rect);
		};
		this._controller.onSurfaceDestroyed = (id: string) => {
			const controller = owner.deref()?._controller;
			if (controller && ready) onSurfaceDestroyed.call(controller, id);
			ready = false;
		};
		this.objectFit = this._fit;
	}

	private _resized(width: number, height: number) {
		this.videoWidth = width;
		this.videoHeight = height;
		this._handler?.({ type: 'resize' });
	}

	createNode(): any {
		this._node ??= typeNode.createNode(host.uiContext, 'XComponent', { type: SURFACE, controller: this._controller });
		renderers.add(this);
		const handle = new interop.Reference((interop.types as any).pointer, null);
		withHandle(this._node, (env, value) => OH_ArkUI_GetNodeHandleFromNapiValue(env, value, handle));
		return handle.value;
	}

	setEventHandler(handler: NativeEventHandler) {
		this._handler = handler;
	}

	setTrack(track: MediaStreamTrack | null) {
		this.videoWidth = this.videoHeight = 0;
		this._controller.setVideoTrack(track?.native ?? null);
	}

	get mirror(): boolean {
		return this._mirror;
	}

	set mirror(value: boolean) {
		this._mirror = value;
		this._controller.setMirror(value);
	}

	get objectFit(): Fit {
		return this._fit;
	}

	set objectFit(value: Fit) {
		this._fit = value;
		this._controller.setScalingMode(FITS[value]);
	}

	dispose() {
		this._controller.setVideoTrack(null);
		this._node?.dispose();
		this._node = null;
		renderers.delete(this);
	}
}

export const Native = {
	version: () => webrtc.version ?? '',
	NSCMediaStreamTrack: MediaStreamTrack,
	NSCMediaStream: MediaStream,
	NSCRTCDataChannel: RTCDataChannel,
	NSCRTCRtpSender: RTCRtpSender,
	NSCRTCRtpReceiver: RTCRtpReceiver,
	NSCRTCRtpTransceiver: RTCRtpTransceiver,
	NSCRTCPeerConnection: RTCPeerConnection,
	NSCMediaDevices: MediaDevices,
	NSCVideoRenderer: VideoRenderer,
} as unknown as NativeModule;
