import { TNSRTCDTMFSenderBase } from './TNSRTCDTMFSenderBase';
import { TNSRTCMediaStreamTrackBase } from './TNSRTCMediaStreamTrackBase';
import { TNSRTCRtpParametersBase } from './TNSRTCRtpParametersBase';

export abstract class TNSRTCRtpSenderBase {
    constructor(sender) {
    }

    public abstract dtmf: TNSRTCDTMFSenderBase;

    public abstract id: string;

    public abstract dispose(): void;

    public abstract track: TNSRTCMediaStreamTrackBase;

    public abstract parameters: TNSRTCRtpParametersBase;

    public abstract replaceTrack(track: TNSRTCMediaStreamTrackBase): void ;
}
