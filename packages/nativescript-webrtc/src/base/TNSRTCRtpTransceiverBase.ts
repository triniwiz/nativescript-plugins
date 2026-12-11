import { TNSRTCRtpTransceiverDirection } from '../core/TNSRTCRtpTransceiverDirection';
import { TNSRTCRtpReceiverBase } from './TNSRTCRtpReceiverBase';
import { TNSRTCRtpSenderBase } from './TNSRTCRtpSenderBase';

export abstract class TNSRTCRtpTransceiverBase {
    constructor(transceiver) {
    }

    public abstract direction: TNSRTCRtpTransceiverDirection;

    public abstract currentDirection: TNSRTCRtpTransceiverDirection;

    public abstract mid: string;

    public abstract receiver: TNSRTCRtpReceiverBase;

    public abstract sender: TNSRTCRtpSenderBase;


    public abstract stopped: boolean;

    public abstract stop(): void;
}
