declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCRTCApplicationHelper {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCApplicationHelper>;
						public requestPermissions(param0: globalAndroid.content.Context, param1: native.Array<string>, param2: number, param3: io.github.triniwiz.plugins.webrtc.NSCRTCApplicationHelper.Callback): void;
						public handlePermissionResult(param0: number, param1: native.Array<string>, param2: native.Array<number>): void;
						public handleResult(param0: number, param1: number, param2: globalAndroid.content.Intent): void;
						public static getInstance(): io.github.triniwiz.plugins.webrtc.NSCRTCApplicationHelper;
						public requestPermission(param0: globalAndroid.content.Context, param1: string, param2: number, param3: io.github.triniwiz.plugins.webrtc.NSCRTCApplicationHelper.Callback): void;
						public constructor();
						public onResult(param0: number, param1: io.github.triniwiz.plugins.webrtc.NSCRTCApplicationHelper.Callback): void;
					}
					export module NSCRTCApplicationHelper {
						export class Callback {
							public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCApplicationHelper.Callback>;
							/**
							 * Constructs a new instance of the io.github.triniwiz.plugins.webrtc.NSCRTCApplicationHelper$Callback interface with the provided implementation. An empty constructor exists calling super() when extending the interface class.
							 */
							public constructor(implementation: { onPermissionResult(param0: number, param1: native.Array<string>, param2: native.Array<number>): void; onResult(param0: number, param1: number, param2: globalAndroid.content.Intent): void });
							public constructor();
							public onResult(param0: number, param1: number, param2: globalAndroid.content.Intent): void;
							public onPermissionResult(param0: number, param1: native.Array<string>, param2: native.Array<number>): void;
						}
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCRTCAudioTrack extends io.github.triniwiz.plugins.webrtc.NSCRTCMediaStreamTrack {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCAudioTrack>;
						public applyConstraints(param0: io.github.triniwiz.plugins.webrtc.NSCRTCMediaTrackConstraints, param1: io.github.triniwiz.plugins.webrtc.NSCRTCMediaStreamTrack.NSCRTCMediaStreamTrackListener): void;
						public setVolume(param0: number): void;
						public setEnabled(param0: boolean): void;
						public getAudioTrack(): org.webrtc.AudioTrack;
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCRTCBundlePolicy {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCBundlePolicy>;
						public static BALANCED: io.github.triniwiz.plugins.webrtc.NSCRTCBundlePolicy;
						public static MAX_COMPAT: io.github.triniwiz.plugins.webrtc.NSCRTCBundlePolicy;
						public static MAX_BUNDLE: io.github.triniwiz.plugins.webrtc.NSCRTCBundlePolicy;
						public static values(): native.Array<io.github.triniwiz.plugins.webrtc.NSCRTCBundlePolicy>;
						public toString(): string;
						public static valueOf(param0: string): io.github.triniwiz.plugins.webrtc.NSCRTCBundlePolicy;
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCRTCConfiguration {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCConfiguration>;
						public setRtcpMuxPolicy(param0: io.github.triniwiz.plugins.webrtc.NSCRTCRtcpMuxPolicy): void;
						public setIceTransportPolicy(param0: io.github.triniwiz.plugins.webrtc.NSCRTCIceTransportPolicy): void;
						public constructor(param0: java.util.List<io.github.triniwiz.plugins.webrtc.NSCRTCIceServer>);
						public setPeerIdentity(param0: string): void;
						public setBundlePolicy(param0: io.github.triniwiz.plugins.webrtc.NSCRTCBundlePolicy): void;
						public getSdpSemantics(): io.github.triniwiz.plugins.webrtc.NSCRTCSdpSemantics;
						public getIceCandidatePoolSize(): number;
						public getBundlePolicy(): io.github.triniwiz.plugins.webrtc.NSCRTCBundlePolicy;
						public getRtcpMuxPolicy(): io.github.triniwiz.plugins.webrtc.NSCRTCRtcpMuxPolicy;
						public getIceServers(): java.util.List<io.github.triniwiz.plugins.webrtc.NSCRTCIceServer>;
						public constructor();
						public constructor(param0: java.util.Map<string, any>);
						public setSdpSemantics(param0: io.github.triniwiz.plugins.webrtc.NSCRTCSdpSemantics): void;
						public setIceServers(param0: java.util.List<io.github.triniwiz.plugins.webrtc.NSCRTCIceServer>): void;
						public setIceCandidatePoolSize(param0: number): void;
						public getPeerIdentity(): string;
						public getIceTransportPolicy(): io.github.triniwiz.plugins.webrtc.NSCRTCIceTransportPolicy;
						public getConfiguration(): org.webrtc.PeerConnection.RTCConfiguration;
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCRTCDTMFSender {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCDTMFSender>;
						public insertDTMF(param0: string, param1: java.lang.Integer, param2: java.lang.Integer): void;
						public getToneBuffer(): string;
						public dispose(): void;
						public constructor(param0: org.webrtc.DtmfSender);
						public getSender(): org.webrtc.DtmfSender;
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCRTCDataChannel {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCDataChannel>;
						public getDataChannel(): org.webrtc.DataChannel;
						public getLabel(): string;
						public getId(): number;
						public getReadyState(): string;
						public getBufferedAmount(): number;
						public sendText(text: string): boolean;
						public sendBinary(bytes: native.Array<number>): boolean;
						public close(): void;
						public setListener(listener: io.github.triniwiz.plugins.webrtc.NSCRTCDataChannel.Listener): void;
					}
					export module NSCRTCDataChannel {
						export class Listener {
							public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCDataChannel.Listener>;
							public constructor(implementation: { onStateChange(state: string): void; onMessage(text: string): void; onBinaryMessage(data: native.Array<number>): void; onBufferedAmountChange(previousAmount: number, currentAmount: number): void });
							public onStateChange(state: string): void;
							public onMessage(text: string): void;
							public onBinaryMessage(data: native.Array<number>): void;
							public onBufferedAmountChange(previousAmount: number, currentAmount: number): void;
						}
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCRTCDataChannelEvent {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCDataChannelEvent>;
						public channel: io.github.triniwiz.plugins.webrtc.NSCRTCDataChannel;
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCRTCDataChannelInit {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCDataChannelInit>;
						public getMaxPacketLifeTime(): number;
						public getInit(): org.webrtc.DataChannel.Init;
						public getId(): number;
						public getMaxRetransmits(): number;
						public getProtocol(): string;
						public toJSON(): string;
						public constructor();
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCRTCIceCandidate {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCIceCandidate>;
						public constructor(param0: string, param1: string, param2: number);
						public getCandidate(): string;
						public getSdpMLineIndex(): number;
						public getUsernameFragment(): string;
						public static fromJSON(param0: string): io.github.triniwiz.plugins.webrtc.NSCRTCIceCandidate;
						public getIceCandidate(): org.webrtc.IceCandidate;
						public getSdpMid(): string;
						public setSdpMid(param0: string): void;
						public constructor();
						public setCandidate(param0: string): void;
						public setSdp(param0: string): void;
						public setUsernameFragment(param0: string): void;
						public getServerUrl(): string;
						public setSdpMLineIndex(param0: number): void;
						public getSdp(): string;
						public toJSON(): string;
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCRTCIceCredentialType {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCIceCredentialType>;
						public static PASSWORD: io.github.triniwiz.plugins.webrtc.NSCRTCIceCredentialType;
						public static TOKEN: io.github.triniwiz.plugins.webrtc.NSCRTCIceCredentialType;
						public static values(): native.Array<io.github.triniwiz.plugins.webrtc.NSCRTCIceCredentialType>;
						public toString(): string;
						public static valueOf(param0: string): io.github.triniwiz.plugins.webrtc.NSCRTCIceCredentialType;
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCRTCIceServer {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCIceServer>;
						public getUrls(): native.Array<string>;
						public setUrls(param0: native.Array<string>): void;
						public constructor(param0: native.Array<string>, param1: string, param2: string);
						public constructor(param0: string, param1: string, param2: string);
						public constructor(param0: string);
						public toWebRtc(): org.webrtc.PeerConnection.IceServer;
						public getCredential(): string;
						public getIceServer(): org.webrtc.PeerConnection.IceServer;
						public setCredentialType(param0: io.github.triniwiz.plugins.webrtc.NSCRTCIceCredentialType): void;
						public setUsername(param0: string): void;
						public constructor(param0: native.Array<string>);
						public setCredential(param0: string): void;
						public getCredentialType(): io.github.triniwiz.plugins.webrtc.NSCRTCIceCredentialType;
						public getUsername(): string;
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCRTCIceTransportPolicy {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCIceTransportPolicy>;
						public static ALL: io.github.triniwiz.plugins.webrtc.NSCRTCIceTransportPolicy;
						public static PUBLIC: io.github.triniwiz.plugins.webrtc.NSCRTCIceTransportPolicy;
						public static RELAY: io.github.triniwiz.plugins.webrtc.NSCRTCIceTransportPolicy;
						public static values(): native.Array<io.github.triniwiz.plugins.webrtc.NSCRTCIceTransportPolicy>;
						public static valueOf(param0: string): io.github.triniwiz.plugins.webrtc.NSCRTCIceTransportPolicy;
						public toString(): string;
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCRTCMediaConstraints {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCMediaConstraints>;
						public mandatory: java.util.List<io.github.triniwiz.plugins.webrtc.NSCRTCMediaConstraints.KeyValue>;
						public optional: java.util.List<io.github.triniwiz.plugins.webrtc.NSCRTCMediaConstraints.KeyValue>;
						public getMediaConstraints(): org.webrtc.MediaConstraints;
						public toJSON(): string;
						public constructor();
					}
					export module NSCRTCMediaConstraints {
						export class KeyValue {
							public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCMediaConstraints.KeyValue>;
							public constructor(param0: string, param1: string);
						}
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCRTCMediaDevices {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCMediaDevices>;
						public static WEBRTC_SCREEN_PERMISSIONS_REQUEST_CODE: number;
						public static getUserMedia(param0: globalAndroid.content.Context, param1: io.github.triniwiz.plugins.webrtc.NSCRTCMediaStreamConstraints, param2: io.github.triniwiz.plugins.webrtc.NSCRTCMediaDevices.GetUserMediaListener): void;
						public static stopCapturers(): void;
						public static enumerateDevices(param0: globalAndroid.content.Context): java.util.List<string>;
						public static getDisplayMedia(param0: globalAndroid.content.Context, param1: io.github.triniwiz.plugins.webrtc.NSCRTCMediaStreamConstraints, param2: io.github.triniwiz.plugins.webrtc.NSCRTCMediaDevices.GetUserMediaListener): void;
						public constructor();
					}
					export module NSCRTCMediaDevices {
						export class NSCCapturer {
							public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCMediaDevices.NSCCapturer>;
							public setAspectRatio(param0: number): void;
							public getAspectRatio(): number;
							public setFrameRate(param0: number): void;
							public setPosition(param0: string): void;
							public setWidth(param0: number): void;
							public getHeight(): number;
							public getCapturer(): org.webrtc.CameraVideoCapturer;
							public setHeight(param0: number): void;
							public getWidth(): number;
							public getPosition(): string;
							public getFrameRate(): number;
						}
						export class GetUserMediaListener {
							public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCMediaDevices.GetUserMediaListener>;
							/**
							 * Constructs a new instance of the io.github.triniwiz.plugins.webrtc.NSCRTCMediaDevices$GetUserMediaListener interface with the provided implementation. An empty constructor exists calling super() when extending the interface class.
							 */
							public constructor(implementation: { onSuccess(param0: io.github.triniwiz.plugins.webrtc.NSCRTCMediaStream): void; onError(param0: string): void });
							public constructor();
							public onSuccess(param0: io.github.triniwiz.plugins.webrtc.NSCRTCMediaStream): void;
							public onError(param0: string): void;
						}
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCRTCMediaStream {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCMediaStream>;
						public getAudioTracks(): java.util.List<io.github.triniwiz.plugins.webrtc.NSCRTCAudioTrack>;
						public getVideoTracks(): java.util.List<io.github.triniwiz.plugins.webrtc.NSCRTCVideoTrack>;
						public getId(): string;
						public removeTrack(param0: io.github.triniwiz.plugins.webrtc.NSCRTCVideoTrack): void;
						public removeTrack(param0: io.github.triniwiz.plugins.webrtc.NSCRTCAudioTrack): void;
						public getStream(): org.webrtc.MediaStream;
						public constructor(param0: number);
						public getTracks(): java.util.List<io.github.triniwiz.plugins.webrtc.NSCRTCMediaStreamTrack>;
						public addTrack(param0: io.github.triniwiz.plugins.webrtc.NSCRTCVideoTrack): void;
						public constructor();
						public addTrack(param0: io.github.triniwiz.plugins.webrtc.NSCRTCAudioTrack): void;
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCRTCMediaStreamConstraints {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCMediaStreamConstraints>;
						public constructor(param0: boolean, param1: boolean);
						public constructor(param0: java.util.Map<string, any>, param1: java.util.Map<string, any>);
						public constructor(param0: java.util.Map<string, any>, param1: boolean);
						public constructor(param0: boolean, param1: java.util.Map<string, any>);
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCRTCMediaStreamTrack {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCMediaStreamTrack>;
						public getKind(): string;
						public getId(): string;
						public getEnabled(): boolean;
						public dispose(): void;
						public getMediaStreamTrack(): org.webrtc.MediaStreamTrack;
						public constructor(param0: org.webrtc.MediaStreamTrack);
						public getSettings(): io.github.triniwiz.plugins.webrtc.NSCRTCMediaTrackSettings;
						public getMute(): boolean;
						public setEnabled(param0: boolean): void;
						public getReadyState(): string;
						public getLabel(): string;
						public stop(): void;
						public cloneTrack(): io.github.triniwiz.plugins.webrtc.NSCRTCMediaStreamTrack;
						public static wrap(param0: org.webrtc.MediaStreamTrack): io.github.triniwiz.plugins.webrtc.NSCRTCMediaStreamTrack;
					}
					export module NSCRTCMediaStreamTrack {
						export class NSCRTCMediaStreamTrackListener {
							public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCMediaStreamTrack.NSCRTCMediaStreamTrackListener>;
							/**
							 * Constructs a new instance of the io.github.triniwiz.plugins.webrtc.NSCRTCMediaStreamTrack$NSCRTCMediaStreamTrackListener interface with the provided implementation. An empty constructor exists calling super() when extending the interface class.
							 */
							public constructor(implementation: { onSuccess(): void; onError(param0: string): void });
							public constructor();
							public onError(param0: string): void;
							public onSuccess(): void;
						}
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCRTCMediaTrackConstraints {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCMediaTrackConstraints>;
						public constructor(param0: java.util.Map<string, any>);
						public getFacingMode(): string;
						public setFacingMode(param0: string): void;
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCRTCMediaTrackSettings {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCMediaTrackSettings>;
						public getWidth(): number;
						public getHeight(): number;
						public getFrameRate(): number;
						public facingMode(): string;
						public getAspectRatio(): number;
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCRTCPeerConnection {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection>;
						public static setZeroPlayoutDelay(param0: boolean): boolean;
						public setOnConnectionStateChange(param0: io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnConnectionStateChangeListener): void;
						public getConnectionState(): io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnectionState;
						public setOnAddStreamListener(param0: io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnAddStreamListener): void;
						public addIceCandidate(param0: io.github.triniwiz.plugins.webrtc.NSCRTCIceCandidate): void;
						public addIceCandidate(param0: io.github.triniwiz.plugins.webrtc.NSCRTCIceCandidate, param1: io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.CompletionListener): void;
						public getIceConnectionState(): string;
						public getIceGatheringState(): string;
						public getSignalingState(): string;
						public removeTrack(param0: io.github.triniwiz.plugins.webrtc.NSCRTCRtpSender): void;
						public addTransceiver(param0: io.github.triniwiz.plugins.webrtc.NSCRTCMediaStreamTrack, param1: io.github.triniwiz.plugins.webrtc.NSCRTCRtpTransceiverDirection, param2: java.util.List<string>): io.github.triniwiz.plugins.webrtc.NSCRTCRtpTransceiver;
						public addTransceiver(param0: string, param1: io.github.triniwiz.plugins.webrtc.NSCRTCRtpTransceiverDirection, param2: java.util.List<string>): io.github.triniwiz.plugins.webrtc.NSCRTCRtpTransceiver;
						public restartIce(): void;
						public setConfiguration(param0: io.github.triniwiz.plugins.webrtc.NSCRTCConfiguration): void;
						public getReceivers(): java.util.List<io.github.triniwiz.plugins.webrtc.NSCRTCRtpReceiver>;
						public getTransceivers(): java.util.List<io.github.triniwiz.plugins.webrtc.NSCRTCRtpTransceiver>;
						public setOnRemoveTrackListener(param0: io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnRemoveTrackListener): void;
						public getLocalDescription(): io.github.triniwiz.plugins.webrtc.NSCRTCSessionDescription;
						public setOnSignalingStateChangeListener(param0: io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnSignalingStateChangeListener): void;
						public constructor(param0: globalAndroid.content.Context);
						public setOnIceConnectionChange(param0: io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnIceConnectionChangeListener): void;
						public setOnDataChannelListener(param0: io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnDataChannelListener): void;
						public close(): void;
						public getSenders(): java.util.List<io.github.triniwiz.plugins.webrtc.NSCRTCRtpSender>;
						public setOnRemoveStreamListener(param0: io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnRemoveStreamListener): void;
						public createAnswer(param0: io.github.triniwiz.plugins.webrtc.NSCRTCMediaConstraints, param1: io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.SdpCreateListener): void;
						public createOffer(param0: io.github.triniwiz.plugins.webrtc.NSCRTCMediaConstraints, param1: io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.SdpCreateListener): void;
						public setOnNegotiationNeededListener(param0: io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnNegotiationNeededListener): void;
						public setOnTrackListener(param0: io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnTrackListener): void;
						public setRemoteDescription(param0: io.github.triniwiz.plugins.webrtc.NSCRTCSessionDescription, param1: io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.SdpSetListener): void;
						public getConnection(): org.webrtc.PeerConnection;
						public getStats(param0: io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.StatsListener): void;
						public setOnIceCandidateListener(param0: io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnIceCandidateListener): void;
						public setOnIceCandidateErrorListener(param0: io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnIceCandidateErrorListener): void;
						public setLocalDescription(param0: io.github.triniwiz.plugins.webrtc.NSCRTCSessionDescription, param1: io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.SdpSetListener): void;
						public getDefaultIceServers(): java.util.List<io.github.triniwiz.plugins.webrtc.NSCRTCIceServer>;
						public constructor(param0: globalAndroid.content.Context, param1: io.github.triniwiz.plugins.webrtc.NSCRTCConfiguration);
						public createDataChannel(param0: string, param1: io.github.triniwiz.plugins.webrtc.NSCRTCDataChannelInit): io.github.triniwiz.plugins.webrtc.NSCRTCDataChannel;
						public dispose(): void;
						public getRemoteDescription(): io.github.triniwiz.plugins.webrtc.NSCRTCSessionDescription;
						public addTrack(param0: io.github.triniwiz.plugins.webrtc.NSCRTCMediaStreamTrack, param1: java.util.List<string>): io.github.triniwiz.plugins.webrtc.NSCRTCRtpSender;
						public setOnIceGatheringStateChangeListener(param0: io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnIceGatheringStateChangeListener): void;
					}
					export module NSCRTCPeerConnection {
						export class StatsListener {
							public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.StatsListener>;
							/**
							 * Constructs a new instance of the io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection$StatsListener interface with the provided implementation. An empty constructor exists calling super() when extending the interface class.
							 */
							public constructor(implementation: { onSuccess(param0: string): void; onError(param0: string): void });
							public constructor();
							public onSuccess(param0: string): void;
							public onError(param0: string): void;
						}
						export class CompletionListener {
							public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.CompletionListener>;
							/**
							 * Constructs a new instance of the io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection$CompletionListener interface with the provided implementation. An empty constructor exists calling super() when extending the interface class.
							 */
							public constructor(implementation: { onSuccess(): void; onError(param0: string): void });
							public constructor();
							public onSuccess(): void;
							public onError(param0: string): void;
						}
						export class NSCOnAddStreamListener {
							public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnAddStreamListener>;
							/**
							 * Constructs a new instance of the io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection$NSCOnAddStreamListener interface with the provided implementation. An empty constructor exists calling super() when extending the interface class.
							 */
							public constructor(implementation: { onAddStream(param0: io.github.triniwiz.plugins.webrtc.NSCRTCMediaStream): void });
							public constructor();
							public onAddStream(param0: io.github.triniwiz.plugins.webrtc.NSCRTCMediaStream): void;
						}
						export class NSCOnConnectionStateChangeListener {
							public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnConnectionStateChangeListener>;
							/**
							 * Constructs a new instance of the io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection$NSCOnConnectionStateChangeListener interface with the provided implementation. An empty constructor exists calling super() when extending the interface class.
							 */
							public constructor(implementation: { onChange(): void });
							public constructor();
							public onChange(): void;
						}
						export class NSCOnDataChannelListener {
							public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnDataChannelListener>;
							/**
							 * Constructs a new instance of the io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection$NSCOnDataChannelListener interface with the provided implementation. An empty constructor exists calling super() when extending the interface class.
							 */
							public constructor(implementation: { onDataChannel(param0: io.github.triniwiz.plugins.webrtc.NSCRTCDataChannelEvent): void });
							public constructor();
							public onDataChannel(param0: io.github.triniwiz.plugins.webrtc.NSCRTCDataChannelEvent): void;
						}
						export class NSCOnIceCandidateListener {
							public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnIceCandidateListener>;
							/**
							 * Constructs a new instance of the io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection$NSCOnIceCandidateListener interface with the provided implementation. An empty constructor exists calling super() when extending the interface class.
							 */
							public constructor(implementation: { onIceCandidate(param0: io.github.triniwiz.plugins.webrtc.NSCRTCIceCandidate): void });
							public constructor();
							public onIceCandidate(param0: io.github.triniwiz.plugins.webrtc.NSCRTCIceCandidate): void;
						}
						export class NSCOnIceCandidateErrorListener {
							public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnIceCandidateErrorListener>;
							public constructor(implementation: { onIceCandidateError(address: string, port: number, url: string, errorCode: number, errorText: string): void });
							public constructor();
							public onIceCandidateError(address: string, port: number, url: string, errorCode: number, errorText: string): void;
						}
						export class NSCOnIceConnectionChangeListener {
							public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnIceConnectionChangeListener>;
							/**
							 * Constructs a new instance of the io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection$NSCOnIceConnectionChangeListener interface with the provided implementation. An empty constructor exists calling super() when extending the interface class.
							 */
							public constructor(implementation: { onChange(): void });
							public constructor();
							public onChange(): void;
						}
						export class NSCOnIceGatheringStateChangeListener {
							public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnIceGatheringStateChangeListener>;
							/**
							 * Constructs a new instance of the io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection$NSCOnIceGatheringStateChangeListener interface with the provided implementation. An empty constructor exists calling super() when extending the interface class.
							 */
							public constructor(implementation: { onIceGatheringStateChange(): void });
							public constructor();
							public onIceGatheringStateChange(): void;
						}
						export class NSCOnNegotiationNeededListener {
							public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnNegotiationNeededListener>;
							/**
							 * Constructs a new instance of the io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection$NSCOnNegotiationNeededListener interface with the provided implementation. An empty constructor exists calling super() when extending the interface class.
							 */
							public constructor(implementation: { onNegotiationNeeded(): void });
							public constructor();
							public onNegotiationNeeded(): void;
						}
						export class NSCOnRemoveStreamListener {
							public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnRemoveStreamListener>;
							/**
							 * Constructs a new instance of the io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection$NSCOnRemoveStreamListener interface with the provided implementation. An empty constructor exists calling super() when extending the interface class.
							 */
							public constructor(implementation: { onRemoveStream(param0: io.github.triniwiz.plugins.webrtc.NSCRTCMediaStream): void });
							public constructor();
							public onRemoveStream(param0: io.github.triniwiz.plugins.webrtc.NSCRTCMediaStream): void;
						}
						export class NSCOnRemoveTrackListener {
							public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnRemoveTrackListener>;
							/**
							 * Constructs a new instance of the io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection$NSCOnRemoveTrackListener interface with the provided implementation. An empty constructor exists calling super() when extending the interface class.
							 */
							public constructor(implementation: { onRemoveTrack(): void });
							public constructor();
							public onRemoveTrack(): void;
						}
						export class NSCOnSignalingStateChangeListener {
							public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnSignalingStateChangeListener>;
							/**
							 * Constructs a new instance of the io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection$NSCOnSignalingStateChangeListener interface with the provided implementation. An empty constructor exists calling super() when extending the interface class.
							 */
							public constructor(implementation: { onSignalingStateChange(): void });
							public constructor();
							public onSignalingStateChange(): void;
						}
						export class NSCOnTrackListener {
							public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnTrackListener>;
							/**
							 * Constructs a new instance of the io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection$NSCOnTrackListener interface with the provided implementation. An empty constructor exists calling super() when extending the interface class.
							 */
							public constructor(implementation: { onTrack(param0: io.github.triniwiz.plugins.webrtc.NSCRTCTrackEvent): void });
							public constructor();
							public onTrack(param0: io.github.triniwiz.plugins.webrtc.NSCRTCTrackEvent): void;
						}
						export class SdpCreateListener {
							public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.SdpCreateListener>;
							/**
							 * Constructs a new instance of the io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection$SdpCreateListener interface with the provided implementation. An empty constructor exists calling super() when extending the interface class.
							 */
							public constructor(implementation: { onSuccess(param0: io.github.triniwiz.plugins.webrtc.NSCRTCSessionDescription): void; onError(param0: string): void });
							public constructor();
							public onError(param0: string): void;
							public onSuccess(param0: io.github.triniwiz.plugins.webrtc.NSCRTCSessionDescription): void;
						}
						export class SdpSetListener {
							public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.SdpSetListener>;
							/**
							 * Constructs a new instance of the io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection$SdpSetListener interface with the provided implementation. An empty constructor exists calling super() when extending the interface class.
							 */
							public constructor(implementation: { onSuccess(): void; onError(param0: string): void });
							public constructor();
							public onError(param0: string): void;
							public onSuccess(): void;
						}
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCRTCPeerConnectionState {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnectionState>;
						public static NEW: io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnectionState;
						public static CONNECTING: io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnectionState;
						public static CONNECTED: io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnectionState;
						public static DISCONNECTED: io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnectionState;
						public static FAILED: io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnectionState;
						public static CLOSED: io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnectionState;
						public toString(): string;
						public static valueOf(param0: string): io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnectionState;
						public static values(): native.Array<io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnectionState>;
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCRTCRtcpMuxPolicy {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCRtcpMuxPolicy>;
						public static NEGOTIATE: io.github.triniwiz.plugins.webrtc.NSCRTCRtcpMuxPolicy;
						public static REQUIRE: io.github.triniwiz.plugins.webrtc.NSCRTCRtcpMuxPolicy;
						public static valueOf(param0: string): io.github.triniwiz.plugins.webrtc.NSCRTCRtcpMuxPolicy;
						public static values(): native.Array<io.github.triniwiz.plugins.webrtc.NSCRTCRtcpMuxPolicy>;
						public toString(): string;
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCRTCRtpParameters {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCRtpParameters>;
						public constructor(param0: org.webrtc.RtpParameters);
						public getParameters(): org.webrtc.RtpParameters;
						public toJSON(): string;
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCRTCRtpReceiver {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCRtpReceiver>;
						public constructor(param0: org.webrtc.RtpReceiver);
						public getRtpReceiver(): org.webrtc.RtpReceiver;
						public getId(): string;
						public getTrack(): io.github.triniwiz.plugins.webrtc.NSCRTCMediaStreamTrack;
						public getStreams(): java.util.List<io.github.triniwiz.plugins.webrtc.NSCRTCMediaStream>;
						public getParameters(): io.github.triniwiz.plugins.webrtc.NSCRTCRtpParameters;
						public getStats(param0: io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.StatsListener): void;
						public static getCapabilities(param0: android.content.Context, param1: string): string;
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCRTCRtpSender {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCRtpSender>;
						public getSender(): org.webrtc.RtpSender;
						public getParameters(): io.github.triniwiz.plugins.webrtc.NSCRTCRtpParameters;
						public getId(): string;
						public getDtmf(): io.github.triniwiz.plugins.webrtc.NSCRTCDTMFSender;
						public dispose(): void;
						public getTrack(): io.github.triniwiz.plugins.webrtc.NSCRTCMediaStreamTrack;
						public constructor(param0: org.webrtc.RtpSender);
						public replaceTrack(param0: io.github.triniwiz.plugins.webrtc.NSCRTCMediaStreamTrack): void;
						public setParameters(param0: string): void;
						public getStats(param0: io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.StatsListener): void;
						public static getCapabilities(param0: android.content.Context, param1: string): string;
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCRTCRtpTransceiver {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCRtpTransceiver>;
						public constructor(param0: org.webrtc.RtpTransceiver);
						public getStopped(): boolean;
						public stop(): void;
						public getCurrentDirection(): io.github.triniwiz.plugins.webrtc.NSCRTCRtpTransceiverDirection;
						public getDirection(): io.github.triniwiz.plugins.webrtc.NSCRTCRtpTransceiverDirection;
						public getReceiver(): io.github.triniwiz.plugins.webrtc.NSCRTCRtpReceiver;
						public getMid(): string;
						public getSender(): io.github.triniwiz.plugins.webrtc.NSCRTCRtpSender;
						public getRtpTransceiver(): org.webrtc.RtpTransceiver;
						public setDirection(param0: io.github.triniwiz.plugins.webrtc.NSCRTCRtpTransceiverDirection): void;
						public setCodecPreferences(param0: string): void;
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCRTCRtpTransceiverDirection {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCRtpTransceiverDirection>;
						public static INACTIVE: io.github.triniwiz.plugins.webrtc.NSCRTCRtpTransceiverDirection;
						public static RECV_ONLY: io.github.triniwiz.plugins.webrtc.NSCRTCRtpTransceiverDirection;
						public static SEND_ONLY: io.github.triniwiz.plugins.webrtc.NSCRTCRtpTransceiverDirection;
						public static SEND_RECV: io.github.triniwiz.plugins.webrtc.NSCRTCRtpTransceiverDirection;
						public static STOPPED: io.github.triniwiz.plugins.webrtc.NSCRTCRtpTransceiverDirection;
						public static fromValue(param0: string): io.github.triniwiz.plugins.webrtc.NSCRTCRtpTransceiverDirection;
						public getValue(): string;
						public static values(): native.Array<io.github.triniwiz.plugins.webrtc.NSCRTCRtpTransceiverDirection>;
						public static valueOf(param0: string): io.github.triniwiz.plugins.webrtc.NSCRTCRtpTransceiverDirection;
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCRTCSdpSemantics {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCSdpSemantics>;
						public static PLAN_B: io.github.triniwiz.plugins.webrtc.NSCRTCSdpSemantics;
						public static UNIFIED_PLAN: io.github.triniwiz.plugins.webrtc.NSCRTCSdpSemantics;
						public static values(): native.Array<io.github.triniwiz.plugins.webrtc.NSCRTCSdpSemantics>;
						public static valueOf(param0: string): io.github.triniwiz.plugins.webrtc.NSCRTCSdpSemantics;
						public toString(): string;
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCRTCSdpType {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCSdpType>;
						public static ANSWER: io.github.triniwiz.plugins.webrtc.NSCRTCSdpType;
						public static OFFER: io.github.triniwiz.plugins.webrtc.NSCRTCSdpType;
						public static PRANSWER: io.github.triniwiz.plugins.webrtc.NSCRTCSdpType;
						public static ROLLBACK: io.github.triniwiz.plugins.webrtc.NSCRTCSdpType;
						public static valueOf(param0: string): io.github.triniwiz.plugins.webrtc.NSCRTCSdpType;
						public static values(): native.Array<io.github.triniwiz.plugins.webrtc.NSCRTCSdpType>;
						public toString(): string;
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCRTCSessionDescription {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCSessionDescription>;
						public getType(): io.github.triniwiz.plugins.webrtc.NSCRTCSdpType;
						public getSDP(): string;
						public getDescription(): string;
						public toJSON(): string;
						public getSessionDescription(): org.webrtc.SessionDescription;
						public constructor(param0: io.github.triniwiz.plugins.webrtc.NSCRTCSdpType, param1: string);
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCRTCTrackEvent {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCTrackEvent>;
						public getMediaTrack(): io.github.triniwiz.plugins.webrtc.NSCRTCMediaStreamTrack;
						public getTransceiver(): io.github.triniwiz.plugins.webrtc.NSCRTCRtpTransceiver;
						public getReceiver(): io.github.triniwiz.plugins.webrtc.NSCRTCRtpReceiver;
						public getStreams(): java.util.List<io.github.triniwiz.plugins.webrtc.NSCRTCMediaStream>;
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCRTCVideoTrack extends io.github.triniwiz.plugins.webrtc.NSCRTCMediaStreamTrack {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCRTCVideoTrack>;
						public getVideoTrack(): org.webrtc.VideoTrack;
						public stop(): void;
						public applyConstraints(param0: io.github.triniwiz.plugins.webrtc.NSCRTCMediaTrackConstraints, param1: io.github.triniwiz.plugins.webrtc.NSCRTCMediaStreamTrack.NSCRTCMediaStreamTrackListener): void;
						public constructor(param0: org.webrtc.MediaStreamTrack);
						public constructor(param0: org.webrtc.VideoTrack);
						public getSettings(): io.github.triniwiz.plugins.webrtc.NSCRTCMediaTrackSettings;
						public setEnabled(param0: boolean): void;
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCUtils {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCUtils>;
						public static getUUID(): string;
						public static getLongUUID(): java.lang.Long;
						public constructor();
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCVideoTrack extends io.github.triniwiz.plugins.webrtc.NSCRTCMediaStreamTrack {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCVideoTrack>;
						public getVideoTrack(): org.webrtc.VideoTrack;
						public constructor(param0: org.webrtc.MediaStreamTrack);
						public constructor(param0: org.webrtc.VideoTrack);
						public setEnabled(param0: boolean): void;
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCWebRTC {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCWebRTC>;
						public static WEBRTC_PERMISSIONS: native.Array<string>;
						public static WEBRTC_PERMISSIONS_REQUEST_CODE: number;
						public static Tag: string;
						public constructor(param0: globalAndroid.content.Context, param1: boolean, param2: boolean, param3: java.util.ArrayList<org.webrtc.PeerConnection.IceServer>);
						public createAnswerForOfferReceived(param0: org.webrtc.SessionDescription, param1: org.webrtc.MediaConstraints): void;
						public getRemoteMediaStream(param0: string): org.webrtc.MediaStream;
						public addLocalStream(param0: org.webrtc.MediaStream): void;
						public createCapturer(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC.Quality): io.github.triniwiz.plugins.webrtc.NSCWebRTCCapturer;
						public connect(): void;
						public disconnect(): void;
						public dataChannelSend(param0: string, param1: string, param2: io.github.triniwiz.plugins.webrtc.NSCWebRTC.DataChannelMessageType): void;
						public toggleMic(): void;
						public getListener(): io.github.triniwiz.plugins.webrtc.NSCWebRTCListener;
						public dataChannelCreate(param0: string): void;
						public speakerEnabled(param0: boolean): void;
						public toggleSpeaker(): void;
						public addRemoteStream(param0: org.webrtc.MediaStream): void;
						public handleAnswerReceived(param0: org.webrtc.SessionDescription): void;
						public getLocalMediaStream(param0: string): org.webrtc.MediaStream;
						public static init(param0: globalAndroid.content.Context): void;
						public addIceCandidate(param0: org.webrtc.IceCandidate): void;
						public makeOffer(param0: org.webrtc.MediaConstraints): void;
						public switchCamera(param0: string): void;
						public static hasPermissions(param0: globalAndroid.content.Context): boolean;
						public getUserMedia(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC.Quality, param1: io.github.triniwiz.plugins.webrtc.NSCWebRTCListener.GetUserMediaListener): void;
						public micEnabled(param0: boolean): void;
						public setListener(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTCListener): void;
						public dataChannelClose(param0: string): void;
						public enableTrack(param0: string, param1: boolean): void;
						public static requestPermissions(param0: globalAndroid.content.Context): void;
					}
					export module NSCWebRTC {
						export class DataChannelMessageType {
							public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCWebRTC.DataChannelMessageType>;
							public static TEXT: io.github.triniwiz.plugins.webrtc.NSCWebRTC.DataChannelMessageType;
							public static BINARY: io.github.triniwiz.plugins.webrtc.NSCWebRTC.DataChannelMessageType;
							public static values(): native.Array<io.github.triniwiz.plugins.webrtc.NSCWebRTC.DataChannelMessageType>;
							public static valueOf(param0: string): io.github.triniwiz.plugins.webrtc.NSCWebRTC.DataChannelMessageType;
						}
						export class DataChannelState {
							public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCWebRTC.DataChannelState>;
							public static CONNECTING: io.github.triniwiz.plugins.webrtc.NSCWebRTC.DataChannelState;
							public static OPEN: io.github.triniwiz.plugins.webrtc.NSCWebRTC.DataChannelState;
							public static CLOSING: io.github.triniwiz.plugins.webrtc.NSCWebRTC.DataChannelState;
							public static CLOSED: io.github.triniwiz.plugins.webrtc.NSCWebRTC.DataChannelState;
							public static valueOf(param0: string): io.github.triniwiz.plugins.webrtc.NSCWebRTC.DataChannelState;
							public static values(): native.Array<io.github.triniwiz.plugins.webrtc.NSCWebRTC.DataChannelState>;
						}
						export class MediaData {
							public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCWebRTC.MediaData>;
							public mediaSource: org.webrtc.MediaSource;
							public track: org.webrtc.MediaStreamTrack;
							public capturer: io.github.triniwiz.plugins.webrtc.NSCWebRTCCapturer;
							public constructor(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC, param1: org.webrtc.MediaSource, param2: org.webrtc.MediaStreamTrack, param3: io.github.triniwiz.plugins.webrtc.NSCWebRTCCapturer);
						}
						export class Quality {
							public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCWebRTC.Quality>;
							public static MAX_480P: io.github.triniwiz.plugins.webrtc.NSCWebRTC.Quality;
							public static MAX_720P: io.github.triniwiz.plugins.webrtc.NSCWebRTC.Quality;
							public static MAX_1080P: io.github.triniwiz.plugins.webrtc.NSCWebRTC.Quality;
							public static MAX_2160P: io.github.triniwiz.plugins.webrtc.NSCWebRTC.Quality;
							public static HIGHEST: io.github.triniwiz.plugins.webrtc.NSCWebRTC.Quality;
							public static LOWEST: io.github.triniwiz.plugins.webrtc.NSCWebRTC.Quality;
							public static valueOf(param0: string): io.github.triniwiz.plugins.webrtc.NSCWebRTC.Quality;
							public static values(): native.Array<io.github.triniwiz.plugins.webrtc.NSCWebRTC.Quality>;
						}
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCWebRTCCapturer {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCWebRTCCapturer>;
						public hasPermission(param0: globalAndroid.content.Context): boolean;
						public constructor(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC, param1: org.webrtc.CameraVideoCapturer);
						public startVideo(param0: globalAndroid.content.Context): void;
						public toggleCamera(): void;
						public stopVideo(): void;
						public setFormat(param0: org.webrtc.CameraEnumerationAndroid.CaptureFormat): void;
						public setVideoSource(param0: org.webrtc.VideoSource): void;
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCWebRTCEglUtils {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCWebRTCEglUtils>;
						public static getRootEglBaseContext(): org.webrtc.EglBase.Context;
						public static getRootEglBase(): org.webrtc.EglBase;
						public constructor();
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCWebRTCListener {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCWebRTCListener>;
						/**
						 * Constructs a new instance of the io.github.triniwiz.plugins.webrtc.NSCWebRTCListener interface with the provided implementation. An empty constructor exists calling super() when extending the interface class.
						 */
						public constructor(implementation: {
							webRTCClientDidReceiveError(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC, param1: string): void;
							webRTCClientStartCallWithSdp(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC, param1: org.webrtc.SessionDescription): void;
							webRTCClientDataChannelStateChanged(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC, param1: string, param2: org.webrtc.DataChannel.State): void;
							webRTCClientDataChannelMessageType(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC, param1: string, param2: string, param3: io.github.triniwiz.plugins.webrtc.NSCWebRTC.DataChannelMessageType): void;
							webRTCClientOnRemoveStream(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC, param1: org.webrtc.MediaStream): void;
							webRTCClientDidReceiveStream(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC, param1: org.webrtc.MediaStream): void;
							webRTCClientDidGenerateIceCandidate(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC, param1: org.webrtc.IceCandidate): void;
							webRTCClientOnRenegotiationNeeded(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC): void;
							webRTCClientOnIceCandidatesRemoved(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC, param1: native.Array<org.webrtc.IceCandidate>): void;
							webRTCClientOnIceConnectionChange(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC, param1: org.webrtc.PeerConnection.IceConnectionState): void;
							webRTCClientOnIceConnectionReceivingChange(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC, param1: boolean): void;
							webRTCClientOnIceGatheringChange(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC, param1: org.webrtc.PeerConnection.IceGatheringState): void;
							webRTCClientOnSignalingChange(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC, param1: org.webrtc.PeerConnection.SignalingState): void;
							webRTCClientOnCameraSwitchDone(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC, param1: boolean): void;
							webRTCClientOnCameraSwitchError(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC, param1: string): void;
						});
						public constructor();
						public webRTCClientDidGenerateIceCandidate(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC, param1: org.webrtc.IceCandidate): void;
						public webRTCClientDidReceiveStream(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC, param1: org.webrtc.MediaStream): void;
						public webRTCClientOnIceConnectionReceivingChange(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC, param1: boolean): void;
						public webRTCClientDataChannelMessageType(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC, param1: string, param2: string, param3: io.github.triniwiz.plugins.webrtc.NSCWebRTC.DataChannelMessageType): void;
						public webRTCClientOnRemoveStream(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC, param1: org.webrtc.MediaStream): void;
						public webRTCClientOnIceConnectionChange(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC, param1: org.webrtc.PeerConnection.IceConnectionState): void;
						public webRTCClientOnSignalingChange(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC, param1: org.webrtc.PeerConnection.SignalingState): void;
						public webRTCClientDidReceiveError(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC, param1: string): void;
						public webRTCClientDataChannelStateChanged(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC, param1: string, param2: org.webrtc.DataChannel.State): void;
						public webRTCClientOnCameraSwitchDone(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC, param1: boolean): void;
						public webRTCClientOnIceCandidatesRemoved(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC, param1: native.Array<org.webrtc.IceCandidate>): void;
						public webRTCClientOnRenegotiationNeeded(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC): void;
						public webRTCClientStartCallWithSdp(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC, param1: org.webrtc.SessionDescription): void;
						public webRTCClientOnIceGatheringChange(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC, param1: org.webrtc.PeerConnection.IceGatheringState): void;
						public webRTCClientOnCameraSwitchError(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC, param1: string): void;
					}
					export module NSCWebRTCListener {
						export class GetUserMediaListener {
							public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCWebRTCListener.GetUserMediaListener>;
							/**
							 * Constructs a new instance of the io.github.triniwiz.plugins.webrtc.NSCWebRTCListener$GetUserMediaListener interface with the provided implementation. An empty constructor exists calling super() when extending the interface class.
							 */
							public constructor(implementation: { webRTCClientOnGetUserMedia(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC, param1: org.webrtc.MediaStream): void; webRTCClientOnGetUserMediaDidReceiveError(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC, param1: string): void });
							public constructor();
							public webRTCClientOnGetUserMediaDidReceiveError(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC, param1: string): void;
							public webRTCClientOnGetUserMedia(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTC, param1: org.webrtc.MediaStream): void;
						}
					}
				}
			}
		}
	}
}

declare module io {
	export module github {
		export module triniwiz {
			export module plugins {
				export module webrtc {
					export class NSCWebRTCView {
						public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCWebRTCView>;
						public setSrcObject(param0: io.github.triniwiz.plugins.webrtc.NSCRTCMediaStreamTrack): void;
						public constructor(param0: globalAndroid.content.Context, param1: globalAndroid.util.AttributeSet);
						public setMirror(param0: boolean): void;
						public setScaling(param0: io.github.triniwiz.plugins.webrtc.NSCWebRTCView.Scaling): void;
						public setSrcObject(param0: io.github.triniwiz.plugins.webrtc.NSCRTCMediaStream): void;
						public setVideoTrack(param0: org.webrtc.VideoTrack): void;
						public setSrcObject(param0: org.webrtc.MediaStream): void;
						public setSrcObject(param0: org.webrtc.MediaStreamTrack): void;
						public clearSrcObject(): void;
					}
					export module NSCWebRTCView {
						export class Scaling {
							public static class: java.lang.Class<io.github.triniwiz.plugins.webrtc.NSCWebRTCView.Scaling>;
							public static FIT: io.github.triniwiz.plugins.webrtc.NSCWebRTCView.Scaling;
							public static FILL: io.github.triniwiz.plugins.webrtc.NSCWebRTCView.Scaling;
							public static NONE: io.github.triniwiz.plugins.webrtc.NSCWebRTCView.Scaling;
							public static values(): native.Array<io.github.triniwiz.plugins.webrtc.NSCWebRTCView.Scaling>;
							public static valueOf(param0: string): io.github.triniwiz.plugins.webrtc.NSCWebRTCView.Scaling;
						}
					}
				}
			}
		}
	}
}

//Generics information:
