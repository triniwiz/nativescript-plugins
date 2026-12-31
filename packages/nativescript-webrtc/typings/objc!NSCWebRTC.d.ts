
declare class NSCRTCAudioTrack extends NSCRTCMediaStreamTrack {

	static alloc(): NSCRTCAudioTrack; // inherited from NSObject

	static new(): NSCRTCAudioTrack; // inherited from NSObject

	readonly audioTrack: RTCAudioTrack;

	volume: number;

	constructor();

	applyConstraintsWithConstraintsListener(constraints: NSCRTCMediaTrackConstraints, listener: (p1: string) => void): void;

	init(track: RTCAudioTrack): this;
}

declare const enum NSCRTCBundlePolicy {

	BALANCED = 0,

	MAX_COMPAT = 1,

	MAX_BUNDLE = 2
}

declare class NSCRTCConfiguration extends NSObject {

	static alloc(): NSCRTCConfiguration; // inherited from NSObject

	static new(): NSCRTCConfiguration; // inherited from NSObject

	bundlePolicy: NSCRTCBundlePolicy;

	readonly configuration: RTCConfiguration;

	iceCandidatePoolSize: number;

	iceServers: NSArray<NSCRTCIceServer>;

	iceTransportPolicy: NSCRTCIceTransportPolicy;

	peerIdentity: string;

	rtcpMuxPolicy: NSCRTCRtcpMuxPolicy;

	sdpSemantics: NSCRTCSdpSemantics;

	constructor(o: { iceServers: NSArray<NSCRTCIceServer> | NSCRTCIceServer[]; });

	constructor(o: { options: NSDictionary<any, any>; });

	initWithIceServers(iceServers: NSArray<NSCRTCIceServer> | NSCRTCIceServer[]): this;

	initWithOptions(options: NSDictionary<any, any>): this;
}

declare class NSCRTCDTMFSender extends NSObject {

	static alloc(): NSCRTCDTMFSender; // inherited from NSObject

	static new(): NSCRTCDTMFSender; // inherited from NSObject

	readonly canInsertDTMF: boolean;

	readonly sender: RTCDtmfSender;

	readonly toneBuffer: string;

	constructor(o: { sender: RTCDtmfSender; });

	dispose(): void;

	initWithSender(sender: RTCDtmfSender): this;

	insertDTMFWithTonesDurationInterToneGap(tones: string, duration: number, interToneGap: number): boolean;
}

declare class NSCRTCDataChannel extends NSObject {

	static alloc(): NSCRTCDataChannel; // inherited from NSObject

	static new(): NSCRTCDataChannel; // inherited from NSObject

	readonly bufferedAmount: number;

	readonly channelId: number;

	readonly dataChannel: RTCDataChannel;

	readonly label: string;

	onBinaryMessage: (p1: NSData) => void;

	onBufferedAmountChange: (p1: number, p2: number) => void;

	onMessage: (p1: string) => void;

	onStateChange: (p1: string) => void;

	readonly readyState: string;

	constructor(o: { channel: RTCDataChannel; });

	attach(): void;

	close(): void;

	initWithChannel(channel: RTCDataChannel): this;

	sendBinary(data: NSData): boolean;

	sendText(text: string): boolean;
}

declare class NSCRTCDataChannelEvent extends NSObject {

	static alloc(): NSCRTCDataChannelEvent; // inherited from NSObject

	static new(): NSCRTCDataChannelEvent; // inherited from NSObject

	_channel: NSCRTCDataChannel;

	readonly channel: NSCRTCDataChannel;

	constructor(o: { channel: NSCRTCDataChannel; });

	initWithChannel(channel: NSCRTCDataChannel): this;
}

declare class NSCRTCDataChannelInit extends NSObject {

	static alloc(): NSCRTCDataChannelInit; // inherited from NSObject

	static new(): NSCRTCDataChannelInit; // inherited from NSObject

	readonly channelInit: RTCDataChannelConfiguration;

	id: number;

	maxPacketLifeTime: number;

	maxRetransmits: number;

	negotiated: boolean;

	ordered: boolean;

	protocol: string;
}

declare class NSCRTCIceCandidate extends NSObject {

	static alloc(): NSCRTCIceCandidate; // inherited from NSObject

	static new(): NSCRTCIceCandidate; // inherited from NSObject

	candidate: string;

	readonly iceCandidate: RTCIceCandidate;

	sdp: string;

	sdpMLineIndex: number;

	sdpMid: string;

	serverUrl: string;

	usernameFragment: string;

	constructor(o: { candidate: RTCIceCandidate; });

	constructor(o: { sdp: string; sdpMid: string; sdpMLineIndex: number; });

	initWithCandidate(candidate: RTCIceCandidate): this;

	initWithSdpSdpMidSdpMLineIndex(sdp: string, sdpMid: string, sdpMLineIndex: number): this;

	toJSON(): string;
}

declare const enum NSCRTCIceCredentialType {

	PASSWORD = 0,

	TOKEN = 1
}

declare class NSCRTCIceServer extends NSObject {

	static alloc(): NSCRTCIceServer; // inherited from NSObject

	static new(): NSCRTCIceServer; // inherited from NSObject

	credential: string;

	urls: NSArray<string>;

	username: string;

	constructor(o: { iceServer: RTCIceServer; });

	constructor(o: { url: string; });

	constructor(o: { url: string; username: string; credential: string; });

	constructor(o: { urls: NSArray<string> | string[]; });

	constructor(o: { urls: NSArray<string> | string[]; username: string; credential: string; });

	iceServer(): RTCIceServer;

	initWithIceServer(iceServer: RTCIceServer): this;

	initWithUrl(url: string): this;

	initWithUrlUsernameCredential(url: string, username: string, credential: string): this;

	initWithUrls(urls: NSArray<string> | string[]): this;

	initWithUrlsUsernameCredential(urls: NSArray<string> | string[], username: string, credential: string): this;

	toWebRtc(): RTCIceServer;
}

declare const enum NSCRTCIceTransportPolicy {

	ALL = 0,

	PUBLIC = 1,

	RELAY = 2
}

declare class NSCRTCKeyValue extends NSObject {

	static alloc(): NSCRTCKeyValue; // inherited from NSObject

	static new(): NSCRTCKeyValue; // inherited from NSObject

	constructor(o: { key: string; value: string; });

	initWithKeyValue(key: string, value: string): this;
}

declare class NSCRTCMediaConstraints extends NSObject {

	static alloc(): NSCRTCMediaConstraints; // inherited from NSObject

	static new(): NSCRTCMediaConstraints; // inherited from NSObject

	mandatory: NSArray<NSCRTCKeyValue>;

	readonly mediaConstraints: RTCMediaConstraints;

	optional: NSArray<NSCRTCKeyValue>;

	toJSON(): string;
}

declare class NSCRTCMediaDevices extends NSObject {

	static alloc(): NSCRTCMediaDevices; // inherited from NSObject

	static enumerateDevices(): NSArray<string>;

	static getDisplayMediaWithConstraintsListener(constraints: NSCRTCMediaStreamConstraints, listener: (p1: NSCRTCMediaStream, p2: string) => void): void;

	static getUserMediaWithConstraintsListener(constraints: NSCRTCMediaStreamConstraints, listener: (p1: NSCRTCMediaStream, p2: string) => void): void;

	static new(): NSCRTCMediaDevices; // inherited from NSObject

	static selectFormatForDeviceWithDeviceWidthHeightCapturer(device: AVCaptureDevice, width: number, height: number, capturer: RTCCameraVideoCapturer): AVCaptureDeviceFormat;

	static selectFpsForFormatWithFormat(format: AVCaptureDeviceFormat): number;
}

declare class NSCRTCMediaStream extends NSObject {

	static alloc(): NSCRTCMediaStream; // inherited from NSObject

	static new(): NSCRTCMediaStream; // inherited from NSObject

	readonly audioTracks: NSArray<NSCRTCAudioTrack>;

	readonly getId: string;

	readonly id: string;

	readonly stream: RTCMediaStream;

	readonly tracks: NSArray<NSCRTCMediaStreamTrack>;

	readonly videoTracks: NSArray<NSCRTCVideoTrack>;

	constructor(o: { mediaStream: RTCMediaStream; });

	addTrackWithAudio(track: NSCRTCAudioTrack): void;

	addTrackWithVideo(track: NSCRTCVideoTrack): void;

	initWithMediaStream(mediaStream: RTCMediaStream): this;

	removeTrackWithAudio(track: NSCRTCAudioTrack): void;

	removeTrackWithVideo(track: NSCRTCVideoTrack): void;
}

declare class NSCRTCMediaStreamConstraints extends NSObject {

	static alloc(): NSCRTCMediaStreamConstraints; // inherited from NSObject

	static new(): NSCRTCMediaStreamConstraints; // inherited from NSObject

	constructor(o: { audioDict: NSDictionary<string, any>; video: boolean; });

	constructor(o: { audioDict: NSDictionary<string, any>; videoDict: NSDictionary<string, any>; });

	constructor(o: { audio: boolean; video: boolean; });

	constructor(o: { videoDict: boolean; video: NSDictionary<string, any>; });

	initWithAudioDictVideo(audio: NSDictionary<string, any>, video: boolean): this;

	initWithAudioDictVideoDict(audio: NSDictionary<string, any>, video: NSDictionary<string, any>): this;

	initWithAudioVideo(audio: boolean, video: boolean): this;

	initWithVideoDictVideo(audio: boolean, video: NSDictionary<string, any>): this;
}

declare class NSCRTCMediaStreamTrack extends NSObject {

	static alloc(): NSCRTCMediaStreamTrack; // inherited from NSObject

	static new(): NSCRTCMediaStreamTrack; // inherited from NSObject

	enabled: boolean;

	readonly id: string;

	readonly kind: string;

	readonly label: string;

	readonly mediaStreamTrack: RTCMediaStreamTrack;

	readonly mute: boolean;

	readonly readyState: string;

	readonly settings: NSCRTCMediaTrackSettings;

	clone(): NSCRTCMediaStreamTrack;

	dispose(): void;

	stop(): void;
}

declare class NSCRTCMediaTrackConstraints extends NSObject {

	static alloc(): NSCRTCMediaTrackConstraints; // inherited from NSObject

	static new(): NSCRTCMediaTrackConstraints; // inherited from NSObject

	facingMode: string;

	constructor(o: { constraints: NSDictionary<string, any>; });

	initWithConstraints(constraints: NSDictionary<string, any>): this;
}

declare class NSCRTCMediaTrackSettings extends NSObject {

	static alloc(): NSCRTCMediaTrackSettings; // inherited from NSObject

	static new(): NSCRTCMediaTrackSettings; // inherited from NSObject

	readonly aspectRatio: number;

	readonly deviceId: string;

	readonly facingMode: string;

	readonly frameRate: number;

	readonly height: number;

	readonly width: number;

	constructor(o: { id: string; type: string; });

	initWithIdType(id: string, type: string): this;
}

declare class NSCRTCPeerConnection extends NSObject implements RTCDataChannelDelegate, RTCPeerConnectionDelegate {

	static alloc(): NSCRTCPeerConnection; // inherited from NSObject

	static new(): NSCRTCPeerConnection; // inherited from NSObject

	static setZeroPlayoutDelay(enabled: boolean): boolean;

	readonly connection: RTCPeerConnection;

	readonly connectionState: NSCRTCPeerConnectionState;

	readonly defaultIceServers: NSArray<NSCRTCIceServer>;

	readonly iceConnectionState: string;

	readonly iceGatheringState: string;

	readonly localDescription: NSCRTCSessionDescription;

	readonly receivers: NSArray<NSCRTCRtpReceiver>;

	readonly remoteDescription: NSCRTCSessionDescription;

	readonly senders: NSArray<NSCRTCRtpSender>;

	readonly signalingState: string;

	readonly transceivers: NSArray<NSCRTCRtpTransceiver>;

	readonly debugDescription: string; // inherited from NSObjectProtocol

	readonly description: string; // inherited from NSObjectProtocol

	readonly hash: number; // inherited from NSObjectProtocol

	readonly isProxy: boolean; // inherited from NSObjectProtocol

	readonly superclass: typeof NSObject; // inherited from NSObjectProtocol

	readonly  // inherited from NSObjectProtocol

	constructor(o: { config: NSCRTCConfiguration; });

	addIceCandidateWithCandidate(candidate: NSCRTCIceCandidate): void;

	addIceCandidateWithCandidateListener(candidate: NSCRTCIceCandidate, listener: (p1: string) => void): void;

	addTrackWithTrackStreamIds(track: NSCRTCMediaStreamTrack, streamIds: NSArray<string> | string[]): NSCRTCRtpSender;

	addTransceiverWithKindDirectionStreamIds(kind: string, direction: string, streamIds: NSArray<string> | string[]): NSCRTCRtpTransceiver;

	addTransceiverWithTrackDirectionStreamIds(track: NSCRTCMediaStreamTrack, direction: string, streamIds: NSArray<string> | string[]): NSCRTCRtpTransceiver;

	class(): typeof NSObject;

	close(): void;

	conformsToProtocol(aProtocol: any /* Protocol */): boolean;

	createAnswerWithMediaConstraintsListener(mediaConstraints: NSCRTCMediaConstraints, listener: (p1: NSCRTCSessionDescription, p2: string) => void): void;

	createDataChannelWithLabelChannelInit(label: string, channelInit: NSCRTCDataChannelInit): NSCRTCDataChannel;

	createOfferWithMediaConstraintsListener(mediaConstraints: NSCRTCMediaConstraints, listener: (p1: NSCRTCSessionDescription, p2: string) => void): void;

	dataChannelDidChangeBufferedAmount(dataChannel: RTCDataChannel, amount: number): void;

	dataChannelDidChangeState(dataChannel: RTCDataChannel): void;

	dataChannelDidReceiveMessageWithBuffer(dataChannel: RTCDataChannel, buffer: RTCDataBuffer): void;

	dispose(): void;

	getStatsWithListener(listener: (p1: string) => void): void;

	initWithConfig(config: NSCRTCConfiguration): this;

	isEqual(object: any): boolean;

	isKindOfClass(aClass: typeof NSObject): boolean;

	isMemberOfClass(aClass: typeof NSObject): boolean;

	localDescriptionWithSdpListener(sdp: NSCRTCSessionDescription, listener: (p1: string) => void): void;

	onAddStream(listener: (p1: NSCRTCMediaStream) => void): void;

	onConnectionStateChange(listener: () => void): void;

	onDataChannel(listener: (p1: NSCRTCDataChannelEvent) => void): void;

	onIceCandidate(listener: (p1: NSCRTCIceCandidate) => void): void;

	onIceCandidateError(listener: (address: string, port: number, url: string, errorCode: number, errorText: string) => void): void;

	onIceConnectionStateChange(listener: () => void): void;

	onIceGatheringStateChange(listener: () => void): void;

	onNegotiationNeeded(listener: () => void): void;

	onRemoveStream(listener: (p1: NSCRTCMediaStream) => void): void;

	onRemoveTrack(listener: () => void): void;

	onSignalingStateChange(listener: () => void): void;

	onTrack(listener: (p1: NSCRTCTrackEvent) => void): void;

	peerConnectionDidAddReceiverStreams(peerConnection: RTCPeerConnection, rtpReceiver: RTCRtpReceiver, mediaStreams: NSArray<RTCMediaStream> | RTCMediaStream[]): void;

	peerConnectionDidAddStream(peerConnection: RTCPeerConnection, stream: RTCMediaStream): void;

	peerConnectionDidChangeConnectionState(peerConnection: RTCPeerConnection, newState: RTCPeerConnectionState): void;

	peerConnectionDidChangeIceConnectionState(peerConnection: RTCPeerConnection, newState: RTCIceConnectionState): void;

	peerConnectionDidChangeIceGatheringState(peerConnection: RTCPeerConnection, newState: RTCIceGatheringState): void;

	peerConnectionDidChangeLocalCandidateRemoteCandidateLastReceivedMsChangeReason(peerConnection: RTCPeerConnection, local: RTCIceCandidate, remote: RTCIceCandidate, lastDataReceivedMs: number, reason: string): void;

	peerConnectionDidChangeSignalingState(peerConnection: RTCPeerConnection, stateChanged: RTCSignalingState): void;

	peerConnectionDidChangeStandardizedIceConnectionState(peerConnection: RTCPeerConnection, newState: RTCIceConnectionState): void;

	peerConnectionDidGenerateIceCandidate(peerConnection: RTCPeerConnection, candidate: RTCIceCandidate): void;

	peerConnectionDidOpenDataChannel(peerConnection: RTCPeerConnection, dataChannel: RTCDataChannel): void;

	peerConnectionDidRemoveIceCandidates(peerConnection: RTCPeerConnection, candidates: NSArray<RTCIceCandidate> | RTCIceCandidate[]): void;

	peerConnectionDidRemoveReceiver(peerConnection: RTCPeerConnection, rtpReceiver: RTCRtpReceiver): void;

	peerConnectionDidRemoveStream(peerConnection: RTCPeerConnection, stream: RTCMediaStream): void;

	peerConnectionDidStartReceivingOnTransceiver(peerConnection: RTCPeerConnection, transceiver: RTCRtpTransceiver): void;

	peerConnectionShouldNegotiate(peerConnection: RTCPeerConnection): void;

	performSelector(aSelector: string): any;

	performSelectorWithObject(aSelector: string, object: any): any;

	performSelectorWithObjectWithObject(aSelector: string, object1: any, object2: any): any;

	remoteDescriptionWithSdpListener(sdp: NSCRTCSessionDescription, listener: (p1: string) => void): void;

	removeTrackWithSender(sender: NSCRTCRtpSender): boolean;

	respondsToSelector(aSelector: string): boolean;

	restartIce(): void;

	retainCount(): number;

	self(): this;

	setConfigurationWithConfig(config: NSCRTCConfiguration): boolean;
}

declare const enum NSCRTCPeerConnectionState {

	NEW = 0,

	CONNECTING = 1,

	CONNECTED = 2,

	DISCONNECTED = 3,

	FAILED = 4,

	CLOSED = 5
}

declare const enum NSCRTCRtcpMuxPolicy {

	NEGOTIATE = 0,

	REQUIRE = 1
}

declare class NSCRTCRtpParameters extends NSObject {

	static alloc(): NSCRTCRtpParameters; // inherited from NSObject

	static new(): NSCRTCRtpParameters; // inherited from NSObject

	readonly parameters: RTCRtpParameters;

	constructor(o: { parameters: RTCRtpParameters; });

	initWithParameters(parameters: RTCRtpParameters): this;
}

declare class NSCRTCRtpReceiver extends NSObject {

	static alloc(): NSCRTCRtpReceiver; // inherited from NSObject

	static new(): NSCRTCRtpReceiver; // inherited from NSObject

	readonly id: string;

	readonly parameters: NSCRTCRtpParameters;

	readonly rtpReceiver: RTCRtpReceiver;

	readonly track: NSCRTCMediaStreamTrack;

	static capabilitiesWithKind(kind: string): string;

	constructor(o: { rtpReceiver: RTCRtpReceiver; });

	getStatsWithListener(listener: (p1: string) => void): void;

	initWithRtpReceiver(rtpReceiver: RTCRtpReceiver): this;
}

declare class NSCRTCRtpSender extends NSObject {

	static alloc(): NSCRTCRtpSender; // inherited from NSObject

	static new(): NSCRTCRtpSender; // inherited from NSObject

	readonly dtmf: NSCRTCDTMFSender;

	readonly id: string;

	readonly parameters: NSCRTCRtpParameters;

	readonly sender: RTCRtpSender;

	readonly track: NSCRTCMediaStreamTrack;

	static capabilitiesWithKind(kind: string): string;

	constructor(o: { sender: RTCRtpSender; });

	dispose(): void;

	getStatsWithListener(listener: (p1: string) => void): void;

	initWithSender(sender: RTCRtpSender): this;

	replaceTrackWithTrack(track: NSCRTCMediaStreamTrack): void;

	setParametersWithParameters(parameters: NSCRTCRtpParameters): boolean;
}

declare class NSCRTCRtpTransceiver extends NSObject {

	static alloc(): NSCRTCRtpTransceiver; // inherited from NSObject

	static new(): NSCRTCRtpTransceiver; // inherited from NSObject

	readonly currentDirection: NSCRTCRtpTransceiverDirection;

	direction: NSCRTCRtpTransceiverDirection;

	readonly kind: string;

	readonly mid: string;

	readonly receiver: NSCRTCRtpReceiver;

	readonly rtpTransceiver: RTCRtpTransceiver;

	readonly sender: NSCRTCRtpSender;

	readonly stopped: boolean;

	constructor(o: { rtpTransceiver: RTCRtpTransceiver; });

	initWithRtpTransceiver(rtpTransceiver: RTCRtpTransceiver): this;

	stop(): void;

	updateCodecPreferences(codecs: string): string;

	updateDirection(direction: string): string;
}

declare const enum NSCRTCRtpTransceiverDirection {

	INACTIVE = 0,

	RECV_ONLY = 1,

	SEND_ONLY = 2,

	SEND_RECV = 3,

	NONE = 4,

	STOPPED = 5
}

declare const enum NSCRTCSdpSemantics {

	PLAN_B = 0,

	UNIFIED_PLAN = 1
}

declare const enum NSCRTCSdpType {

	ANSWER = 0,

	OFFER = 1,

	PRANSWER = 2,

	ROLLBACK = 3
}

declare class NSCRTCSessionDescription extends NSObject {

	static alloc(): NSCRTCSessionDescription; // inherited from NSObject

	static new(): NSCRTCSessionDescription; // inherited from NSObject

	readonly sdp: string;

	readonly sessionDescription: RTCSessionDescription;

	readonly type: NSCRTCSdpType;

	constructor(o: { sdp: RTCSessionDescription; });

	constructor(o: { type: NSCRTCSdpType; description: string; });

	initWithSdp(sdp: RTCSessionDescription): this;

	initWithTypeDescription(type: NSCRTCSdpType, description: string): this;

	toJSON(): string;
}

declare class NSCRTCTrackEvent extends NSObject {

	static alloc(): NSCRTCTrackEvent; // inherited from NSObject

	static new(): NSCRTCTrackEvent; // inherited from NSObject

	readonly mediaTrack: NSCRTCMediaStreamTrack;

	readonly receiver: NSCRTCRtpReceiver;

	readonly streams: NSArray<NSCRTCMediaStream>;

	readonly transceiver: NSCRTCRtpTransceiver;

	constructor(o: { receiver: NSCRTCRtpReceiver; streams: NSArray<NSCRTCMediaStream> | NSCRTCMediaStream[]; mediaTrack: NSCRTCMediaStreamTrack; transceiver: NSCRTCRtpTransceiver; });

	initWithReceiverStreamsMediaTrackTransceiver(receiver: NSCRTCRtpReceiver, streams: NSArray<NSCRTCMediaStream> | NSCRTCMediaStream[], mediaTrack: NSCRTCMediaStreamTrack, transceiver: NSCRTCRtpTransceiver): this;
}

declare class NSCRTCVideoTrack extends NSCRTCMediaStreamTrack {

	static alloc(): NSCRTCVideoTrack; // inherited from NSObject

	static new(): NSCRTCVideoTrack; // inherited from NSObject

	readonly videoTrack: RTCVideoTrack;

	constructor();

	applyConstraintsWithConstraintsListener(constraints: NSCRTCMediaTrackConstraints, listener: (p1: string) => void): void;

	init(track: RTCVideoTrack): this;
}

declare class NSCUtils extends NSObject {

	static alloc(): NSCUtils; // inherited from NSObject

	static getLongUUID(): number;

	static getUUID(): string;

	static new(): NSCUtils; // inherited from NSObject
}

declare class NSCWebRTCView extends UIView implements RTCVideoViewDelegate {

	static alloc(): NSCWebRTCView; // inherited from NSObject

	static appearance(): NSCWebRTCView; // inherited from UIAppearance

	static appearanceForTraitCollection(trait: UITraitCollection): NSCWebRTCView; // inherited from UIAppearance

	static appearanceForTraitCollectionWhenContainedIn(trait: UITraitCollection, ContainerClass: typeof NSObject): NSCWebRTCView; // inherited from UIAppearance

	static appearanceForTraitCollectionWhenContainedInInstancesOfClasses(trait: UITraitCollection, containerTypes: NSArray<typeof NSObject> | typeof NSObject[]): NSCWebRTCView; // inherited from UIAppearance

	static appearanceWhenContainedIn(ContainerClass: typeof NSObject): NSCWebRTCView; // inherited from UIAppearance

	static appearanceWhenContainedInInstancesOfClasses(containerTypes: NSArray<typeof NSObject> | typeof NSObject[]): NSCWebRTCView; // inherited from UIAppearance

	static new(): NSCWebRTCView; // inherited from NSObject

	clearSrcObject(): void;

	setMirrorWithMirror(mirror: boolean): void;

	setScalingWithScale(scale: NSCWebRTCViewScaling): void;

	setSizeWithSize(size: CGSize): void;

	setSrcObjectWith(rtcStream: RTCMediaStream): void;

	setSrcObjectWithTrack(rtcStreamTrack: NSCRTCMediaStreamTrack): void;

	setSrcObjectWithRtc(mediaStreamTrack: RTCMediaStreamTrack): void;

	setSrcObjectWithStream(stream: NSCRTCMediaStream): void;

	setVideoTrackWithTrack(track: RTCVideoTrack): void;

	videoViewDidChangeVideoSize(videoView: RTCVideoRenderer, size: CGSize): void;
}

declare const enum NSCWebRTCViewScaling {

	Fit = 0,

	Fill = 1,

	None = 2
}

declare class NSCAVCaptureState extends NSObject {

	static alloc(): NSCAVCaptureState; // inherited from NSObject

	static isAudioDisabled(): boolean;

	static isVideoDisabled(): boolean;

	static new(): NSCAVCaptureState; // inherited from NSObject
}
