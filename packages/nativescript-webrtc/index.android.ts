import {
    Common,
    IceConnectionState,
    IceGatheringState,
    Quality,
    SignalingState,
    WebRTCDataChannelMessageType,
    WebRTCDataChannelState,
    WebRTCIceCandidate,
    WebRTCOptions,
    WebRTCSdp,
    WebRTCSdpType
} from './common';
import type { IceServer as IceServerOptions } from './common';

import { fromObject } from '@nativescript/core';
import { View } from '@nativescript/core';
import { TNSRTCMediaStream, TNSRTCMediaStreamTrack } from './android';
import { resolveViewSource } from './web/view-source';
import { Application, AndroidApplication, AndroidActivityResultEventData, AndroidActivityRequestPermissionsEventData, Utils } from '@nativescript/core';

export * from './android';
export * from './web';
export {
    IceConnectionState,
    IceServer,
    IceGatheringState,
    Quality,
    SignalingState,
    WebRTCDataChannelMessageType,
    WebRTCDataChannelState,
    WebRTCIceCandidate,
    WebRTCOptions,
    WebRTCSdp,
    WebRTCSdpType,
    WebRTCState
} from './common';

declare var co, org;

export function setZeroPlayoutDelay(enabled: boolean): boolean {
    return io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.setZeroPlayoutDelay(enabled);
}

export class WebRTC extends Common {
    private webrtc: any /* io.github.triniwiz.plugins.webrtc.NSCWebRTC */;

    constructor(
        options: WebRTCOptions = {enableAudio: true, enableVideo: true}
    ) {
        super();
        // NSCWebRTC only has the constructor that takes ICE servers, so fall back to the default STUN servers.
        const iceServers = options.iceServers && options.iceServers.length ? options.iceServers : this.defaultServers.map((url) => ({ url }) as IceServerOptions);
        const nativeIceServers = new java.util.ArrayList<any>();
        iceServers.forEach((iceServer) => {
            const server = org.webrtc.PeerConnection.IceServer.builder(iceServer.url);
            if (iceServer.username) {
                server.setUsername(iceServer.username);
            }
            if (iceServer.password) {
                server.setPassword(iceServer.password);
            }
            nativeIceServers.add(server.createIceServer());
        });

        this.webrtc = new io.github.triniwiz.plugins.webrtc.NSCWebRTC(
            Utils.android.getApplicationContext(),
            !!options.enableVideo,
            !!options.enableAudio,
            nativeIceServers
        );

        const ref = new WeakRef(this);
        this.webrtc.setListener(
            new io.github.triniwiz.plugins.webrtc.NSCWebRTCListener({
                webRTCClientDidReceiveError(param0: any, param1: string): void {
                    const owner = ref.get();
                    owner.notify({
                        eventName: 'webRTCClientDidReceiveError',
                        object: fromObject({
                            client: owner,
                            error: param1
                        })
                    });
                },
                webRTCClientStartCallWithSdp(param0: any, param1: any): void {
                    const owner = ref.get();
                    let type;
                    switch (param1.type) {
                        case org.webrtc.SessionDescription.Type.OFFER:
                            type = WebRTCSdpType.OFFER;
                            break;
                        case org.webrtc.SessionDescription.Type.PRANSWER:
                            type = WebRTCSdpType.PRANSWER;
                            break;
                        case org.webrtc.SessionDescription.Type.ANSWER:
                            type = WebRTCSdpType.ANSWER;
                            break;
                    }
                    owner.notify({
                        eventName: 'webRTCClientStartCallWithSdp',
                        object: fromObject({
                            client: owner,
                            sdp: param1.description,
                            type: type
                        })
                    });
                },
                webRTCClientDataChannelStateChanged(
                    param0: any,
                    param1: string,
                    param2: any
                ): void {
                    const owner = ref.get();
                    let state;
                    switch (param2) {
                        case org.webrtc.DataChannel.State.CONNECTING:
                            state = WebRTCDataChannelState.CONNECTING;
                            break;
                        case org.webrtc.DataChannel.State.CLOSED:
                            state = WebRTCDataChannelState.CLOSED;
                            break;
                        case org.webrtc.DataChannel.State.CLOSING:
                            state = WebRTCDataChannelState.CLOSING;
                            break;
                        case org.webrtc.DataChannel.State.OPEN:
                            state = WebRTCDataChannelState.OPEN;
                            break;
                    }
                    owner.notify({
                        eventName: 'webRTCClientDataChannelStateChanged',
                        object: fromObject({
                            client: owner,
                            name: param1,
                            state: state
                        })
                    });
                },
                webRTCClientDataChannelMessageType(
                    param0: any,
                    param1: string,
                    param2: string,
                    param3: any
                ): void {
                    const owner = ref.get();
                    let type;
                    switch (param3) {
                        case io.github.triniwiz.plugins.webrtc.NSCWebRTC.DataChannelMessageType.TEXT:
                            type = WebRTCDataChannelMessageType.TEXT;
                            break;
                        case io.github.triniwiz.plugins.webrtc.NSCWebRTC.DataChannelMessageType
                            .BINARY:
                            type = WebRTCDataChannelMessageType.BINARY;
                            break;
                    }
                    owner.notify({
                        eventName: 'webRTCClientDataChannelMessageType',
                        object: fromObject({
                            client: owner,
                            name: param1,
                            message: param2,
                            type: type
                        })
                    });
                },
                webRTCClientOnRemoveStream(param0: any, param1: any): void {
                    const owner = ref.get();
                    owner.notify({
                        eventName: 'webRTCClientOnRemoveStream',
                        object: fromObject({
                            client: owner,
                            stream: param1
                        })
                    });
                },
                webRTCClientDidReceiveStream(param0: any, param1: any): void {
                    // The Java listener reports the whole stream; keep emitting the event the iOS side uses.
                    const owner = ref.get();
                    owner.notify({
                        eventName: 'webRTCClientDidReceiveRemoteVideoTrackStream',
                        object: fromObject({
                            client: owner,
                            remoteVideoTrack: param1.videoTracks.size() > 0 ? param1.videoTracks.get(0) : null,
                            stream: param1
                        })
                    });
                },
                webRTCClientDidGenerateIceCandidate(param0: any, param1: any): void {
                    const owner = ref.get();
                    owner.notify({
                        eventName: 'webRTCClientDidGenerateIceCandidate',
                        object: fromObject({
                            client: owner,
                            iceCandidate: <WebRTCIceCandidate>{
                                sdp: param1.sdp,
                                sdpMid: param1.sdpMid,
                                sdpMLineIndex: param1.sdpMLineIndex,
                                serverUrl: param1.serverUrl
                            }
                        })
                    });
                },
                webRTCClientOnRenegotiationNeeded(param0: any): void {
                    const owner = ref.get();
                    owner.notify({
                        eventName: 'webRTCClientOnRenegotiationNeeded',
                        object: fromObject({
                            client: owner
                        })
                    });
                },
                webRTCClientOnIceCandidatesRemoved(
                    param0: any,
                    param1: any[]
                ): void {
                    const owner = ref.get();
                    owner.notify({
                        eventName: 'webRTCClientOnRenegotiationNeeded',
                        object: fromObject({
                            client: owner,
                            candidates: param1
                        })
                    });
                },
                webRTCClientOnIceConnectionChange(param0: any, param1: any): void {
                    const owner = ref.get();
                    let state;
                    switch (param1) {
                        case org.webrtc.PeerConnection.IceConnectionState.NEW:
                            state = IceConnectionState.NEW;
                            break;
                        case org.webrtc.PeerConnection.IceConnectionState.CHECKING:
                            state = IceConnectionState.CHECKING;
                            break;
                        case org.webrtc.PeerConnection.IceConnectionState.CONNECTED:
                            state = IceConnectionState.CONNECTED;
                            break;
                        case org.webrtc.PeerConnection.IceConnectionState.COMPLETED:
                            state = IceConnectionState.COMPLETED;
                            break;
                        case org.webrtc.PeerConnection.IceConnectionState.FAILED:
                            state = IceConnectionState.FAILED;
                            break;
                        case org.webrtc.PeerConnection.IceConnectionState.DISCONNECTED:
                            state = IceConnectionState.DISCONNECTED;
                            break;
                        case org.webrtc.PeerConnection.IceConnectionState.CLOSED:
                            state = IceConnectionState.CLOSED;
                            break;
                    }
                    owner.notify({
                        eventName: 'webRTCClientOnIceConnectionChange',
                        object: fromObject({
                            client: owner,
                            state: state
                        })
                    });
                },
                webRTCClientOnIceConnectionReceivingChange(
                    param0: any,
                    param1: boolean
                ): void {
                    const owner = ref.get();
                    owner.notify({
                        eventName: 'webRTCClientOnIceConnectionReceivingChange',
                        object: fromObject({
                            client: owner,
                            change: param1
                        })
                    });
                },
                webRTCClientOnIceGatheringChange(param0: any, param1: any): void {
                    const owner = ref.get();
                    let state;
                    switch (param1) {
                        case org.webrtc.PeerConnection.IceGatheringState.NEW:
                            state = IceGatheringState.NEW;
                            break;
                        case org.webrtc.PeerConnection.IceGatheringState.GATHERING:
                            state = IceGatheringState.GATHERING;
                            break;
                        case org.webrtc.PeerConnection.IceGatheringState.COMPLETE:
                            state = IceGatheringState.COMPLETE;
                            break;
                    }
                    owner.notify({
                        eventName: 'webRTCClientOnIceGatheringChange',
                        object: fromObject({
                            client: owner,
                            state: state
                        })
                    });
                },
                webRTCClientOnSignalingChange(param0: any, param1: any): void {
                    const owner = ref.get();
                    let state;
                    switch (param0) {
                        case org.webrtc.PeerConnection.SignalingState.CLOSED:
                            state = SignalingState.CLOSED;
                            break;
                        case org.webrtc.PeerConnection.SignalingState.HAVE_LOCAL_OFFER:
                            state = SignalingState.HAVE_LOCAL_OFFER;
                            break;
                        case org.webrtc.PeerConnection.SignalingState.HAVE_LOCAL_PRANSWER:
                            state = SignalingState.HAVE_LOCAL_PRANSWER;
                            break;
                        case org.webrtc.PeerConnection.SignalingState.HAVE_REMOTE_OFFER:
                            state = SignalingState.HAVE_REMOTE_OFFER;
                            break;
                        case org.webrtc.PeerConnection.SignalingState.HAVE_REMOTE_PRANSWER:
                            state = SignalingState.HAVE_REMOTE_PRANSWER;
                            break;
                        case org.webrtc.PeerConnection.SignalingState.STABLE:
                            state = SignalingState.STABLE;
                            break;
                    }

                    owner.notify({
                        eventName: 'webRTCClientOnIceGatheringChange',
                        object: fromObject({
                            client: owner,
                            state: state
                        })
                    });
                },
                webRTCClientOnCameraSwitchDone(param0: any, param1: boolean): void {
                    const owner = ref.get();
                    owner.notify({
                        eventName: 'webRTCClientOnCameraSwitchDone',
                        object: fromObject({
                            client: owner,
                            done: param1
                        })
                    });
                },
                webRTCClientOnCameraSwitchError(param0: any, param1: string): void {
                    const owner = ref.get();
                    owner.notify({
                        eventName: 'webRTCClientOnCameraSwitchError',
                        object: fromObject({
                            client: owner,
                            message: param1
                        })
                    });
                }
            })
        );
    }

    private static PERMISSION_REQUEST_CODE = 0x5752; // 'WR'

    public static requestPermissions(explanation?: string): Promise<any> {
        if (WebRTC.hasPermissions()) {
            return Promise.resolve();
        }
        return new Promise<void>((resolve, reject) => {
            const activity = Application.android.foregroundActivity || Application.android.startActivity;
            if (!activity) {
                reject(new Error('No activity available to request permissions.'));
                return;
            }
            const onResult = (args: AndroidActivityRequestPermissionsEventData) => {
                if (args.requestCode !== WebRTC.PERMISSION_REQUEST_CODE) {
                    return;
                }
                Application.android.off(AndroidApplication.activityRequestPermissionsEvent, onResult);
                if (WebRTC.hasPermissions()) {
                    resolve();
                } else {
                    reject(new Error(explanation || 'Camera and microphone permissions are required.'));
                }
            };
            Application.android.on(AndroidApplication.activityRequestPermissionsEvent, onResult);
            const permissions = Array.create(java.lang.String, 2);
            permissions[0] = android.Manifest.permission.CAMERA;
            permissions[1] = android.Manifest.permission.RECORD_AUDIO;
            androidx.core.app.ActivityCompat.requestPermissions(activity, permissions, WebRTC.PERMISSION_REQUEST_CODE);
        });
    }

    public static hasPermissions(): boolean {
        const context = Utils.android.getApplicationContext();
        const granted = android.content.pm.PackageManager.PERMISSION_GRANTED;
        return (
            androidx.core.content.ContextCompat.checkSelfPermission(context, android.Manifest.permission.CAMERA) === granted &&
            androidx.core.content.ContextCompat.checkSelfPermission(context, android.Manifest.permission.RECORD_AUDIO) === granted
        );
    }

    private static _callbackFn(args: AndroidActivityResultEventData) {
        io.github.triniwiz.plugins.webrtc.NSCRTCApplicationHelper.getInstance().handleResult(args.requestCode, args.resultCode, args.intent);
    }

    private static callback: any;

    public static init(): void {
        io.github.triniwiz.plugins.webrtc.NSCWebRTC.init(Utils.android.getApplicationContext());
        if (!this.callback) {
            this.callback = this._callbackFn.bind(this);
        }
        Application.android.off(AndroidApplication.activityResultEvent, this.callback);
        Application.android.on(AndroidApplication.activityResultEvent, this.callback);
    }

    public dataChannelSend(
        name: string,
        data: string,
        type: WebRTCDataChannelMessageType
    ) {
        let nativeType;
        switch (type) {
            case WebRTCDataChannelMessageType.BINARY:
                nativeType =
                    io.github.triniwiz.plugins.webrtc.NSCWebRTC.DataChannelMessageType.BINARY;
                break;
            case WebRTCDataChannelMessageType.TEXT:
                nativeType =
                    io.github.triniwiz.plugins.webrtc.NSCWebRTC.DataChannelMessageType.TEXT;
                break;
        }
        this.webrtc.dataChannelSend(name, data, nativeType);
    }

    public dataChannelClose(name: string) {
        this.webrtc.dataChannelClose(name);
    }

    public dataChannelCreate(name: string) {
        this.webrtc.dataChannelCreate(name);
    }

    public switchCamera(trackId: string) {
        this.webrtc.switchCamera(trackId);
    }

    public handleAnswerReceived(answer: WebRTCSdp) {
        let nativeType;
        switch (answer.type) {
            case WebRTCSdpType.ANSWER:
                nativeType = org.webrtc.SessionDescription.Type.ANSWER;
                break;
            case WebRTCSdpType.OFFER:
                nativeType = org.webrtc.SessionDescription.Type.OFFER;
                break;
            case WebRTCSdpType.PRANSWER:
                nativeType = org.webrtc.SessionDescription.Type.PRANSWER;
                break;
        }
        const sdp = new org.webrtc.SessionDescription(nativeType, answer.sdp);
        this.webrtc.handleAnswerReceived(sdp);
    }

    public connect(): void {
        if (!this.webrtc) return;
        this.webrtc.connect();
    }

    public disconnect(): void {
        if (this.webrtc) {
            this.webrtc.disconnect();
        }
    }

    public micEnabled(enabled: boolean) {
        this.webrtc.micEnabled(enabled);
    }

    public toggleMic(): void {
        this.webrtc.toggleMic();
    }

    public speakerEnabled(enabled: boolean) {
        this.webrtc.speakerEnabled(enabled);
    }

    public createAnswerForOfferReceived(sdp: WebRTCSdp) {
        const nativeSdp = new org.webrtc.SessionDescription(
            org.webrtc.SessionDescription.Type.OFFER,
            sdp.sdp
        );
        this.webrtc.createAnswerForOfferReceived(
            nativeSdp,
            new org.webrtc.MediaConstraints()
        );
    }

    public makeOffer() {
        if (this.webrtc != null) {
            this.webrtc.makeOffer(new org.webrtc.MediaConstraints());
        }
    }

    public addLocalStream(stream: any) {
        this.webrtc.addLocalStream(stream);
    }

    public addIceCandidate(iceCandidate: WebRTCIceCandidate) {
        const candidate = new org.webrtc.IceCandidate(
            iceCandidate.sdpMid,
            iceCandidate.sdpMLineIndex,
            iceCandidate.sdp
        );
        this.webrtc.addIceCandidate(candidate);
    }

    public enableTrack(trackId: string, enable: boolean) {
        this.webrtc.enableTrack(trackId, enable);
    }

    public getUserMedia(quality?: Quality): Promise<any> {
        return new Promise((resolve, reject) => {
            let nativeQuality = io.github.triniwiz.plugins.webrtc.NSCWebRTC.Quality.LOWEST;
            switch (quality) {
                case Quality.HIGHEST:
                    nativeQuality = io.github.triniwiz.plugins.webrtc.NSCWebRTC.Quality.HIGHEST;
                    break;
                case Quality.MAX_480P:
                    nativeQuality = io.github.triniwiz.plugins.webrtc.NSCWebRTC.Quality.MAX_480P;
                    break;
                case Quality.MAX_720P:
                    nativeQuality = io.github.triniwiz.plugins.webrtc.NSCWebRTC.Quality.MAX_720P;
                    break;
                case Quality.MAX_1080P:
                    nativeQuality = io.github.triniwiz.plugins.webrtc.NSCWebRTC.Quality.MAX_1080P;
                    break;
                case Quality.MAX_2160P:
                    nativeQuality = io.github.triniwiz.plugins.webrtc.NSCWebRTC.Quality.MAX_2160P;
                    break;
                default:
                    nativeQuality = io.github.triniwiz.plugins.webrtc.NSCWebRTC.Quality.LOWEST;
                    break;
            }

            this.webrtc.getUserMedia(
                nativeQuality,
                new io.github.triniwiz.plugins.webrtc.NSCWebRTCListener.GetUserMediaListener({
                    webRTCClientOnGetUserMedia(param0: any, param1: any): void {
                        resolve(param1);
                    },
                    webRTCClientOnGetUserMediaDidReceiveError(
                        param0: any,
                        param1: string
                    ): void {
                        reject(param1);
                    }
                })
            );
        });
    }
}

export enum TNSRTCScaling {
    FIT = 'fit',
    FILL = 'fill',
    NONE = 'none'
}

function toBoolean(value: any): boolean {
	return typeof value === 'string' ? value !== '' && value !== 'false' && value !== '0' : !!value;
}

export class WebRTCView extends View {
    private _stream: any;
    private _scaling;
    private _scalingValue: TNSRTCScaling = TNSRTCScaling.FIT;

    createNativeView(): any {
        return new io.github.triniwiz.plugins.webrtc.NSCWebRTCView(this._context, null);
    }

    initNativeView(): void {
        super.initNativeView();
        if (this.nativeView) {
            this.scaling = this._scalingValue;
        }
        if (this._mirror != null) this.mirror = this._mirror;
        if (this._srcObject) this.srcObject = this._srcObject;
    }

    private _mirror: boolean;
    private _srcObject: any = null;

    get mirror(): boolean {
        return !!this._mirror;
    }

    set mirror(mirror: boolean) {
        this._mirror = toBoolean(mirror);
        if (this.nativeView) {
            this.nativeView.setMirror(this._mirror);
        }
    }

    get scaling(): TNSRTCScaling {
        return this._scalingValue;
    }

    set scaling(scaling: TNSRTCScaling) {
        this._scalingValue = scaling;
        let nativeScaling = io.github.triniwiz.plugins.webrtc.NSCWebRTCView.Scaling.NONE;
        switch (scaling) {
            case TNSRTCScaling.FILL:
                nativeScaling = io.github.triniwiz.plugins.webrtc.NSCWebRTCView.Scaling.FILL;
                break;
            case TNSRTCScaling.FIT:
                nativeScaling = io.github.triniwiz.plugins.webrtc.NSCWebRTCView.Scaling.FIT;
                break;
            default:
                break;
        }

        if (this.nativeView) {
            this.nativeView.setScaling(nativeScaling);
        }
        this._scaling = nativeScaling;
    }

    set videoTrack(track: any) {
        if (this.nativeView) {
            this.nativeView.setVideoTrack(track);
        }
    }

    set stream(stream: any) {
        this._stream = stream;
        if (stream.videoTracks && stream.videoTracks.size() > 0) {
            this.videoTrack = stream.videoTracks.get(0);
        }
    }

    get srcObject(): any {
        return this._srcObject;
    }

    set srcObject(value: any) {
        this._srcObject = value ?? null;
        value = resolveViewSource(this, value, () => (this.srcObject = this._srcObject));
        if (!this.nativeView) return;
        if (value == null) {
            this.nativeView.clearSrcObject?.();
        } else if (value instanceof TNSRTCMediaStream || value instanceof TNSRTCMediaStreamTrack) {
            this.nativeView.setSrcObject(value.instance);
        } else if (value instanceof org.webrtc.MediaStream) {
            this.nativeView.setSrcObject(value);
        } else if (value instanceof io.github.triniwiz.plugins.webrtc.NSCRTCMediaStreamTrack) {
            this.nativeView.setSrcObject(value);
        } else if (value instanceof org.webrtc.MediaStreamTrack) {
            this.nativeView.setSrcObject(value);
        }
    }
}

