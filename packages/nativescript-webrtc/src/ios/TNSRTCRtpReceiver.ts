import { TNSRTCRtpReceiverBase } from '../base/TNSRTCRtpReceiverBase';
import { TNSRTCMediaStreamTrack } from './TNSRTCMediaStreamTrack';
import { TNSRTCRtpParameters } from './TNSRTCRtpParameters';

export class TNSRTCRtpReceiver extends TNSRTCRtpReceiverBase {
    private _receiver: NSCRTCRtpReceiver;

    private constructor(receiver: NSCRTCRtpReceiver) {
        super(receiver);
        this._receiver = receiver;
    }

    public static fromNative(receiver: NSCRTCRtpReceiver) {
        return receiver ? new TNSRTCRtpReceiver(receiver) : null;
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
