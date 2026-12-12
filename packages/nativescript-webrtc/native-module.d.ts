// webrtc.node (src-native/desktop)

export type NativeEventHandler = ((event: { type: string; [key: string]: any }) => void) | null;

export interface NativeIceServer {
	urls: string | string[];
	username?: string;
	credential?: string;
}

export interface NativeConfiguration {
	iceServers?: NativeIceServer[];
	iceTransportPolicy?: 'all' | 'relay';
	continualGathering?: boolean;
}

export interface NativeSessionDescription {
	type: 'offer' | 'pranswer' | 'answer' | 'rollback';
	sdp: string;
}

export interface NativeIceCandidate {
	candidate: string;
	sdpMid?: string | null;
	sdpMLineIndex?: number | null;
}

export interface NativeOfferOptions {
	iceRestart?: boolean;
	offerToReceiveAudio?: boolean;
	offerToReceiveVideo?: boolean;
}

export interface NativeDataChannelInit {
	ordered?: boolean;
	maxPacketLifeTime?: number;
	maxRetransmits?: number;
	protocol?: string;
	negotiated?: boolean;
	id?: number;
}

export interface NativeTrackSettings {
	deviceId?: string;
	groupId?: string;
	width?: number;
	height?: number;
	frameRate?: number;
	aspectRatio?: number;
	facingMode?: string;
	displaySurface?: string;
}

export interface NativeTrackConstraints {
	deviceId?: string;
	width?: number;
	height?: number;
	frameRate?: number;
	facingMode?: string;
}

export interface NativeMediaStreamConstraints {
	audio?: boolean | NativeTrackConstraints;
	video?: boolean | NativeTrackConstraints;
}

export interface NativeMediaDeviceInfo {
	deviceId: string;
	groupId: string;
	kind: 'audioinput' | 'audiooutput' | 'videoinput';
	label: string;
}

/** Events: `ended`. */
export declare class NSCMediaStreamTrack {
	private constructor();
	setEventHandler(handler: NativeEventHandler): void;
	readonly id: string;
	readonly kind: 'audio' | 'video';
	readonly label: string;
	enabled: boolean;
	readonly muted: boolean;
	readonly readyState: 'live' | 'ended';
	readonly remote: boolean;
	getSettings(): NativeTrackSettings;
	/** Same source, new id; throws `NotSupportedError` for remote tracks. */
	clone(): NSCMediaStreamTrack;
	stop(): void;
}

export declare class NSCMediaStream {
	constructor(tracks?: NSCMediaStreamTrack[]);
	readonly id: string;
	readonly active: boolean;
	getTracks(): NSCMediaStreamTrack[];
	getAudioTracks(): NSCMediaStreamTrack[];
	getVideoTracks(): NSCMediaStreamTrack[];
	getTrackById(id: string): NSCMediaStreamTrack | null;
	addTrack(track: NSCMediaStreamTrack): void;
	removeTrack(track: NSCMediaStreamTrack): void;
}

/** Events: `open`, `closing`, `close`, `message` (`data`: string | ArrayBuffer), `bufferedamountlow`. */
export declare class NSCRTCDataChannel {
	private constructor();
	setEventHandler(handler: NativeEventHandler): void;
	readonly label: string;
	readonly id: number | null;
	readonly readyState: 'connecting' | 'open' | 'closing' | 'closed';
	readonly bufferedAmount: number;
	bufferedAmountLowThreshold: number;
	send(data: string | Uint8Array): void;
	close(): void;
}

export interface NativeRtpParameters {
	codecs: { payloadType: number; mimeType: string; clockRate?: number; channels?: number }[];
	/** Matched to the sender's encodings by index in `setParameters`. */
	encodings: { rid?: string; active?: boolean; maxBitrate?: number; maxFramerate?: number; scaleResolutionDownBy?: number; priority?: string; scalabilityMode?: string }[];
	rtcpCname: string;
	rtcpReducedSize: boolean;
}

/** W3C stats: `{ id, type, timestamp (ms), ...members }`. */
export type NativeStatsEntry = { id: string; type: string; timestamp: number; [member: string]: any };

export interface NativeRtpCodecCapability {
	mimeType: string;
	clockRate: number;
	channels?: number;
	sdpFmtpLine?: string;
}

export interface NativeRtpCapabilities {
	codecs: NativeRtpCodecCapability[];
	headerExtensions: { uri: string }[];
}

export declare class NSCRTCRtpSender {
	private constructor();
	static getCapabilities(kind: string): NativeRtpCapabilities | null;
	readonly track: NSCMediaStreamTrack | null;
	replaceTrack(track: NSCMediaStreamTrack | null): void;
	getParameters(): NativeRtpParameters;
	setParameters(parameters: NativeRtpParameters): void;
	getStats(): Promise<NativeStatsEntry[]>;
}

export declare class NSCRTCRtpReceiver {
	private constructor();
	static getCapabilities(kind: string): NativeRtpCapabilities | null;
	readonly track: NSCMediaStreamTrack;
	readonly streamIds: string[];
	getStreams(): NSCMediaStream[];
	getParameters(): NativeRtpParameters;
	getStats(): Promise<NativeStatsEntry[]>;
}

export declare class NSCRTCRtpTransceiver {
	private constructor();
	readonly mid: string | null;
	readonly direction: string;
	readonly currentDirection: string | null;
	readonly stopped: boolean;
	readonly sender: NSCRTCRtpSender;
	readonly receiver: NSCRTCRtpReceiver;
	stop(): void;
	/** Throws `InvalidModificationError` for a codec missing from the receiver capabilities; `[]` resets. */
	setCodecPreferences(codecs: NativeRtpCodecCapability[]): void;
}

/**
 * Events (`handler({ type, ... })`): `connectionstatechange`, `iceconnectionstatechange`,
 * `icegatheringstatechange`, `signalingstatechange` (`state`), `negotiationneeded`, `icecandidate`
 * (`candidate`, `sdpMid`, `sdpMLineIndex`; `candidate: null` when gathering completes),
 * `icecandidateerror`, `datachannel` (`channel`), `track` (`track`, `streams`, `receiver`, `transceiver`).
 */
export declare class NSCRTCPeerConnection {
	constructor(configuration?: NativeConfiguration);
	setEventHandler(handler: NativeEventHandler): void;
	setConfiguration(configuration: NativeConfiguration): void;
	createOffer(options?: NativeOfferOptions): Promise<NativeSessionDescription>;
	createAnswer(): Promise<NativeSessionDescription>;
	setLocalDescription(description: NativeSessionDescription): Promise<void>;
	setRemoteDescription(description: NativeSessionDescription): Promise<void>;
	addIceCandidate(candidate: NativeIceCandidate): Promise<void>;
	readonly localDescription: NativeSessionDescription | null;
	readonly remoteDescription: NativeSessionDescription | null;
	readonly connectionState: string;
	readonly iceConnectionState: string;
	readonly iceGatheringState: string;
	readonly signalingState: string;
	createDataChannel(label: string, init?: NativeDataChannelInit): NSCRTCDataChannel;
	addTrack(track: NSCMediaStreamTrack, streamIds?: string[]): NSCRTCRtpSender;
	removeTrack(sender: NSCRTCRtpSender): void;
	addTransceiver(trackOrKind: NSCMediaStreamTrack | 'audio' | 'video', init?: { direction?: string; streamIds?: string[] }): NSCRTCRtpTransceiver;
	getSenders(): NSCRTCRtpSender[];
	getReceivers(): NSCRTCRtpReceiver[];
	getTransceivers(): NSCRTCRtpTransceiver[];
	getStats(): Promise<NativeStatsEntry[]>;
	restartIce(): void;
	close(): void;
}

export declare class NSCMediaDevices {
	static enumerateDevices(): NativeMediaDeviceInfo[];
	static getUserMedia(constraints: NativeMediaStreamConstraints): Promise<NSCMediaStream>;
	static getDisplayMedia(constraints?: NativeMediaStreamConstraints): Promise<NSCMediaStream>;
}

export declare class NSCRTCVideoSource {
	constructor(width: number, height: number, isScreencast?: boolean);
	createTrack(label?: string): NSCMediaStreamTrack;
	pushRgba(pixels: Uint8Array, width: number, height: number): void;
}

export declare class NSCRTCAudioSource {
	constructor(sampleRate: number, channels: number);
	readonly sampleRate: number;
	readonly channelCount: number;
	createTrack(label?: string): NSCMediaStreamTrack;
	pushPcm(samples: Int16Array): void;
}

/** Events: `frame` (coalesced until `present`/`readPixels`/`acknowledge`), `resize`. */
export declare class NSCVideoRenderer {
	constructor();
	setEventHandler(handler: NativeEventHandler): void;
	setTrack(track: NSCMediaStreamTrack | null): void;
	readonly videoWidth: number;
	readonly videoHeight: number;
	readonly frameId: number;
	/** Linux: a GtkPicture's address (0 elsewhere or without GTK). */
	readonly widget: number;
	mirror: boolean;
	objectFit: 'contain' | 'cover' | 'fill';
	/** Windows/Xbox (UI thread); throws elsewhere. */
	attachSurfaceImageSource(pointerKey: string, width: number, height: number): void;
	detachSurfaceImageSource(): void;
	/** Windows/Xbox (UI thread): draws the latest frame; false without a matching surface. */
	present(): boolean;
	acknowledge(): void;
	readPixels(destination: Uint8Array): boolean;
	dispose(): void;
}

export interface NativeModule {
	version(): string;
	NSCMediaStreamTrack: typeof NSCMediaStreamTrack;
	NSCMediaStream: typeof NSCMediaStream;
	NSCRTCDataChannel: typeof NSCRTCDataChannel;
	NSCRTCRtpSender: typeof NSCRTCRtpSender;
	NSCRTCRtpReceiver: typeof NSCRTCRtpReceiver;
	NSCRTCRtpTransceiver: typeof NSCRTCRtpTransceiver;
	NSCRTCPeerConnection: typeof NSCRTCPeerConnection;
	NSCMediaDevices: typeof NSCMediaDevices;
	NSCRTCVideoSource: typeof NSCRTCVideoSource;
	NSCRTCAudioSource: typeof NSCRTCAudioSource;
	NSCVideoRenderer: typeof NSCVideoRenderer;
}

export declare const Native: NativeModule;
