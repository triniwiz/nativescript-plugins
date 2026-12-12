import { TNSRTCRtpReceiverBase } from '../base/TNSRTCRtpReceiverBase';
import { TNSRTCMediaStreamTrack } from './TNSRTCMediaStreamTrack';
import { TNSRTCRtpCapabilities, TNSRTCRtpParameters } from './TNSRTCRtpParameters';
import { nativeCapabilities, nativeStats } from './utils';

export class TNSRTCRtpReceiver extends TNSRTCRtpReceiverBase {
    private _receiver: NSCRTCRtpReceiver;

    private constructor(receiver: NSCRTCRtpReceiver) {
        super(receiver);
        this._receiver = receiver;
    }

    public static fromNative(receiver: NSCRTCRtpReceiver) {
        return receiver ? new TNSRTCRtpReceiver(receiver) : null;
    }

    /** `null` for kinds other than 'audio' and 'video'. */
    public static getCapabilities(kind: 'audio' | 'video'): TNSRTCRtpCapabilities | null {
        if (kind !== 'audio' && kind !== 'video') return null;
        return nativeCapabilities(NSCRTCRtpReceiver.capabilitiesWithKind(kind));
    }

    getStats(): Promise<Array<Record<string, any>>> {
        return nativeStats((listener) => this._receiver.getStatsWithListener(listener));
    }

    get id(): string {
        return this._receiver.id;
    }

    get track(): TNSRTCMediaStreamTrack {
        return TNSRTCMediaStreamTrack.fromNative(this._receiver.track);
    }

    get parameters(): TNSRTCRtpParameters {
        return TNSRTCRtpParameters.fromNative(this._receiver.parameters);
    }

    get instance() {
        return this._receiver;
    }

    get ios() {
        return this._receiver.rtpReceiver;
    }

    get android() {
        return null;
    }
}
