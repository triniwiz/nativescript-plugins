import { TNSRTCSdpType } from './TNSRTCSdpType';

function toNativeType(type: TNSRTCSdpType | string): NSCRTCSdpType {
    switch (type) {
        case TNSRTCSdpType.ANSWER:
            return NSCRTCSdpType.ANSWER;
        case TNSRTCSdpType.OFFER:
            return NSCRTCSdpType.OFFER;
        case TNSRTCSdpType.PRANSWER:
            return NSCRTCSdpType.PRANSWER;
        case TNSRTCSdpType.ROLLBACK:
            return NSCRTCSdpType.ROLLBACK;
        default:
            return undefined;
    }
}

export class TNSRTCSessionDescription {

    private _sessionDescription: NSCRTCSessionDescription;

    /** `(type, sdp)`, `({ type, sdp })` or a native NSCRTCSessionDescription. */
    constructor(...args) {
        if (args.length === 1 && args[0] instanceof NSCRTCSessionDescription) {
            this._sessionDescription = args[0];
        } else {
            const [type, sdp] = args.length === 1 ? [args[0]?.type, args[0]?.sdp] : args;
            this._sessionDescription = NSCRTCSessionDescription.alloc().initWithTypeDescription(toNativeType(type), sdp ?? '');
        }
    }


    public get type(): TNSRTCSdpType {
        switch (this._sessionDescription.type) {
            case NSCRTCSdpType.ANSWER:
                return TNSRTCSdpType.ANSWER;
            case NSCRTCSdpType.OFFER:
                return TNSRTCSdpType.OFFER;
            case NSCRTCSdpType.PRANSWER:
                return TNSRTCSdpType.PRANSWER;
            case NSCRTCSdpType.ROLLBACK:
                return TNSRTCSdpType.ROLLBACK;
            default:
                return null;
        }
    }

    public static fromNative(sdp) {
        return sdp ? new TNSRTCSessionDescription(sdp) : null;
    }

    public get sdp(): string {
        return this._sessionDescription.sdp;
    }

    public toJSON(): string {
        return this._sessionDescription.toJSON();
    }

    public get instance() {
        return this._sessionDescription;
    }

    public get ios() {
        return this._sessionDescription.sessionDescription;
    }

    public get android() {
        return null;
    }

}
