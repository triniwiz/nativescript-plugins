import { TNSRTCRtpReceiver } from './TNSRTCRtpReceiver';
import { TNSRTCRtpSender } from './TNSRTCRtpSender';
import { TNSRTCRtpTransceiverBase } from '../base/TNSRTCRtpTransceiverBase';
import { TNSRTCRtpTransceiverDirection } from '../core/TNSRTCRtpTransceiverDirection';
import { toDomError } from './errors';

export class TNSRTCRtpTransceiver extends TNSRTCRtpTransceiverBase {
    private _transceiver: io.github.triniwiz.plugins.webrtc.NSCRTCRtpTransceiver;

    private constructor(transceiver) {
        super(transceiver);
        this._transceiver = transceiver;
    }

    public static fromNative(transceiver) {
        return transceiver ? new TNSRTCRtpTransceiver(transceiver) : null;
    }

    stop(): void {
        try {
            this._transceiver.stop();
        } catch (e) {
            throw toDomError(e, 'InvalidStateError');
        }
    }

    public get direction(): TNSRTCRtpTransceiverDirection {
        return this._transceiver.getDirection().getValue() as TNSRTCRtpTransceiverDirection;
    }

    /** `'stopped'` is not a valid direction to set. */
    public setDirection(direction: TNSRTCRtpTransceiverDirection): void {
        const native = io.github.triniwiz.plugins.webrtc.NSCRTCRtpTransceiverDirection.fromValue(direction);
        if (!native || native === io.github.triniwiz.plugins.webrtc.NSCRTCRtpTransceiverDirection.STOPPED) {
            throw new TypeError(`The provided value '${direction}' is not a valid enum value of type RTCRtpTransceiverDirection.`);
        }
        try {
            this._transceiver.setDirection(native);
        } catch (e) {
            throw toDomError(e, 'InvalidStateError');
        }
    }

    public get currentDirection(): TNSRTCRtpTransceiverDirection {
        const direction = this._transceiver.getCurrentDirection();
        return direction ? (direction.getValue() as TNSRTCRtpTransceiverDirection) : null;
    }

    public get mid(): string {
        return this._transceiver.getMid() ?? null;
    }

    public get receiver(): TNSRTCRtpReceiver {
        return TNSRTCRtpReceiver.fromNative(this._transceiver.getReceiver());
    }

    public get sender(): TNSRTCRtpSender {
        return TNSRTCRtpSender.fromNative(this._transceiver.getSender());
    }

    public get stopped(): boolean {
        return this._transceiver.getStopped();
    }

    public get instance() {
        return this._transceiver;
    }

    public get android() {
        return this._transceiver.getRtpTransceiver();
    }
}
