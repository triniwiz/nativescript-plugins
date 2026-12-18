import { TNSRTCIceCandidateErrorEvent } from '../core/TNSRTCIceCandidateErrorEvent';
import { TNSRTCSessionDescription } from './TNSRTCSessionDescription';
import {
    TNSRTCConfiguration,
    TNSRTCDataChannel,
    TNSRTCDataChannelEvent,
    TNSRTCDataChannelInit,
    TNSRTCIceCandidate,
    TNSRTCIceServer,
    TNSRTCMediaConstraints,
    TNSRTCMediaStream,
    TNSRTCMediaStreamTrack,
    TNSRTCRtpReceiver,
    TNSRTCRtpSender,
    TNSRTCRtpTransceiver,
    TNSRTCTrackEvent
} from './';
import { TNSRTCPeerConnectionState } from '../core/TNSRTCPeerConnectionState';
import { TNSRTCRtpTransceiverDirection } from '../core/TNSRTCRtpTransceiverDirection';
import { Utils } from '@nativescript/core';
import { toDomError } from './errors';
import { statsListener } from './TNSRTCStats';

function toNativeConstraints(mediaConstraints?: TNSRTCMediaConstraints) {
    if (!mediaConstraints) return null;
    const constraints = new io.github.triniwiz.plugins.webrtc.NSCRTCMediaConstraints();
    for (const constraint of mediaConstraints.mandatory ?? []) {
        constraints.mandatory.add(new io.github.triniwiz.plugins.webrtc.NSCRTCMediaConstraints.KeyValue(constraint.key, String(constraint.value)));
    }
    for (const constraint of mediaConstraints.optional ?? []) {
        constraints.optional.add(new io.github.triniwiz.plugins.webrtc.NSCRTCMediaConstraints.KeyValue(constraint.key, String(constraint.value)));
    }
    return constraints;
}

function toStringList(values?: string[]) {
    const list = new java.util.ArrayList<string>();
    for (const value of values ?? []) {
        list.add(String(value));
    }
    return list;
}

function toList<T>(list: java.util.List<any>, wrap: (item: any) => T): T[] {
    const out: T[] = [];
    if (!list) return out;
    const size = list.size();
    for (let i = 0; i < size; i++) {
        out.push(wrap(list.get(i)));
    }
    return out;
}

export class TNSRTCPeerConnection {
    android: io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection;
    private _configuration: TNSRTCConfiguration;

    constructor(config?: TNSRTCConfiguration) {
        this._configuration = config instanceof TNSRTCConfiguration ? config : new TNSRTCConfiguration();
        this.android = new io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection(Utils.android.getApplicationContext(), this._configuration.instance);
    }

    public get localDescription(): TNSRTCSessionDescription {
        return TNSRTCSessionDescription.fromNative(this.android.getLocalDescription());
    }

    public get remoteDescription(): TNSRTCSessionDescription {
        return TNSRTCSessionDescription.fromNative(this.android.getRemoteDescription());
    }

    public get connectionState(): TNSRTCPeerConnectionState {
        switch (this.android.getConnectionState()) {
            case io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnectionState.CONNECTING:
                return TNSRTCPeerConnectionState.CONNECTING;
            case io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnectionState.CONNECTED:
                return TNSRTCPeerConnectionState.CONNECTED;
            case io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnectionState.DISCONNECTED:
                return TNSRTCPeerConnectionState.DISCONNECTED;
            case io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnectionState.CLOSED:
                return TNSRTCPeerConnectionState.CLOSED;
            case io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnectionState.FAILED:
                return TNSRTCPeerConnectionState.FAILED;
            default:
                return TNSRTCPeerConnectionState.NEW;
        }
    }

    public get iceConnectionState(): string {
        return this.android.getIceConnectionState();
    }

    public get iceGatheringState(): string {
        return this.android.getIceGatheringState();
    }

    public get signalingState(): string {
        return this.android.getSignalingState();
    }

    public onIceConnectionStateChange(callback: () => void): void {
        this.android.setOnIceConnectionChange(new io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnIceConnectionChangeListener({
            onChange(): void {
                callback();
            }
        }));
    }

    public onConnectionStateChange(callback: () => void): void {
        this.android.setOnConnectionStateChange(new io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnConnectionStateChangeListener({
            onChange(): void {
                callback();
            }
        }));
    }

    public onTrack(callback: (track: TNSRTCTrackEvent) => void): void {
        this.android.setOnTrackListener(new io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnTrackListener({
            onTrack(trackEvent): void {
                callback(TNSRTCTrackEvent.fromNative(trackEvent));
            }
        }));
    }

    public onRemoveTrackListener(callback: () => void): void {
        this.android.setOnRemoveTrackListener(new io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnRemoveTrackListener({
            onRemoveTrack(): void {
                callback();
            }
        }));
    }

    public onRemoveStream(callback: (stream: TNSRTCMediaStream) => void): void {
        this.android.setOnRemoveStreamListener(new io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnRemoveStreamListener({
            onRemoveStream(nativeStream): void {
                callback(TNSRTCMediaStream.fromNative(nativeStream));
            }
        }));
    }

    public onIceGatheringStateChange(callback: any): void {
        this.android.setOnIceGatheringStateChangeListener(new io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnIceGatheringStateChangeListener({
            onIceGatheringStateChange(): void {
                callback();
            }
        }));
    }

    public onAddStream(callback: (stream: TNSRTCMediaStream) => void): void {
        this.android.setOnAddStreamListener(new io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnAddStreamListener({
            onAddStream(nativeStream): void {
                callback(TNSRTCMediaStream.fromNative(nativeStream));
            }
        }));
    }

    public onNegotiationNeeded(callback: () => void): void {
        this.android.setOnNegotiationNeededListener(new io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnNegotiationNeededListener({
            onNegotiationNeeded(): void {
                callback();
            }
        }));
    }

    public onSignalingStateChange(callback: () => void): void {
        this.android.setOnSignalingStateChangeListener(new io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnSignalingStateChangeListener({
            onSignalingStateChange(): void {
                callback();
            }
        }));
    }

    public onIceCandidate(callback: (candidate: TNSRTCIceCandidate) => void): void {
        this.android.setOnIceCandidateListener(new io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnIceCandidateListener({
            onIceCandidate(nativeCandidate): void {
                callback(TNSRTCIceCandidate.fromNative(nativeCandidate));
            }
        }));
    }

    public onIceCandidateError(callback: (event: TNSRTCIceCandidateErrorEvent) => void): void {
        this.android.setOnIceCandidateErrorListener(
            callback
                ? new io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnIceCandidateErrorListener({
                      onIceCandidateError(address, port, url, errorCode, errorText): void {
                          callback({ address, port, url, errorCode, errorText });
                      },
                  })
                : null
        );
    }

    public onDataChannel(callback: (channel: TNSRTCDataChannelEvent) => void): any {
        this.android.setOnDataChannelListener(new io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.NSCOnDataChannelListener({
            onDataChannel(event): void {
                callback(TNSRTCDataChannelEvent.fromNative(event));
            }
        }));
    }


    public defaultIceServers(): Array<TNSRTCIceServer> {
        const nativeServers = this.android.getDefaultIceServers();
        const size = nativeServers.size();
        const servers: Array<TNSRTCIceServer> = [];
        for (let i = 0; i < size; i++) {
            const nativeServer = nativeServers.get(i);
            servers.push(new TNSRTCIceServer(nativeServer.getUrls() as any, nativeServer.getUsername(), nativeServer.getCredential()));
        }
        return servers;
    }

    public addIceCandidate(candidate: TNSRTCIceCandidate): Promise<void> {
        const value: any = candidate;
        const sdp = value instanceof TNSRTCIceCandidate ? value.sdp : value?.candidate ?? value?.sdp;
        if (!sdp) {
            // An empty candidate marks the end of candidates.
            return Promise.resolve();
        }
        const native = value instanceof TNSRTCIceCandidate ? value.instance : new TNSRTCIceCandidate(sdp, value.sdpMid ?? null, value.sdpMLineIndex ?? 0).instance;
        return new Promise((resolve, reject) => {
            this.android.addIceCandidate(native, new io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.CompletionListener({
                onSuccess(): void {
                    resolve();
                },
                onError(error: string): void {
                    reject(toDomError(error));
                }
            }));
        });
    }

    public addTrack(track: TNSRTCMediaStreamTrack, streamIds: Array<string> = []): TNSRTCRtpSender {
        try {
            return TNSRTCRtpSender.fromNative(this.android.addTrack(track.instance, toStringList(streamIds)));
        } catch (e) {
            throw toDomError(e);
        }
    }

    public removeTrack(sender: TNSRTCRtpSender): void {
        try {
            this.android.removeTrack(sender.instance);
        } catch (e) {
            throw toDomError(e);
        }
    }

    public addTransceiver(trackOrKind: TNSRTCMediaStreamTrack | 'audio' | 'video', init?: { direction?: TNSRTCRtpTransceiverDirection; streamIds?: string[] }): TNSRTCRtpTransceiver {
        let direction = null;
        if (init?.direction != null) {
            direction = io.github.triniwiz.plugins.webrtc.NSCRTCRtpTransceiverDirection.fromValue(init.direction);
            if (!direction || direction === io.github.triniwiz.plugins.webrtc.NSCRTCRtpTransceiverDirection.STOPPED) {
                throw new TypeError(`The provided value '${init.direction}' is not a valid enum value of type RTCRtpTransceiverDirection.`);
            }
        }
        if (!(trackOrKind instanceof TNSRTCMediaStreamTrack) && trackOrKind !== 'audio' && trackOrKind !== 'video') {
            throw new TypeError(`The provided value '${trackOrKind}' is not a valid media kind.`);
        }
        try {
            const streamIds = toStringList(init?.streamIds);
            const native =
                trackOrKind instanceof TNSRTCMediaStreamTrack
                    ? this.android.addTransceiver(trackOrKind.instance, direction, streamIds)
                    : this.android.addTransceiver(trackOrKind, direction, streamIds);
            return TNSRTCRtpTransceiver.fromNative(native);
        } catch (e) {
            throw toDomError(e);
        }
    }

    public close() {
        this.android.close();
    }

    public createDataChannel(label: string, channelInit: TNSRTCDataChannelInit = {}): TNSRTCDataChannel {
        const init = new io.github.triniwiz.plugins.webrtc.NSCRTCDataChannelInit();
        if (channelInit.id != null) {
            init.getInit().id = channelInit.id;
        }

        if (channelInit.maxPacketLifeTime != null) {
            init.getInit().maxRetransmitTimeMs = channelInit.maxPacketLifeTime;
        }

        if (channelInit.maxRetransmits != null) {
            init.getInit().maxRetransmits = channelInit.maxRetransmits;
        }

        if (channelInit.negotiate != null) {
            init.getInit().negotiated = channelInit.negotiate;
        }

        if (channelInit.protocol != null) {
            init.getInit().protocol = channelInit.protocol;
        }

        if (channelInit.ordered != null) {
            init.getInit().ordered = channelInit.ordered;
        }

        if (this.signalingState === 'closed') {
            throw toDomError('InvalidStateError: The RTCPeerConnection\'s signalingState is \'closed\'.');
        }
        const channel = this.android.createDataChannel(label, init);
        if (!channel) {
            throw toDomError('OperationError: Failed to create the data channel.');
        }
        return TNSRTCDataChannel.fromNative(channel);
    }

    private _createListener(resolve: (value: TNSRTCSessionDescription) => void, reject: (error: Error) => void) {
        return new io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.SdpCreateListener({
            onError(error: string): void {
                reject(toDomError(error));
            },
            onSuccess(sdp): void {
                resolve(TNSRTCSessionDescription.fromNative(sdp));
            }
        });
    }

    private _setListener(resolve: () => void, reject: (error: Error) => void) {
        return new io.github.triniwiz.plugins.webrtc.NSCRTCPeerConnection.SdpSetListener({
            onSuccess(): void {
                resolve();
            },
            onError(error: string): void {
                reject(toDomError(error));
            }
        });
    }

    /** Honours the OfferToReceiveAudio, OfferToReceiveVideo and IceRestart keys. */
    public createAnswer(mediaConstraints?: TNSRTCMediaConstraints): Promise<TNSRTCSessionDescription> {
        return new Promise((resolve, reject) => {
            this.android.createAnswer(toNativeConstraints(mediaConstraints), this._createListener(resolve, reject));
        });
    }

    /** Honours the OfferToReceiveAudio, OfferToReceiveVideo and IceRestart keys. */
    public createOffer(mediaConstraints?: TNSRTCMediaConstraints): Promise<TNSRTCSessionDescription> {
        return new Promise((resolve, reject) => {
            this.android.createOffer(toNativeConstraints(mediaConstraints), this._createListener(resolve, reject));
        });
    }

    /** Without a description, an offer or answer is created and set implicitly. */
    public setLocalDescription(sdp?: TNSRTCSessionDescription): Promise<any> {
        return new Promise<void>((resolve, reject) => {
            const native = sdp ? (sdp instanceof TNSRTCSessionDescription ? sdp : new TNSRTCSessionDescription(sdp)).instance : null;
            this.android.setLocalDescription(native, this._setListener(resolve, reject));
        });
    }

    public setRemoteDescription(sdp: TNSRTCSessionDescription): Promise<any> {
        if (!sdp) {
            return Promise.reject(new TypeError('A session description is required.'));
        }
        return new Promise<void>((resolve, reject) => {
            const native = (sdp instanceof TNSRTCSessionDescription ? sdp : new TNSRTCSessionDescription(sdp)).instance;
            this.android.setRemoteDescription(native, this._setListener(resolve, reject));
        });
    }

    public setConfiguration(config: TNSRTCConfiguration): void {
        const configuration = config instanceof TNSRTCConfiguration ? config : new TNSRTCConfiguration(config as any);
        try {
            this.android.setConfiguration(configuration.instance);
            this._configuration = configuration;
        } catch (e) {
            throw toDomError(e, 'InvalidModificationError');
        }
    }

    public restartIce(): void {
        this.android.restartIce();
    }

    public dispose() {
        this.android.dispose();
    }

    public getStats(): Promise<Array<Record<string, any>>> {
        return new Promise((resolve, reject) => {
            this.android.getStats(statsListener(resolve, reject));
        });
    }

    public getSenders(): TNSRTCRtpSender[] {
        return toList(this.android.getSenders(), (s) => TNSRTCRtpSender.fromNative(s));
    }

    public getReceivers(): TNSRTCRtpReceiver[] {
        return toList(this.android.getReceivers(), (r) => TNSRTCRtpReceiver.fromNative(r));
    }

    public getTransceivers(): TNSRTCRtpTransceiver[] {
        return toList(this.android.getTransceivers(), (t) => TNSRTCRtpTransceiver.fromNative(t));
    }

    public get instance() {
        return this.android;
    }
}
