export type RTCSdpType = 'offer' | 'pranswer' | 'answer' | 'rollback';
export type RTCSignalingState = 'stable' | 'have-local-offer' | 'have-remote-offer' | 'have-local-pranswer' | 'have-remote-pranswer' | 'closed';
export type RTCPeerConnectionState = 'new' | 'connecting' | 'connected' | 'disconnected' | 'failed' | 'closed';
export type RTCIceConnectionState = 'new' | 'checking' | 'connected' | 'completed' | 'disconnected' | 'failed' | 'closed';
export type RTCIceGatheringState = 'new' | 'gathering' | 'complete';
export type RTCDataChannelState = 'connecting' | 'open' | 'closing' | 'closed';
export type RTCRtpTransceiverDirection = 'sendrecv' | 'sendonly' | 'recvonly' | 'inactive' | 'stopped';
export type RTCBundlePolicy = 'balanced' | 'max-compat' | 'max-bundle';
export type RTCIceTransportPolicy = 'all' | 'relay';
export type RTCRtcpMuxPolicy = 'require';
export type MediaStreamTrackState = 'live' | 'ended';
export type MediaDeviceKind = 'audioinput' | 'audiooutput' | 'videoinput';
export type BinaryType = 'arraybuffer' | 'blob';

export interface RTCSessionDescriptionInit {
	type: RTCSdpType;
	sdp?: string;
}

export interface RTCLocalSessionDescriptionInit {
	type?: RTCSdpType;
	sdp?: string;
}

export interface RTCIceCandidateInit {
	candidate?: string;
	sdpMid?: string | null;
	sdpMLineIndex?: number | null;
	usernameFragment?: string | null;
}

export interface RTCIceServer {
	urls: string | string[];
	username?: string;
	credential?: string;
}

export interface RTCConfiguration {
	iceServers?: RTCIceServer[];
	iceTransportPolicy?: RTCIceTransportPolicy;
	bundlePolicy?: RTCBundlePolicy;
	rtcpMuxPolicy?: RTCRtcpMuxPolicy;
	iceCandidatePoolSize?: number;
	certificates?: any[];
}

export interface RTCOfferOptions {
	iceRestart?: boolean;
	offerToReceiveAudio?: boolean;
	offerToReceiveVideo?: boolean;
}

export interface RTCAnswerOptions {}

export interface RTCDataChannelInit {
	ordered?: boolean;
	maxPacketLifeTime?: number;
	maxRetransmits?: number;
	protocol?: string;
	negotiated?: boolean;
	id?: number;
}

export interface RTCRtpEncodingParameters {
	rid?: string;
	active?: boolean;
	maxBitrate?: number;
	maxFramerate?: number;
	scaleResolutionDownBy?: number;
	priority?: string;
	scalabilityMode?: string;
}

export interface RTCRtpCodecParameters {
	payloadType: number;
	mimeType: string;
	clockRate?: number;
	channels?: number;
	sdpFmtpLine?: string;
}

export interface RTCRtpParameters {
	codecs: RTCRtpCodecParameters[];
	headerExtensions: { uri: string; id: number; encrypted?: boolean }[];
	rtcp: { cname?: string; reducedSize?: boolean };
}

export interface RTCRtpSendParameters extends RTCRtpParameters {
	transactionId: string;
	encodings: RTCRtpEncodingParameters[];
}

export interface RTCRtpReceiveParameters extends RTCRtpParameters {}

export interface RTCRtpCodec {
	mimeType: string;
	clockRate: number;
	channels?: number;
	sdpFmtpLine?: string;
}

export interface RTCRtpCapabilities {
	codecs: RTCRtpCodec[];
	headerExtensions: { uri: string }[];
}

export interface RTCRtpTransceiverInit {
	direction?: RTCRtpTransceiverDirection;
	streams?: { id: string }[];
	sendEncodings?: RTCRtpEncodingParameters[];
}

export type ConstrainValue<T> = T | T[] | { exact?: T | T[]; ideal?: T | T[]; min?: T; max?: T };

export interface MediaTrackConstraintSet {
	deviceId?: ConstrainValue<string>;
	groupId?: ConstrainValue<string>;
	facingMode?: ConstrainValue<string>;
	width?: ConstrainValue<number>;
	height?: ConstrainValue<number>;
	frameRate?: ConstrainValue<number>;
	aspectRatio?: ConstrainValue<number>;
	echoCancellation?: ConstrainValue<boolean>;
	noiseSuppression?: ConstrainValue<boolean>;
	autoGainControl?: ConstrainValue<boolean>;
	sampleRate?: ConstrainValue<number>;
	channelCount?: ConstrainValue<number>;
}

export interface MediaTrackConstraints extends MediaTrackConstraintSet {
	advanced?: MediaTrackConstraintSet[];
}

export interface MediaStreamConstraints {
	audio?: boolean | MediaTrackConstraints;
	video?: boolean | MediaTrackConstraints;
}

export interface DisplayMediaStreamOptions {
	audio?: boolean | MediaTrackConstraints;
	video?: boolean | MediaTrackConstraints;
}

export interface MediaTrackSettings {
	deviceId?: string;
	groupId?: string;
	width?: number;
	height?: number;
	frameRate?: number;
	aspectRatio?: number;
	facingMode?: string;
	displaySurface?: string;
}

export interface MediaTrackSupportedConstraints {
	[name: string]: boolean;
}
