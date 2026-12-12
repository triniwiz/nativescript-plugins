import { TNSRTCRtpReceiverBase } from '../base/TNSRTCRtpReceiverBase';
import { TNSRTCMediaStreamTrack } from './TNSRTCMediaStreamTrack';
import { TNSRTCMediaStream } from './TNSRTCMediaStream';
import { TNSRTCRtpParameters } from './TNSRTCRtpParameters';
import { statsListener } from './TNSRTCStats';
import { TNSRTCRtpCapabilities, capabilitiesFromJSON } from './TNSRTCRtpCapabilities';
import { Utils } from '@nativescript/core';

export class TNSRTCRtpReceiver extends TNSRTCRtpReceiverBase {
    private _receiver: io.github.triniwiz.plugins.webrtc.NSCRTCRtpReceiver;

    private constructor(receiver) {
        super(receiver);
        this._receiver = receiver;
    }

    public static fromNative(receiver) {
        return receiver ? new TNSRTCRtpReceiver(receiver) : null;
    }

    static getCapabilities(kind: 'audio' | 'video'): TNSRTCRtpCapabilities | null {
        if (kind !== 'audio' && kind !== 'video') return null;
        return capabilitiesFromJSON(io.github.triniwiz.plugins.webrtc.NSCRTCRtpReceiver.getCapabilities(Utils.android.getApplicationContext(), kind));
    }

    getStats(): Promise<Array<Record<string, any>>> {
        return new Promise((resolve, reject) => {
            this._receiver.getStats(statsListener(resolve, reject));
        });
    }

    get id(): string {
        return this._receiver.getId();
    }

    get track(): TNSRTCMediaStreamTrack {
        return TNSRTCMediaStreamTrack.fromNative(this._receiver.getTrack());
    }

    get streams(): TNSRTCMediaStream[] {
        const list = this._receiver.getStreams();
        const streams: TNSRTCMediaStream[] = [];
        const size = list.size();
        for (let i = 0; i < size; i++) {
            streams.push(TNSRTCMediaStream.fromNative(list.get(i)));
        }
        return streams;
    }

    get parameters(): TNSRTCRtpParameters {
        return TNSRTCRtpParameters.fromNative(this._receiver.getParameters());
    }

    get instance() {
        return this._receiver;
    }

    get android() {
        return this._receiver.getRtpReceiver();
    }
}
