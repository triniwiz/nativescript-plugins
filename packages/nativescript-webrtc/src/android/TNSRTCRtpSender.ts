import { TNSRTCDTMFSender } from './TNSRTCDTMFSender';
import { TNSRTCRtpParameters, TNSRTCRtpParametersData } from './TNSRTCRtpParameters';
import { TNSRTCRtpSenderBase } from '../base/TNSRTCRtpSenderBase';
import { TNSRTCMediaStreamTrack } from './TNSRTCMediaStreamTrack';
import { toDomError } from './errors';
import { statsListener } from './TNSRTCStats';
import { TNSRTCRtpCapabilities, capabilitiesFromJSON } from './TNSRTCRtpCapabilities';
import { Utils } from '@nativescript/core';

export class TNSRTCRtpSender extends TNSRTCRtpSenderBase {
    private _sender: io.github.triniwiz.plugins.webrtc.NSCRTCRtpSender;

    private constructor(sender) {
        super(sender);
        this._sender = sender;
    }

    public static fromNative(sender) {
        return sender ? new TNSRTCRtpSender(sender) : null;
    }

    static getCapabilities(kind: 'audio' | 'video'): TNSRTCRtpCapabilities | null {
        if (kind !== 'audio' && kind !== 'video') return null;
        return capabilitiesFromJSON(io.github.triniwiz.plugins.webrtc.NSCRTCRtpSender.getCapabilities(Utils.android.getApplicationContext(), kind));
    }

    getStats(): Promise<Array<Record<string, any>>> {
        return new Promise((resolve, reject) => {
            this._sender.getStats(statsListener(resolve, reject));
        });
    }

    get instance() {
        return this._sender;
    }

    get android() {
        return this._sender.getSender();
    }

    /** The native sender belongs to its peer connection. */
    dispose(): void {}

    replaceTrack(track: TNSRTCMediaStreamTrack | null): void {
        try {
            this._sender.replaceTrack(track ? track.instance : null);
        } catch (e) {
            throw toDomError(e, 'InvalidModificationError');
        }
    }

    public get dtmf(): TNSRTCDTMFSender {
        return TNSRTCDTMFSender.fromNative(this._sender.getDtmf());
    }

    public get id(): string {
        return this._sender.getId();
    }

    public get track(): TNSRTCMediaStreamTrack {
        return TNSRTCMediaStreamTrack.fromNative(this._sender.getTrack());
    }

    public get parameters(): TNSRTCRtpParameters {
        return TNSRTCRtpParameters.fromNative(this._sender.getParameters());
    }

    setParameters(parameters: TNSRTCRtpParameters | TNSRTCRtpParametersData): Promise<void> {
        try {
            const data = parameters instanceof TNSRTCRtpParameters ? parameters.data : parameters;
            this._sender.setParameters(JSON.stringify(data ?? {}));
            return Promise.resolve();
        } catch (e) {
            return Promise.reject(toDomError(e, 'InvalidModificationError'));
        }
    }
}
