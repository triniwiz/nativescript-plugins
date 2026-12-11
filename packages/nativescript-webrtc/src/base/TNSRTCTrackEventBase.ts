import { TNSRTCMediaStreamTrackBase } from './TNSRTCMediaStreamTrackBase';
import { TNSRTCMediaStreamBase } from './TNSRTCMediaStreamBase';
import { TNSRTCRtpReceiverBase } from './TNSRTCRtpReceiverBase';
import { TNSRTCRtpTransceiverBase } from './TNSRTCRtpTransceiverBase';

export abstract class TNSRTCTrackEventBase {
    abstract mediaTrack: TNSRTCMediaStreamTrackBase;
    abstract transceiver: TNSRTCRtpTransceiverBase;
    abstract receiver?: TNSRTCRtpReceiverBase;
    abstract streams?: Array<TNSRTCMediaStreamBase>;

    constructor(event) {
    }
}
