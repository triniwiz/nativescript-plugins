import { TNSRTCRtpTransceiverBase } from '../base/TNSRTCRtpTransceiverBase';
import { TNSRTCRtpTransceiverDirection } from '../core/TNSRTCRtpTransceiverDirection';
import { TNSRTCRtpReceiver } from './TNSRTCRtpReceiver';
import { TNSRTCRtpSender } from './TNSRTCRtpSender';
import { TNSRTCRtpCodecCapability } from './TNSRTCRtpParameters';
import { toDomError } from './utils';

function fromNativeDirection(direction: NSCRTCRtpTransceiverDirection): TNSRTCRtpTransceiverDirection {
    switch (direction) {
        case NSCRTCRtpTransceiverDirection.INACTIVE:
            return TNSRTCRtpTransceiverDirection.INACTIVE;
        case NSCRTCRtpTransceiverDirection.RECV_ONLY:
            return TNSRTCRtpTransceiverDirection.RECV_ONLY;
        case NSCRTCRtpTransceiverDirection.SEND_ONLY:
            return TNSRTCRtpTransceiverDirection.SEND_ONLY;
        case NSCRTCRtpTransceiverDirection.SEND_RECV:
            return TNSRTCRtpTransceiverDirection.SEND_RECV;
        case NSCRTCRtpTransceiverDirection.STOPPED:
            return 'stopped' as TNSRTCRtpTransceiverDirection;
        default:
            return null;
    }
}

export class TNSRTCRtpTransceiver extends TNSRTCRtpTransceiverBase {
    private _transceiver: NSCRTCRtpTransceiver;

    private constructor(transceiver: NSCRTCRtpTransceiver) {
        super(transceiver);
        this._transceiver = transceiver;
    }

    public static fromNative(transceiver: NSCRTCRtpTransceiver) {
        return transceiver ? new TNSRTCRtpTransceiver(transceiver) : null;
    }

    stop(): void {
        this._transceiver.stop();
    }

    public get direction(): TNSRTCRtpTransceiverDirection {
        return fromNativeDirection(this._transceiver.direction) ?? TNSRTCRtpTransceiverDirection.INACTIVE;
    }

    public setDirection(direction: TNSRTCRtpTransceiverDirection): void {
        const error = this._transceiver.updateDirection(direction);
        if (error) {
            throw toDomError(error, 'InvalidStateError');
        }
    }

    /** An empty list restores the default codecs. */
    public setCodecPreferences(codecs: Array<TNSRTCRtpCodecCapability>): void {
        const list = (codecs ?? []).map((codec) => {
            const out: TNSRTCRtpCodecCapability = { mimeType: String(codec?.mimeType ?? ''), clockRate: codec?.clockRate };
            if (codec?.channels != null) out.channels = codec.channels;
            if (codec?.sdpFmtpLine) out.sdpFmtpLine = codec.sdpFmtpLine;
            return out;
        });
        const error = this._transceiver.updateCodecPreferences(JSON.stringify(list));
        if (error) {
            throw toDomError(error, 'InvalidModificationError');
        }
    }

    public get currentDirection(): TNSRTCRtpTransceiverDirection {
        return fromNativeDirection(this._transceiver.currentDirection);
    }

    public get mid(): string {
        return this._transceiver.mid || null;
    }

    public get receiver(): TNSRTCRtpReceiver {
        return TNSRTCRtpReceiver.fromNative(this._transceiver.receiver);
    }

    public get sender(): TNSRTCRtpSender {
        return TNSRTCRtpSender.fromNative(this._transceiver.sender);
    }

    public get stopped(): boolean {
        return this._transceiver.stopped;
    }

    public get instance() {
        return this._transceiver;
    }

    public get ios() {
        return this._transceiver.rtpTransceiver;
    }

    public get android() {
        return null;
    }
}
