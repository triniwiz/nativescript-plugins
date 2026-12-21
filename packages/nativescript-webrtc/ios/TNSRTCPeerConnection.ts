import { TNSRTCIceCandidateErrorEvent } from '../core/TNSRTCIceCandidateErrorEvent';
import { TNSRTCSessionDescription } from './TNSRTCSessionDescription';
import { TNSRTCPeerConnectionState } from './TNSRTCPeerConnectionState';
import { TNSRTCIceServer } from './TNSRTCIceServer';
import { TNSRTCIceCandidate } from './TNSRTCIceCandidate';
import { TNSRTCMediaStreamTrack } from './TNSRTCMediaStreamTrack';
import { TNSRTCDataChannelInit } from '../core/TNSRTCDataChannelInit';
import { TNSRTCDataChannel } from './TNSRTCDataChannel';
import { TNSRTCMediaConstraints } from '../core/TNSRTCMediaConstraints';
import { TNSRTCRtpTransceiverDirection } from '../core/TNSRTCRtpTransceiverDirection';
import { TNSRTCDataChannelEvent } from './TNSRTCDataChannelEvent';
import { TNSRTCMediaStream } from './TNSRTCMediaStream';
import { TNSRTCTrackEvent } from './TNSRTCTrackEvent';
import { TNSRTCRtpSender } from './TNSRTCRtpSender';
import { TNSRTCRtpReceiver } from './TNSRTCRtpReceiver';
import { TNSRTCRtpTransceiver } from './TNSRTCRtpTransceiver';
import { TNSRTCConfiguration } from './TNSRTCConfiguration';
import { domError, nativeStats, toDomError } from './utils';

/** `undefined` keeps W3C defaults; otherwise OfferToReceiveAudio/Video default to true on the native side. */
function toNativeConstraints(mediaConstraints?: TNSRTCMediaConstraints): NSCRTCMediaConstraints {
    if (mediaConstraints == null) return null;
    const constraints = NSCRTCMediaConstraints.new();
    const pairs = (list: TNSRTCMediaConstraints['mandatory']) => NSArray.arrayWithArray((list ?? []).map((c) => NSCRTCKeyValue.alloc().initWithKeyValue(c.key, String(c.value))));
    constraints.mandatory = pairs(mediaConstraints.mandatory);
    constraints.optional = pairs(mediaConstraints.optional);
    return constraints;
}

function toArray<T, R>(list: NSArray<T>, map: (item: T) => R): R[] {
    const out: R[] = [];
    const size = list ? list.count : 0;
    for (let i = 0; i < size; i++) {
        out.push(map(list.objectAtIndex(i)));
    }
    return out;
}

function toSessionDescription(sdp: TNSRTCSessionDescription | { type: string; sdp: string }): TNSRTCSessionDescription {
    return sdp instanceof TNSRTCSessionDescription ? sdp : new TNSRTCSessionDescription(sdp);
}

export class TNSRTCPeerConnection {
    ios: NSCRTCPeerConnection;

    constructor(config?: TNSRTCConfiguration) {
        const configuration = config && config instanceof TNSRTCConfiguration ? config : new TNSRTCConfiguration();
        this.ios = NSCRTCPeerConnection.alloc().initWithConfig(configuration.instance);
        if (!this.ios) {
            throw domError('InvalidAccessError', 'The configuration is not valid');
        }
    }

    public get instance() {
        return this.ios;
    }

    public get android() {
        return null;
    }

    public get localDescription(): TNSRTCSessionDescription {
        return TNSRTCSessionDescription.fromNative(this.ios.localDescription);
    }

    public get remoteDescription(): TNSRTCSessionDescription {
        return TNSRTCSessionDescription.fromNative(this.ios.remoteDescription);
    }

    public get connectionState(): TNSRTCPeerConnectionState {
        switch (this.ios.connectionState) {
            case NSCRTCPeerConnectionState.NEW:
                return TNSRTCPeerConnectionState.NEW;
            case NSCRTCPeerConnectionState.CONNECTING:
                return TNSRTCPeerConnectionState.CONNECTING;
            case NSCRTCPeerConnectionState.CONNECTED:
                return TNSRTCPeerConnectionState.CONNECTED;
            case NSCRTCPeerConnectionState.DISCONNECTED:
                return TNSRTCPeerConnectionState.DISCONNECTED;
            case NSCRTCPeerConnectionState.CLOSED:
                return TNSRTCPeerConnectionState.CLOSED;
            case NSCRTCPeerConnectionState.FAILED:
                return TNSRTCPeerConnectionState.FAILED;
            default:
                return TNSRTCPeerConnectionState.NEW;
        }
    }

    public get iceConnectionState(): string {
        return this.ios.iceConnectionState;
    }

    public get iceGatheringState(): string {
        return this.ios.iceGatheringState;
    }

    public get signalingState(): string {
        return this.ios.signalingState;
    }

    public onConnectionStateChange(callback: () => void): void {
        this.ios.onConnectionStateChange(callback ? () => callback() : null);
    }

    public onIceConnectionStateChange(callback: () => void): void {
        this.ios.onIceConnectionStateChange(callback ? () => callback() : null);
    }

    public onTrack(callback: (track: TNSRTCTrackEvent) => void): void {
        this.ios.onTrack(callback ? (event) => callback(TNSRTCTrackEvent.fromNative(event)) : null);
    }

    public onRemoveTrackListener(callback: () => void): void {
        this.ios.onRemoveTrack(callback ? () => callback() : null);
    }

    public onRemoveStream(callback: (stream: TNSRTCMediaStream) => void): void {
        this.ios.onRemoveStream(callback ? (nativeStream) => callback(TNSRTCMediaStream.fromNative(nativeStream)) : null);
    }

    public onIceGatheringStateChange(callback: any): void {
        this.ios.onIceGatheringStateChange(callback ? () => callback() : null);
    }

    public onAddStream(callback: (stream: TNSRTCMediaStream) => void): void {
        this.ios.onAddStream(callback ? (nativeStream) => callback(TNSRTCMediaStream.fromNative(nativeStream)) : null);
    }

    public onNegotiationNeeded(callback: () => void): void {
        this.ios.onNegotiationNeeded(callback ? () => callback() : null);
    }

    public onSignalingStateChange(callback: () => void): void {
        this.ios.onSignalingStateChange(callback ? () => callback() : null);
    }

    public onIceCandidate(callback: (candidate: TNSRTCIceCandidate) => void): void {
        this.ios.onIceCandidate(callback ? (nativeCandidate) => callback(TNSRTCIceCandidate.fromNative(nativeCandidate)) : null);
    }

    public onIceCandidateError(callback: (event: TNSRTCIceCandidateErrorEvent) => void): void {
        this.ios.onIceCandidateError(callback ? (address, port, url, errorCode, errorText) => callback({ address, port, url, errorCode, errorText }) : null);
    }

    public onDataChannel(callback: (channel: TNSRTCDataChannelEvent) => void): any {
        this.ios.onDataChannel(callback ? (event) => callback(TNSRTCDataChannelEvent.fromNative(event)) : null);
    }

    public defaultIceServers(): Array<TNSRTCIceServer> {
        return toArray(this.ios.defaultIceServers, (server) => new TNSRTCIceServer(toArray(server.urls, (url) => url), server.username, server.credential));
    }

    /** Resolves immediately for an empty (end-of-candidates) candidate. */
    public addIceCandidate(candidate: TNSRTCIceCandidate): Promise<void> {
        const c = candidate instanceof TNSRTCIceCandidate ? candidate : TNSRTCIceCandidate.fromNative(candidate);
        if (!c || !c.sdp) {
            return Promise.resolve();
        }
        return new Promise((resolve, reject) => {
            this.ios.addIceCandidateWithCandidateListener(c.instance, (error) => {
                if (error) {
                    reject(toDomError(error));
                } else {
                    resolve();
                }
            });
        });
    }

    private _checkOpen(method: string) {
        if (this.ios.signalingState === 'closed') {
            throw domError('InvalidStateError', `Failed to execute '${method}' on 'RTCPeerConnection': The RTCPeerConnection's signalingState is 'closed'.`);
        }
    }

    public addTrack(track: TNSRTCMediaStreamTrack, streamIds: Array<string> = []): TNSRTCRtpSender {
        this._checkOpen('addTrack');
        const sender = this.ios.addTrackWithTrackStreamIds(track.instance, streamIds as any);
        if (!sender) {
            throw domError('InvalidAccessError', 'A sender already exists for the track.');
        }
        return TNSRTCRtpSender.fromNative(sender);
    }

    public removeTrack(sender: TNSRTCRtpSender): void {
        this._checkOpen('removeTrack');
        this.ios.removeTrackWithSender(sender.instance);
    }

    public addTransceiver(trackOrKind: TNSRTCMediaStreamTrack | 'audio' | 'video', init?: { direction?: TNSRTCRtpTransceiverDirection; streamIds?: string[] }): TNSRTCRtpTransceiver {
        this._checkOpen('addTransceiver');
        const direction = init?.direction ?? null;
        const streamIds = init?.streamIds ?? null;
        let transceiver: NSCRTCRtpTransceiver;
        if (trackOrKind instanceof TNSRTCMediaStreamTrack) {
            transceiver = this.ios.addTransceiverWithTrackDirectionStreamIds(trackOrKind.instance, direction, streamIds as any);
        } else {
            if (trackOrKind !== 'audio' && trackOrKind !== 'video') {
                throw new TypeError(`The provided value '${trackOrKind}' is not a valid enum value of type MediaStreamTrackKind.`);
            }
            transceiver = this.ios.addTransceiverWithKindDirectionStreamIds(trackOrKind, direction, streamIds as any);
        }
        if (!transceiver) {
            throw domError('InvalidAccessError', 'Failed to add the transceiver.');
        }
        return TNSRTCRtpTransceiver.fromNative(transceiver);
    }

    public getSenders(): TNSRTCRtpSender[] {
        return toArray(this.ios.senders, (sender) => TNSRTCRtpSender.fromNative(sender));
    }

    public getReceivers(): TNSRTCRtpReceiver[] {
        return toArray(this.ios.receivers, (receiver) => TNSRTCRtpReceiver.fromNative(receiver));
    }

    public getTransceivers(): TNSRTCRtpTransceiver[] {
        return toArray(this.ios.transceivers, (transceiver) => TNSRTCRtpTransceiver.fromNative(transceiver));
    }

    public getStats(): Promise<Array<Record<string, any>>> {
        return nativeStats((listener) => this.ios.getStatsWithListener(listener));
    }

    public restartIce(): void {
        this.ios.restartIce();
    }

    public setConfiguration(config: TNSRTCConfiguration): void {
        this._checkOpen('setConfiguration');
        if (!this.ios.setConfigurationWithConfig(config.instance)) {
            throw domError('InvalidModificationError', 'The configuration could not be applied.');
        }
    }

    public close() {
        this.ios.close();
    }

    public createDataChannel(label: string, channelInit: TNSRTCDataChannelInit = {}): TNSRTCDataChannel {
        this._checkOpen('createDataChannel');
        const init = NSCRTCDataChannelInit.new();
        if (channelInit.id != null) {
            init.id = channelInit.id;
        }

        if (channelInit.maxPacketLifeTime != null) {
            init.maxPacketLifeTime = channelInit.maxPacketLifeTime;
        }

        if (channelInit.maxRetransmits != null) {
            init.maxRetransmits = channelInit.maxRetransmits;
        }

        if (channelInit.negotiate != null) {
            init.negotiated = channelInit.negotiate;
        }

        if (channelInit.protocol != null) {
            init.protocol = channelInit.protocol;
        }

        if (channelInit.ordered != null) {
            init.ordered = channelInit.ordered;
        }

        const channel = this.ios.createDataChannelWithLabelChannelInit(label, init);
        if (!channel) {
            throw domError('OperationError', 'Failed to create the data channel.');
        }
        return TNSRTCDataChannel.fromNative(channel);
    }

    public createAnswer(mediaConstraints?: TNSRTCMediaConstraints): Promise<TNSRTCSessionDescription> {
        return new Promise((resolve, reject) => {
            this.ios.createAnswerWithMediaConstraintsListener(toNativeConstraints(mediaConstraints), (sdp, error) => {
                if (error) {
                    reject(toDomError(error));
                } else {
                    resolve(TNSRTCSessionDescription.fromNative(sdp));
                }
            });
        });
    }

    public createOffer(mediaConstraints?: TNSRTCMediaConstraints): Promise<TNSRTCSessionDescription> {
        return new Promise((resolve, reject) => {
            this.ios.createOfferWithMediaConstraintsListener(toNativeConstraints(mediaConstraints), (sdp, error) => {
                if (error) {
                    reject(toDomError(error));
                } else {
                    resolve(TNSRTCSessionDescription.fromNative(sdp));
                }
            });
        });
    }

    public setLocalDescription(sdp: TNSRTCSessionDescription): Promise<any> {
        return new Promise((resolve, reject) => {
            this.ios.localDescriptionWithSdpListener(toSessionDescription(sdp).instance, (error) => {
                if (error) {
                    reject(toDomError(error));
                } else {
                    resolve(undefined);
                }
            });
        });
    }

    public setRemoteDescription(sdp: TNSRTCSessionDescription): Promise<any> {
        return new Promise((resolve, reject) => {
            this.ios.remoteDescriptionWithSdpListener(toSessionDescription(sdp).instance, (error) => {
                if (error) {
                    reject(toDomError(error));
                } else {
                    resolve(undefined);
                }
            });
        });
    }

    /** Closes the connection and drops every callback. */
    public dispose() {
        this.ios.close();
        this.ios.dispose();
    }

}
