import { TNSRTCSdpType } from './TNSRTCSdpType';

export class TNSRTCSessionDescription {

    private _sessionDescription;

    constructor(...args) {
        if (args.length === 1 && args[0] instanceof io.github.triniwiz.plugins.webrtc.NSCRTCSessionDescription) {
            this._sessionDescription = args[0];
        } else {
            const plain = args.length === 1 && args[0] && typeof args[0] === 'object';
            let type: TNSRTCSdpType = plain ? args[0].type : args[0];
            let sdp: string = plain ? args[0].sdp : args[1];
            let nativeType;
            switch (type) {
                case TNSRTCSdpType.ANSWER:
                    nativeType = io.github.triniwiz.plugins.webrtc.NSCRTCSdpType.ANSWER;
                    break;
                case TNSRTCSdpType.OFFER:
                    nativeType = io.github.triniwiz.plugins.webrtc.NSCRTCSdpType.OFFER;
                    break;
                case TNSRTCSdpType.PRANSWER:
                    nativeType = io.github.triniwiz.plugins.webrtc.NSCRTCSdpType.PRANSWER;
                    break;
                case TNSRTCSdpType.ROLLBACK:
                    nativeType = io.github.triniwiz.plugins.webrtc.NSCRTCSdpType.ROLLBACK;
                    break;
            }
            this._sessionDescription = new io.github.triniwiz.plugins.webrtc.NSCRTCSessionDescription(nativeType, sdp ?? '');
        }
    }

    public static fromNative(sdp) {
        return sdp ? new TNSRTCSessionDescription(sdp) : null;
    }

    public get type(): TNSRTCSdpType {
        switch (this._sessionDescription.getType()) {
            case io.github.triniwiz.plugins.webrtc.NSCRTCSdpType.ANSWER:
                return TNSRTCSdpType.ANSWER;
            case io.github.triniwiz.plugins.webrtc.NSCRTCSdpType.OFFER:
                return TNSRTCSdpType.OFFER;
            case io.github.triniwiz.plugins.webrtc.NSCRTCSdpType.PRANSWER:
                return TNSRTCSdpType.PRANSWER;
            case io.github.triniwiz.plugins.webrtc.NSCRTCSdpType.ROLLBACK:
                return TNSRTCSdpType.ROLLBACK;
            default:
                return null;
        }
    }

    public get sdp(): string {
        return this._sessionDescription.getSDP();
    }

    public toJSON(): string {
        return JSON.stringify({ type: this.type, sdp: this.sdp });
    }

    public get instance() {
        return this._sessionDescription;
    }

    public get android() {
        return this._sessionDescription.getSessionDescription();
    }

}
