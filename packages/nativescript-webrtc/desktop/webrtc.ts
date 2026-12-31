import type { TNSRTCIceCandidateErrorEvent } from '../core/TNSRTCIceCandidateErrorEvent';
import { Native } from '../native-module';
import type { NSCMediaStream, NSCMediaStreamTrack, NSCRTCDataChannel, NSCRTCPeerConnection, NSCRTCRtpReceiver, NSCRTCRtpSender, NSCRTCRtpTransceiver, NativeConfiguration, NativeIceServer, NativeMediaStreamConstraints, NativeRtpCodecCapability, NativeRtpParameters, NativeSessionDescription, NativeTrackConstraints, NativeTrackSettings } from '../native-module';
import { TNSRTCConfigurationBase } from '../base/TNSRTCConfigurationBase';
import { TNSRTCDataChannelBase } from '../base/TNSRTCDataChannelBase';
import { TNSRTCDataChannelEventBase } from '../base/TNSRTCDataChannelEventBase';
import { TNSRTCDTMFSenderBase } from '../base/TNSRTCDTMFSenderBase';
import { TNSRTCIceCandidateBase } from '../base/TNSRTCIceCandidateBase';
import { TNSRTCIceServerBase } from '../base/TNSRTCIceServerBase';
import { TNSRTCMediaStreamBase } from '../base/TNSRTCMediaStreamBase';
import { TNSRTCMediaStreamConstraintsBase } from '../base/TNSRTCMediaStreamConstraintsBase';
import { TNSRTCMediaStreamTrackBase } from '../base/TNSRTCMediaStreamTrackBase';
import { TNSRTCRtpParametersBase } from '../base/TNSRTCRtpParametersBase';
import { TNSRTCRtpReceiverBase } from '../base/TNSRTCRtpReceiverBase';
import { TNSRTCRtpSenderBase } from '../base/TNSRTCRtpSenderBase';
import { TNSRTCRtpTransceiverBase } from '../base/TNSRTCRtpTransceiverBase';
import { TNSRTCTrackEventBase } from '../base/TNSRTCTrackEventBase';
import { TNSMediaDevicesInfo } from '../core/TNSMediaDevicesInfo';
import { requestCaptureAccess } from './capture-access';
import type { TNSMediaTrackConstraints } from '../core/TNSMediaTrackConstraints';
import type { TNSRTCConfigurationOptions } from '../core/TNSRTCConfigurationOptions';
import type { TNSRTCDataChannelInit } from '../core/TNSRTCDataChannelInit';
import { TNSRTCIceTransportPolicy } from '../core/TNSRTCIceTransportPolicy';
import type { TNSRTCMediaConstraints } from '../core/TNSRTCMediaConstraints';
import { TNSRTCPeerConnectionState } from '../core/TNSRTCPeerConnectionState';
import { TNSRTCRtpTransceiverDirection } from '../core/TNSRTCRtpTransceiverDirection';

const DEFAULT_ICE_SERVERS = ['stun:stun.l.google.com:19302', 'stun:stun1.l.google.com:19302', 'stun:stun2.l.google.com:19302', 'stun:stun3.l.google.com:19302', 'stun:stun4.l.google.com:19302'];

export function setZeroPlayoutDelay(enabled: boolean): boolean {
	return Native.setZeroPlayoutDelay?.(enabled) ?? false;
}

/** Native errors read `NotFoundError: ...`; the prefix becomes `error.name`. */
export function toDomError(error: any): Error {
	if (error instanceof Error) {
		const match = /^([A-Za-z]+Error): (.*)$/s.exec(error.message);
		if (match) {
			const e = new Error(match[2]);
			e.name = match[1];
			return e;
		}
		return error;
	}
	return new Error(String(error));
}

function notSupported(message: string): Error {
	const error = new Error(message);
	error.name = 'NotSupportedError';
	return error;
}

// The shipped binaries may predate a native method; each is feature-detected.
function getStats(owner: { getStats?(): Promise<string> }): Promise<Array<Record<string, any>>> {
	if (typeof owner.getStats !== 'function') return Promise.resolve([]);
	return wrapPromise(() => owner.getStats()).then(parseStats);
}

function parseStats(json: string): Array<Record<string, any>> {
	if (!json) return [];
	const entries = JSON.parse(json);
	for (let i = 0; i < entries.length; i++) entries[i].timestamp /= 1000;
	return entries;
}

function getCapabilities(owner: { getCapabilities?(kind: string): TNSRTCRtpCapabilities | null }, kind: string): TNSRTCRtpCapabilities | null {
	if ((kind !== 'audio' && kind !== 'video') || typeof owner.getCapabilities !== 'function') return null;
	return owner.getCapabilities(kind);
}

export interface TNSRTCRtpCodecCapability {
	mimeType: string;
	clockRate: number;
	channels?: number;
	sdpFmtpLine?: string;
}

export interface TNSRTCRtpHeaderExtensionCapability {
	uri: string;
}

export interface TNSRTCRtpCapabilities {
	codecs: TNSRTCRtpCodecCapability[];
	headerExtensions: TNSRTCRtpHeaderExtensionCapability[];
}

function wrapPromise<T>(call: () => Promise<T>): Promise<T> {
	let promise: Promise<T>;
	try {
		promise = call();
	} catch (e) {
		return Promise.reject(toDomError(e));
	}
	return promise.catch((e) => {
		throw toDomError(e);
	});
}

export enum TNSRTCSdpType {
	ANSWER = 'answer',
	OFFER = 'offer',
	PRANSWER = 'pranswer',
	ROLLBACK = 'rollback',
}

export class TNSRTCIceServer extends TNSRTCIceServerBase {
	urls: Array<String>;
	username: string;
	credential: string;

	constructor(urls: Array<string> | string, username?: string, credential?: string) {
		const list = Array.isArray(urls) ? urls : [urls];
		super(list, username, credential);
		this.urls = list;
		this.username = username;
		this.credential = credential;
	}

	toWebRtc(): NativeIceServer {
		const server: NativeIceServer = { urls: this.urls.map(String) };
		if (this.username != null) server.username = this.username;
		if (this.credential != null) server.credential = this.credential;
		return server;
	}

	get iceServer(): NativeIceServer {
		return this.toWebRtc();
	}

	get credentialType(): any {
		return 'password';
	}

	get instance() {
		return this.toWebRtc();
	}

	get android() {
		return null;
	}

	get ios() {
		return null;
	}
}

export class TNSRTCConfiguration extends TNSRTCConfigurationBase {
	_configuration: NativeConfiguration;
	private _iceServers: TNSRTCIceServer[];

	constructor(options: TNSRTCConfigurationOptions = {}) {
		super(options);
		const servers = (options.iceServers as any[]) ?? [];
		this._iceServers = servers.length ? servers.map((s: any) => (s instanceof TNSRTCIceServer ? s : new TNSRTCIceServer(s.urls ?? s.url, s.username, s.credential))) : DEFAULT_ICE_SERVERS.map((url) => new TNSRTCIceServer([url]));
		this._configuration = {
			iceServers: this._iceServers.map((s) => s.toWebRtc()),
			// libwebrtc has no "public" policy.
			iceTransportPolicy: options.iceTransportPolicy === TNSRTCIceTransportPolicy.RELAY ? 'relay' : 'all',
		};
	}

	get iceServers(): TNSRTCIceServer[] {
		return this._iceServers;
	}

	get instance() {
		return this._configuration;
	}

	get android() {
		return null;
	}

	get ios() {
		return null;
	}
}

export class TNSRTCSessionDescription {
	private _sessionDescription: NativeSessionDescription;

	constructor(...args: any[]) {
		if (args.length === 1 && args[0] && typeof args[0] === 'object') {
			this._sessionDescription = { type: args[0].type, sdp: args[0].sdp };
		} else {
			this._sessionDescription = { type: args[0], sdp: args[1] };
		}
	}

	static fromNative(sdp: NativeSessionDescription) {
		return sdp ? new TNSRTCSessionDescription(sdp) : null;
	}

	get type(): TNSRTCSdpType {
		return this._sessionDescription.type as TNSRTCSdpType;
	}

	get sdp(): string {
		return this._sessionDescription.sdp;
	}

	toJSON(): string {
		return JSON.stringify(this._sessionDescription);
	}

	get instance() {
		return this._sessionDescription;
	}

	get android() {
		return null;
	}

	get ios() {
		return null;
	}
}

export class TNSRTCIceCandidate extends TNSRTCIceCandidateBase {
	_iceCandidate: { candidate: string; sdpMid: string | null; sdpMLineIndex: number };

	/** `sdp` is the `candidate:...` line. */
	constructor(sdp: string, sdpMid: string | null, sdpMLineIndex: number) {
		super(sdp, sdpMid, sdpMLineIndex);
		this._iceCandidate = { candidate: sdp, sdpMid, sdpMLineIndex };
	}

	static fromNative(candidate: any) {
		return new TNSRTCIceCandidate(candidate.candidate ?? candidate.sdp, candidate.sdpMid ?? null, candidate.sdpMLineIndex ?? 0);
	}

	get candidate(): string {
		return this._iceCandidate.candidate;
	}

	get sdp(): string {
		return this._iceCandidate.candidate;
	}

	get sdpMid(): string | null {
		return this._iceCandidate.sdpMid;
	}

	get sdpMLineIndex(): number {
		return this._iceCandidate.sdpMLineIndex;
	}

	get usernameFragment(): string {
		const match = / ufrag (\S+)/.exec(this._iceCandidate.candidate ?? '');
		return match ? match[1] : null;
	}

	get serverUrl(): string {
		return null;
	}

	get instance() {
		return this._iceCandidate;
	}

	get android() {
		return null;
	}

	get ios() {
		return null;
	}
}

export class TNSRTCMediaTrackSettings {
	private _mediaTrackSettings: NativeTrackSettings;

	protected constructor(settings: NativeTrackSettings) {
		this._mediaTrackSettings = settings ?? {};
	}

	static fromNative(settings: NativeTrackSettings) {
		return new TNSRTCMediaTrackSettings(settings);
	}

	get width(): number {
		return this._mediaTrackSettings.width ?? 0;
	}

	get height(): number {
		return this._mediaTrackSettings.height ?? 0;
	}

	get frameRate(): number {
		return this._mediaTrackSettings.frameRate ?? 0;
	}

	get aspectRatio(): number {
		return this._mediaTrackSettings.aspectRatio ?? 0;
	}

	get facingMode(): string {
		return this._mediaTrackSettings.facingMode ?? null;
	}

	get deviceId(): string {
		return this._mediaTrackSettings.deviceId ?? null;
	}

	get groupId(): string {
		return this._mediaTrackSettings.groupId ?? null;
	}

	get displaySurface(): string {
		return this._mediaTrackSettings.displaySurface ?? null;
	}
}

export class TNSRTCMediaStreamTrack extends TNSRTCMediaStreamTrackBase {
	private _mediaStreamTrack: NSCMediaStreamTrack;
	private _onEnded: () => void;

	constructor(mediaStreamTrack: NSCMediaStreamTrack) {
		super(mediaStreamTrack);
		this._mediaStreamTrack = mediaStreamTrack;
	}

	static fromNative(mediaStreamTrack: NSCMediaStreamTrack): TNSRTCMediaStreamTrack {
		if (!mediaStreamTrack) return null;
		return mediaStreamTrack.kind === 'video' ? TNSRTCVideoTrack.fromNative(mediaStreamTrack) : TNSRTCAudioTrack.fromNative(mediaStreamTrack);
	}

	get id(): string {
		return this._mediaStreamTrack.id;
	}

	get enabled(): boolean {
		return this._mediaStreamTrack.enabled;
	}

	set enabled(enabled: boolean) {
		this._mediaStreamTrack.enabled = enabled;
	}

	get kind(): string {
		return this._mediaStreamTrack.kind;
	}

	get label(): string {
		return this._mediaStreamTrack.label;
	}

	get readyState(): string {
		return this._mediaStreamTrack.readyState;
	}

	get mute(): boolean {
		return this._mediaStreamTrack.muted;
	}

	get remote(): boolean {
		return this._mediaStreamTrack.remote;
	}

	get settings(): TNSRTCMediaTrackSettings {
		return TNSRTCMediaTrackSettings.fromNative(this._mediaStreamTrack.getSettings());
	}

	/** The source went away on its own (e.g. camera unplugged); not fired by `stop()`. */
	onEnded(callback: () => void) {
		this._onEnded = callback;
		this._mediaStreamTrack.setEventHandler(callback ? (e) => e.type === 'ended' && this._onEnded?.() : null);
	}

	get instance() {
		return this._mediaStreamTrack;
	}

	get mediaStreamTrack() {
		return this._mediaStreamTrack;
	}

	get android() {
		return null;
	}

	get ios() {
		return null;
	}

	dispose(): void {
		this._mediaStreamTrack.setEventHandler(null);
	}

	stop(): void {
		this._mediaStreamTrack.stop();
	}

	/** Remote tracks throw `NotSupportedError`. */
	clone(): TNSRTCMediaStreamTrack {
		if (typeof this._mediaStreamTrack.clone !== 'function') throw notSupported('MediaStreamTrack.clone is not supported on this platform');
		try {
			return TNSRTCMediaStreamTrack.fromNative(this._mediaStreamTrack.clone());
		} catch (e) {
			throw toDomError(e);
		}
	}
}

export class TNSRTCVideoTrack extends TNSRTCMediaStreamTrack {
	static fromNative(track: NSCMediaStreamTrack): TNSRTCVideoTrack {
		return track ? new TNSRTCVideoTrack(track) : null;
	}

	applyConstraints(constraints: TNSMediaTrackConstraints): Promise<any> {
		const error = new Error('applyConstraints is not supported on this platform');
		error.name = 'NotSupportedError';
		return Promise.reject(error);
	}
}

export class TNSRTCAudioTrack extends TNSRTCMediaStreamTrack {
	private _volume = 1;

	static fromNative(track: NSCMediaStreamTrack): TNSRTCAudioTrack {
		return track ? new TNSRTCAudioTrack(track) : null;
	}

	/** Not applied on Linux, Windows and Xbox; use `enabled`. */
	get volume(): number {
		return this._volume;
	}

	set volume(value: number) {
		this._volume = value;
		this.instance.setVolume?.(value);
	}

	applyConstraints(constraints: TNSMediaTrackConstraints): Promise<any> {
		const error = new Error('applyConstraints is not supported on this platform');
		error.name = 'NotSupportedError';
		return Promise.reject(error);
	}
}

export class TNSRTCMediaStream extends TNSRTCMediaStreamBase {
	private _stream: NSCMediaStream;

	private constructor(stream: NSCMediaStream) {
		super(stream);
		this._stream = stream;
	}

	static fromNative(stream: NSCMediaStream) {
		return stream ? new TNSRTCMediaStream(stream) : null;
	}

	static create(tracks: TNSRTCMediaStreamTrack[] = []) {
		return new TNSRTCMediaStream(new Native.NSCMediaStream(tracks.map((t) => t.instance)));
	}

	get id(): string {
		return this._stream.id;
	}

	get active(): boolean {
		return this._stream.active;
	}

	get videoTracks(): Array<TNSRTCVideoTrack> {
		return this._stream.getVideoTracks().map((t) => TNSRTCVideoTrack.fromNative(t));
	}

	get audioTracks(): Array<TNSRTCAudioTrack> {
		return this._stream.getAudioTracks().map((t) => TNSRTCAudioTrack.fromNative(t));
	}

	get tracks(): Array<TNSRTCMediaStreamTrack> {
		return this._stream.getTracks().map((t) => TNSRTCMediaStreamTrack.fromNative(t));
	}

	addTrack(track: TNSRTCVideoTrack | TNSRTCAudioTrack): void {
		this._stream.addTrack(track.instance);
	}

	removeTrack(track: TNSRTCVideoTrack | TNSRTCAudioTrack): void {
		this._stream.removeTrack(track.instance);
	}

	get instance() {
		return this._stream;
	}

	get android() {
		return null;
	}

	get ios() {
		return null;
	}
}

function trackConstraints(value: any): boolean | NativeTrackConstraints {
	if (value == null) return false;
	if (typeof value === 'boolean') return value;
	const pick = (v: any) => (v && typeof v === 'object' ? (v.exact ?? v.ideal ?? v.max ?? v.min) : v);
	const out: NativeTrackConstraints = {};
	for (const key of ['deviceId', 'width', 'height', 'frameRate', 'facingMode']) {
		const v = pick(value[key]);
		if (v != null) out[key] = v;
	}
	return out;
}

export class TNSRTCMediaStreamConstraints extends TNSRTCMediaStreamConstraintsBase {
	private _mediaStreamConstraints: NativeMediaStreamConstraints;

	constructor(audio: any, video: any) {
		super(audio, video);
		this._mediaStreamConstraints = audio == null && video == null ? { audio: false, video: true } : { audio: trackConstraints(audio), video: trackConstraints(video) };
	}

	get instance() {
		return this._mediaStreamConstraints;
	}

	get android() {
		return null;
	}

	get ios() {
		return null;
	}
}

export class TNSRTCMediaDevices {
	static getUserMedia(constraints: TNSRTCMediaStreamConstraints): Promise<TNSRTCMediaStream> {
		const native = constraints instanceof TNSRTCMediaStreamConstraints ? constraints.instance : new TNSRTCMediaStreamConstraints((constraints as any)?.audio, (constraints as any)?.video).instance;
		return requestCaptureAccess(!!native.audio, !!native.video)
			.then(() => wrapPromise(() => Native.NSCMediaDevices.getUserMedia(native)))
			.then((s) => TNSRTCMediaStream.fromNative(s));
	}

	/** Primary screen, video only. */
	static getDisplayMedia(constraints?: TNSRTCMediaStreamConstraints): Promise<TNSRTCMediaStream> {
		const native = constraints instanceof TNSRTCMediaStreamConstraints ? constraints.instance : undefined;
		return wrapPromise(() => Native.NSCMediaDevices.getDisplayMedia(native)).then((s) => TNSRTCMediaStream.fromNative(s));
	}

	static enumerateDevices(): Promise<TNSMediaDevicesInfo[]> {
		return wrapPromise(async () => Native.NSCMediaDevices.enumerateDevices()).then((devices) => devices.map((d) => new TNSMediaDevicesInfo(d.deviceId, d.groupId, d.kind, d.label)));
	}
}

const openConnections = new Set<object>();

export class TNSRTCDataChannel extends TNSRTCDataChannelBase {
	_holder: Set<TNSRTCDataChannel> | null = null;
	private _channel: NSCRTCDataChannel;
	private _callbacks: { [type: string]: (...args: any[]) => void } = {};

	private constructor(channel: NSCRTCDataChannel) {
		super(channel);
		this._channel = channel;
		const ref = new WeakRef(this);
		channel.setEventHandler((e) => {
			const owner = ref.deref();
			if (e.type === 'close') owner?._holder?.delete(owner);
			const callback = owner?._callbacks[e.type];
			if (!callback) return;
			if (e.type === 'message') callback(e.data);
			else callback();
		});
	}

	static fromNative(channel: NSCRTCDataChannel) {
		return channel ? new TNSRTCDataChannel(channel) : null;
	}

	get label(): string {
		return this._channel.label;
	}

	get id(): number | null {
		return this._channel.id;
	}

	get readyState(): string {
		return this._channel.readyState;
	}

	get bufferedAmount(): number {
		return this._channel.bufferedAmount;
	}

	get bufferedAmountLowThreshold(): number {
		return this._channel.bufferedAmountLowThreshold;
	}

	set bufferedAmountLowThreshold(value: number) {
		this._channel.bufferedAmountLowThreshold = value;
	}

	send(data: string | ArrayBuffer | ArrayBufferView): void {
		try {
			if (typeof data === 'string') this._channel.send(data);
			else if (data instanceof ArrayBuffer) this._channel.send(new Uint8Array(data));
			else this._channel.send(new Uint8Array(data.buffer, data.byteOffset, data.byteLength));
		} catch (e) {
			throw toDomError(e);
		}
	}

	close(): void {
		this._channel.close();
	}

	onOpen(callback: () => void) {
		this._callbacks.open = callback;
	}

	onClose(callback: () => void) {
		this._callbacks.close = callback;
	}

	onClosing(callback: () => void) {
		this._callbacks.closing = callback;
	}

	onMessage(callback: (data: string | ArrayBuffer) => void) {
		this._callbacks.message = callback;
	}

	onBufferedAmountLow(callback: () => void) {
		this._callbacks.bufferedamountlow = callback;
	}

	get instance() {
		return this._channel;
	}

	get android() {
		return null;
	}

	get ios() {
		return null;
	}
}

export class TNSRTCDataChannelEvent extends TNSRTCDataChannelEventBase {
	private _event: { channel: NSCRTCDataChannel };
	private _channel: TNSRTCDataChannel;

	constructor(event: { channel: NSCRTCDataChannel }) {
		super(event);
		this._event = event;
		this._channel = TNSRTCDataChannel.fromNative(event.channel);
	}

	static fromNative(event: { channel: NSCRTCDataChannel }) {
		return new TNSRTCDataChannelEvent(event);
	}

	get channel(): TNSRTCDataChannel {
		return this._channel;
	}
}

export class TNSRTCDTMFSender extends TNSRTCDTMFSenderBase {
	protected constructor() {
		super(null);
	}

	static fromNative(sender: any): TNSRTCDTMFSender {
		return null;
	}

	get toneBuffer(): string {
		return '';
	}

	dispose(): void {}

	insertDTMF(tones: string, duration?: number, interToneGap?: number): void {
		const error = new Error('DTMF is not supported on this platform');
		error.name = 'NotSupportedError';
		throw error;
	}

	get instance() {
		return null;
	}

	get android() {
		return null;
	}

	get ios() {
		return null;
	}
}

export class TNSRTCRtpParameters extends TNSRTCRtpParametersBase {
	private _parameters: NativeRtpParameters;

	protected constructor(parameters: NativeRtpParameters) {
		super(parameters);
		this._parameters = parameters;
	}

	static fromNative(parameters: NativeRtpParameters) {
		return parameters ? new TNSRTCRtpParameters(parameters) : null;
	}

	get codecs() {
		return this._parameters.codecs;
	}

	get encodings() {
		return this._parameters.encodings;
	}

	get rtcpCname(): string {
		return this._parameters.rtcpCname;
	}

	get rtcpReducedSize(): boolean {
		return this._parameters.rtcpReducedSize;
	}

	get instance() {
		return this._parameters;
	}

	get android() {
		return null;
	}

	get ios() {
		return null;
	}
}

// webrtc-sys dereferences the track in RtpSender::set_track, so a null track crashes. A track whose
// source never produces media stands in for it.
const idleTracks: { audio?: NSCMediaStreamTrack; video?: NSCMediaStreamTrack } = {};

function idleTrack(kind: 'audio' | 'video'): NSCMediaStreamTrack {
	return (idleTracks[kind] ??= kind === 'video' ? new Native.NSCRTCVideoSource(16, 16).createTrack('idle') : new Native.NSCRTCAudioSource(48000, 1).createTrack('idle'));
}

function isIdleTrack(track: NSCMediaStreamTrack): boolean {
	return track.id === idleTracks.audio?.id || track.id === idleTracks.video?.id;
}

export class TNSRTCRtpSender extends TNSRTCRtpSenderBase {
	private _sender: NSCRTCRtpSender;

	protected constructor(sender: NSCRTCRtpSender) {
		super(sender);
		this._sender = sender;
	}

	static fromNative(sender: NSCRTCRtpSender) {
		return sender ? new TNSRTCRtpSender(sender) : null;
	}

	static getCapabilities(kind: 'audio' | 'video'): TNSRTCRtpCapabilities | null {
		return getCapabilities(Native.NSCRTCRtpSender, kind);
	}

	getStats(): Promise<Array<Record<string, any>>> {
		return getStats(this._sender);
	}

	get id(): string {
		return this._sender.track?.id ?? null;
	}

	get track(): TNSRTCMediaStreamTrack {
		const track = this._sender.track;
		return track && !isIdleTrack(track) ? TNSRTCMediaStreamTrack.fromNative(track) : null;
	}

	get parameters(): TNSRTCRtpParameters {
		return TNSRTCRtpParameters.fromNative(this._sender.getParameters());
	}

	setParameters(parameters: TNSRTCRtpParameters | NativeRtpParameters): Promise<void> {
		try {
			this._sender.setParameters(parameters instanceof TNSRTCRtpParameters ? parameters.instance : parameters);
			return Promise.resolve();
		} catch (e) {
			return Promise.reject(toDomError(e));
		}
	}

	get dtmf(): TNSRTCDTMFSender {
		return null;
	}

	replaceTrack(track: TNSRTCMediaStreamTrack | null): void {
		if (track || !Native.NSCRTCVideoSource) {
			this._sender.replaceTrack(track?.instance ?? null);
			return;
		}
		const current = this._sender.track;
		if (current && !isIdleTrack(current)) this._sender.replaceTrack(idleTrack(current.kind));
	}

	dispose(): void {}

	get instance() {
		return this._sender;
	}

	get android() {
		return null;
	}

	get ios() {
		return null;
	}
}

export class TNSRTCRtpReceiver extends TNSRTCRtpReceiverBase {
	private _receiver: NSCRTCRtpReceiver;

	protected constructor(receiver: NSCRTCRtpReceiver) {
		super(receiver);
		this._receiver = receiver;
	}

	static fromNative(receiver: NSCRTCRtpReceiver) {
		return receiver ? new TNSRTCRtpReceiver(receiver) : null;
	}

	static getCapabilities(kind: 'audio' | 'video'): TNSRTCRtpCapabilities | null {
		return getCapabilities(Native.NSCRTCRtpReceiver, kind);
	}

	getStats(): Promise<Array<Record<string, any>>> {
		return getStats(this._receiver);
	}

	get track(): TNSRTCMediaStreamTrack {
		return TNSRTCMediaStreamTrack.fromNative(this._receiver.track);
	}

	get streams(): TNSRTCMediaStream[] {
		return this._receiver.getStreams().map((s) => TNSRTCMediaStream.fromNative(s));
	}

	get parameters(): TNSRTCRtpParameters {
		return TNSRTCRtpParameters.fromNative(this._receiver.getParameters());
	}

	get instance() {
		return this._receiver;
	}

	get android() {
		return null;
	}

	get ios() {
		return null;
	}
}

export class TNSRTCRtpTransceiver extends TNSRTCRtpTransceiverBase {
	private _transceiver: NSCRTCRtpTransceiver;

	protected constructor(transceiver: NSCRTCRtpTransceiver) {
		super(transceiver);
		this._transceiver = transceiver;
	}

	static fromNative(transceiver: NSCRTCRtpTransceiver) {
		return transceiver ? new TNSRTCRtpTransceiver(transceiver) : null;
	}

	get direction(): TNSRTCRtpTransceiverDirection {
		return this._transceiver.direction as TNSRTCRtpTransceiverDirection;
	}

	get currentDirection(): TNSRTCRtpTransceiverDirection {
		return this._transceiver.currentDirection as TNSRTCRtpTransceiverDirection;
	}

	get mid(): string {
		return this._transceiver.mid;
	}

	get receiver(): TNSRTCRtpReceiver {
		return TNSRTCRtpReceiver.fromNative(this._transceiver.receiver);
	}

	get sender(): TNSRTCRtpSender {
		return TNSRTCRtpSender.fromNative(this._transceiver.sender);
	}

	get stopped(): boolean {
		return this._transceiver.stopped;
	}

	stop(): void {
		this._transceiver.stop();
	}

	/** An empty list restores the default codecs. */
	setCodecPreferences(codecs: TNSRTCRtpCodecCapability[]): void {
		if (typeof this._transceiver.setCodecPreferences !== 'function') throw notSupported('setCodecPreferences is not supported on this platform');
		const list = (codecs ?? []).map((codec) => {
			const out: NativeRtpCodecCapability = { mimeType: String(codec?.mimeType ?? ''), clockRate: Number(codec?.clockRate) };
			if (codec?.channels != null) out.channels = Number(codec.channels);
			if (codec?.sdpFmtpLine != null) out.sdpFmtpLine = String(codec.sdpFmtpLine);
			return out;
		});
		try {
			this._transceiver.setCodecPreferences(list);
		} catch (e) {
			throw toDomError(e);
		}
	}

	get instance() {
		return this._transceiver;
	}

	get android() {
		return null;
	}

	get ios() {
		return null;
	}
}

export class TNSRTCTrackEvent extends TNSRTCTrackEventBase {
	private _event: any;
	private _mediaTrack: TNSRTCMediaStreamTrack;
	private _streams: TNSRTCMediaStream[];

	constructor(event: { track: NSCMediaStreamTrack; streams: NSCMediaStream[]; receiver: NSCRTCRtpReceiver; transceiver: NSCRTCRtpTransceiver }) {
		super(event);
		this._event = event;
		this._mediaTrack = TNSRTCMediaStreamTrack.fromNative(event.track);
		this._streams = (event.streams ?? []).map((s) => TNSRTCMediaStream.fromNative(s));
	}

	static fromNative(event: any) {
		return new TNSRTCTrackEvent(event);
	}

	get mediaTrack(): TNSRTCMediaStreamTrack {
		return this._mediaTrack;
	}

	get streams(): Array<TNSRTCMediaStream> {
		return this._streams;
	}

	get receiver(): TNSRTCRtpReceiver {
		return TNSRTCRtpReceiver.fromNative(this._event.receiver);
	}

	get transceiver(): TNSRTCRtpTransceiver {
		return TNSRTCRtpTransceiver.fromNative(this._event.transceiver);
	}
}

function offerOptions(constraints?: TNSRTCMediaConstraints) {
	const options: { iceRestart?: boolean; offerToReceiveAudio?: boolean; offerToReceiveVideo?: boolean } = {};
	for (const kv of [...(constraints?.mandatory ?? []), ...(constraints?.optional ?? [])]) {
		const value = String(kv.value).toLowerCase() === 'true';
		switch (kv.key) {
			case 'OfferToReceiveAudio':
				options.offerToReceiveAudio = value;
				break;
			case 'OfferToReceiveVideo':
				options.offerToReceiveVideo = value;
				break;
			case 'IceRestart':
				options.iceRestart = value;
				break;
		}
	}
	return options;
}

export class TNSRTCPeerConnection {
	private _connection: NSCRTCPeerConnection;
	private _configuration: TNSRTCConfiguration;
	private _callbacks: { [name: string]: (...args: any[]) => void } = {};
	private _announcedStreams = new Set<string>();
	private _channels = new Set<TNSRTCDataChannel>();

	constructor(config?: TNSRTCConfiguration) {
		this._configuration = config instanceof TNSRTCConfiguration ? config : new TNSRTCConfiguration();
		this._connection = new Native.NSCRTCPeerConnection(this._configuration.instance);
		const ref = new WeakRef(this);
		this._connection.setEventHandler((e) => ref.deref()?._dispatch(e));
	}

	private _hold(channel: TNSRTCDataChannel): TNSRTCDataChannel {
		channel._holder = this._channels;
		this._channels.add(channel);
		return channel;
	}

	private _dispatch(e: { type: string; [key: string]: any }) {
		const cb = this._callbacks;
		switch (e.type) {
			case 'connectionstatechange':
				cb.connectionstatechange?.();
				break;
			case 'iceconnectionstatechange':
				cb.iceconnectionstatechange?.();
				break;
			case 'icegatheringstatechange':
				cb.icegatheringstatechange?.();
				break;
			case 'signalingstatechange':
				cb.signalingstatechange?.();
				break;
			case 'negotiationneeded':
				cb.negotiationneeded?.();
				break;
			case 'icecandidate':
				if (e.candidate) cb.icecandidate?.(TNSRTCIceCandidate.fromNative(e));
				break;
			case 'icecandidateerror':
				cb.icecandidateerror?.({ address: e.address ?? '', port: e.port ?? 0, url: e.url ?? '', errorCode: e.errorCode ?? 0, errorText: e.errorText ?? '' });
				break;
			case 'datachannel': {
				const event = TNSRTCDataChannelEvent.fromNative(e as any);
				this._hold(event.channel);
				cb.datachannel?.(event);
				break;
			}
			case 'track': {
				const event = TNSRTCTrackEvent.fromNative(e);
				cb.track?.(event);
				// Unified Plan has no addstream; announce each remote stream once.
				for (const stream of event.streams) {
					if (!this._announcedStreams.has(stream.id)) {
						this._announcedStreams.add(stream.id);
						cb.addstream?.(stream);
					}
				}
				break;
			}
		}
	}

	get localDescription(): TNSRTCSessionDescription {
		return TNSRTCSessionDescription.fromNative(this._connection.localDescription);
	}

	get remoteDescription(): TNSRTCSessionDescription {
		return TNSRTCSessionDescription.fromNative(this._connection.remoteDescription);
	}

	get connectionState(): TNSRTCPeerConnectionState {
		return this._connection.connectionState as TNSRTCPeerConnectionState;
	}

	get iceConnectionState(): string {
		return this._connection.iceConnectionState;
	}

	get iceGatheringState(): string {
		return this._connection.iceGatheringState;
	}

	get signalingState(): string {
		return this._connection.signalingState;
	}

	onConnectionStateChange(callback: () => void): void {
		this._callbacks.connectionstatechange = callback;
	}

	onIceConnectionStateChange(callback: () => void): void {
		this._callbacks.iceconnectionstatechange = callback;
	}

	onTrack(callback: (track: TNSRTCTrackEvent) => void): void {
		this._callbacks.track = callback;
	}

	/** Never fires on desktop. */
	onRemoveTrackListener(callback: () => void): void {
		this._callbacks.removetrack = callback;
	}

	/** Never fires on desktop. */
	onRemoveStream(callback: (stream: TNSRTCMediaStream) => void): void {
		this._callbacks.removestream = callback;
	}

	onIceGatheringStateChange(callback: any): void {
		this._callbacks.icegatheringstatechange = callback;
	}

	onAddStream(callback: (stream: TNSRTCMediaStream) => void): void {
		this._callbacks.addstream = callback;
	}

	onNegotiationNeeded(callback: () => void): void {
		this._callbacks.negotiationneeded = callback;
	}

	onSignalingStateChange(callback: () => void): void {
		this._callbacks.signalingstatechange = callback;
	}

	onIceCandidate(callback: (candidate: TNSRTCIceCandidate) => void): void {
		this._callbacks.icecandidate = callback;
	}

	onIceCandidateError(callback: ((event: TNSRTCIceCandidateErrorEvent) => void) | null): void {
		this._callbacks.icecandidateerror = callback;
	}

	onDataChannel(callback: (channel: TNSRTCDataChannelEvent) => void): any {
		this._callbacks.datachannel = callback;
	}

	defaultIceServers(): Array<TNSRTCIceServer> {
		return DEFAULT_ICE_SERVERS.map((url) => new TNSRTCIceServer([url]));
	}

	addIceCandidate(candidate: TNSRTCIceCandidate): Promise<void> {
		const c = candidate instanceof TNSRTCIceCandidate ? candidate.instance : TNSRTCIceCandidate.fromNative(candidate).instance;
		return wrapPromise(() => this._connection.addIceCandidate(c));
	}

	addTrack(track: TNSRTCMediaStreamTrack, streamIds: Array<string> = []): TNSRTCRtpSender {
		try {
			return TNSRTCRtpSender.fromNative(this._connection.addTrack(track.instance, streamIds));
		} catch (e) {
			throw toDomError(e);
		}
	}

	removeTrack(sender: TNSRTCRtpSender): void {
		this._connection.removeTrack(sender.instance);
	}

	addTransceiver(trackOrKind: TNSRTCMediaStreamTrack | 'audio' | 'video', init?: { direction?: TNSRTCRtpTransceiverDirection; streamIds?: string[] }): TNSRTCRtpTransceiver {
		const target = trackOrKind instanceof TNSRTCMediaStreamTrack ? trackOrKind.instance : trackOrKind;
		try {
			return TNSRTCRtpTransceiver.fromNative(this._connection.addTransceiver(target, init));
		} catch (e) {
			throw toDomError(e);
		}
	}

	close(): void {
		this._connection.close();
		this._channels.clear();
		openConnections.delete(this);
	}

	createDataChannel(label: string, channelInit: TNSRTCDataChannelInit = {}): TNSRTCDataChannel {
		const init = {
			ordered: channelInit.ordered,
			maxPacketLifeTime: channelInit.maxPacketLifeTime,
			maxRetransmits: channelInit.maxRetransmits,
			protocol: channelInit.protocol,
			negotiated: channelInit.negotiate,
			id: channelInit.id,
		};
		try {
			return this._hold(TNSRTCDataChannel.fromNative(this._connection.createDataChannel(label, init)));
		} catch (e) {
			throw toDomError(e);
		}
	}

	createAnswer(mediaConstraints?: TNSRTCMediaConstraints): Promise<TNSRTCSessionDescription> {
		return wrapPromise(() => this._connection.createAnswer()).then((d) => TNSRTCSessionDescription.fromNative(d));
	}

	createOffer(mediaConstraints?: TNSRTCMediaConstraints): Promise<TNSRTCSessionDescription> {
		return wrapPromise(() => this._connection.createOffer(offerOptions(mediaConstraints))).then((d) => TNSRTCSessionDescription.fromNative(d));
	}

	setLocalDescription(sdp: TNSRTCSessionDescription): Promise<any> {
		if (this.connectionState !== 'closed') openConnections.add(this);
		return wrapPromise(() => this._connection.setLocalDescription(sdp.instance));
	}

	setRemoteDescription(sdp: TNSRTCSessionDescription): Promise<any> {
		if (this.connectionState !== 'closed') openConnections.add(this);
		return wrapPromise(() => this._connection.setRemoteDescription(sdp.instance));
	}

	setConfiguration(config: TNSRTCConfiguration): void {
		this._configuration = config;
		this._connection.setConfiguration(config.instance);
	}

	restartIce(): void {
		this._connection.restartIce();
	}

	getStats(): Promise<Array<Record<string, any>>> {
		return getStats(this._connection);
	}

	getSenders(): TNSRTCRtpSender[] {
		return this._connection.getSenders().map((s) => TNSRTCRtpSender.fromNative(s));
	}

	getReceivers(): TNSRTCRtpReceiver[] {
		return this._connection.getReceivers().map((r) => TNSRTCRtpReceiver.fromNative(r));
	}

	getTransceivers(): TNSRTCRtpTransceiver[] {
		return this._connection.getTransceivers().map((t) => TNSRTCRtpTransceiver.fromNative(t));
	}

	dispose(): void {
		this._connection.close();
		this._connection.setEventHandler(null);
		this._callbacks = {};
	}

	get instance() {
		return this._connection;
	}

	get android() {
		return null;
	}

	get ios() {
		return null;
	}
}

/** Linux/Windows/Xbox only. */
export class TNSRTCVideoSource {
	private _source: InstanceType<typeof Native.NSCRTCVideoSource>;

	constructor(width: number, height: number, isScreencast = false) {
		if (!Native.NSCRTCVideoSource) throw notSupported('Video sources are not supported on this platform');
		this._source = new Native.NSCRTCVideoSource(width, height, isScreencast);
	}

	createTrack(label?: string): TNSRTCVideoTrack {
		return TNSRTCVideoTrack.fromNative(this._source.createTrack(label));
	}

	pushRgba(pixels: Uint8Array | Uint8ClampedArray, width: number, height: number): void {
		this._source.pushRgba(pixels instanceof Uint8Array ? pixels : new Uint8Array(pixels.buffer, pixels.byteOffset, pixels.byteLength), width, height);
	}
}

/** Linux/Windows/Xbox only. */
export class TNSRTCAudioSource {
	private _source: InstanceType<typeof Native.NSCRTCAudioSource>;

	constructor(sampleRate = 48000, channels = 1) {
		if (!Native.NSCRTCAudioSource) throw notSupported('Audio sources are not supported on this platform');
		this._source = new Native.NSCRTCAudioSource(sampleRate, channels);
	}

	createTrack(label?: string): TNSRTCAudioTrack {
		return TNSRTCAudioTrack.fromNative(this._source.createTrack(label));
	}

	pushPcm(samples: Int16Array): void {
		this._source.pushPcm(samples);
	}
}

export interface TNSRTCVideoFrame {
	width: number;
	height: number;
	/** RGBA, reused between frames: copy it to keep it past the callback. */
	data: Uint8Array;
	frameId: number;
}

/** Linux/Windows/Xbox only. */
export class TNSRTCVideoFrameReader {
	private _renderer = new Native.NSCVideoRenderer();
	private _track: TNSRTCMediaStreamTrack | null = null;
	private _buffer: Uint8Array | null = null;
	private _callback: ((frame: TNSRTCVideoFrame) => void) | null = null;

	constructor(track?: TNSRTCMediaStreamTrack | null) {
		if (typeof this._renderer.readPixels !== 'function') throw notSupported('Reading video frames is not supported on this platform');
		const ref = new WeakRef(this);
		this._renderer.setEventHandler((e) => e.type === 'frame' && ref.deref()?._read());
		if (track) this.track = track;
	}

	get track(): TNSRTCMediaStreamTrack | null {
		return this._track;
	}

	set track(track: TNSRTCMediaStreamTrack | null) {
		this._track = track && track.kind === 'video' ? track : null;
		this._renderer.setTrack(this._track ? this._track.instance : null);
	}

	get videoWidth(): number {
		return this._renderer.videoWidth;
	}

	get videoHeight(): number {
		return this._renderer.videoHeight;
	}

	onFrame(callback: ((frame: TNSRTCVideoFrame) => void) | null): void {
		this._callback = callback;
	}

	private _read() {
		const callback = this._callback;
		const width = this._renderer.videoWidth;
		const height = this._renderer.videoHeight;
		const size = width * height * 4;
		if (!callback || !size) {
			this._renderer.acknowledge();
			return;
		}
		if (!this._buffer || this._buffer.length < size) {
			this._buffer = new Uint8Array(size);
		}
		if (!this._renderer.readPixels(this._buffer)) return;
		callback({ width, height, data: this._buffer.length === size ? this._buffer : this._buffer.subarray(0, size), frameId: this._renderer.frameId });
	}

	dispose(): void {
		this._callback = null;
		this._track = null;
		this._renderer.setTrack(null);
		this._renderer.dispose();
	}
}
