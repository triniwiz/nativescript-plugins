import { TNSRTCDataChannelEventBase } from '../base/TNSRTCDataChannelEventBase';
import { TNSRTCDataChannel } from './TNSRTCDataChannel';

export class TNSRTCDataChannelEvent extends TNSRTCDataChannelEventBase {
    private _event;
    private _channel: TNSRTCDataChannel;

    constructor(event) {
        super(event);
        this._event = event;
        this._channel = TNSRTCDataChannel.fromNative(event.channel);
    }

    public get channel(): TNSRTCDataChannel {
        return this._channel;
    }

    public static fromNative(event) {
        return event ? new TNSRTCDataChannelEvent(event) : null;
    }
}
