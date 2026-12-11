import { TNSRTCSdpType } from './TNSRTCSdpType';

export class TNSRTCSessionDescription {

    private _sessionDescription;

    constructor(...args) {
        if (args.length === 1) {
            this._sessionDescription = args[0];
        } else {
            let type: TNSRTCSdpType = args[0];
            let sdp: string = args[1];
            let nativeType;
            switch (type) {
                case TNSRTCSdpType.ANSWER:
                    nativeType = NSCRTCSdpType.ANSWER;
                    break;
                case TNSRTCSdpType.OFFER:
                    nativeType = NSCRTCSdpType.OFFER;
                    break;
                case TNSRTCSdpType.PRANSWER:
                    nativeType = NSCRTCSdpType.PRANSWER;
                    break;
                case TNSRTCSdpType.ROLLBACK:
                    nativeType = NSCRTCSdpType.ROLLBACK;
                    break;
            }
            this._sessionDescription = NSCRTCSessionDescription.alloc().initWithTypeDescription(nativeType, sdp);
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
            default:
                return null;
        }
    }

    public static fromNative(sdp) {
        return new TNSRTCSessionDescription(sdp);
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

}
