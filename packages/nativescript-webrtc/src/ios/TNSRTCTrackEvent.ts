import { TNSRTCTrackEventBase } from '../base/TNSRTCTrackEventBase';
import { TNSRTCMediaStreamTrack } from './TNSRTCMediaStreamTrack';
import { TNSRTCRtpTransceiver } from './TNSRTCRtpTransceiver';
import { TNSRTCRtpReceiver } from './TNSRTCRtpReceiver';
import { TNSRTCMediaStream } from './TNSRTCMediaStream';

export class TNSRTCTrackEvent extends TNSRTCTrackEventBase {
    private _event: NSCRTCTrackEvent;
    private _mediaTrack: TNSRTCMediaStreamTrack;
    private _streams: TNSRTCMediaStream[];

    constructor(event: NSCRTCTrackEvent) {
        super(event);
        this._event = event;
        this._mediaTrack = TNSRTCMediaStreamTrack.fromNative(event.mediaTrack);
        this._streams = [];
        const nativeStreams = event.streams;
        const size = nativeStreams ? nativeStreams.count : 0;
        for (let i = 0; i < size; i++) {
            this._streams.push(TNSRTCMediaStream.fromNative(nativeStreams.objectAtIndex(i)));
        }
    }

    public get track(): TNSRTCMediaStreamTrack {
        return this._mediaTrack;
    }

    public get mediaTrack(): TNSRTCMediaStreamTrack {
        return this._mediaTrack;
    }

    public get transceiver(): TNSRTCRtpTransceiver {
        return TNSRTCRtpTransceiver.fromNative(this._event.transceiver);
    }

    public get receiver(): TNSRTCRtpReceiver {
        return TNSRTCRtpReceiver.fromNative(this._event.receiver);
    }

    public get streams(): Array<TNSRTCMediaStream> {
        return this._streams;
    }

    public static fromNative(event: NSCRTCTrackEvent) {
        return event ? new TNSRTCTrackEvent(event) : null;
    }
}
