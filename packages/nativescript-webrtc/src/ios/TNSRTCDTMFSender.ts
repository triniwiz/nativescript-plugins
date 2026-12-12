import { TNSRTCDTMFSenderBase } from '../base/TNSRTCDTMFSenderBase';
import { domError } from './utils';

export class TNSRTCDTMFSender extends TNSRTCDTMFSenderBase {
    private _sender: NSCRTCDTMFSender;

    private constructor(sender: NSCRTCDTMFSender) {
        super(sender);
        this._sender = sender;
    }

    public static fromNative(sender: NSCRTCDTMFSender) {
        return sender ? new TNSRTCDTMFSender(sender) : null;
    }

    dispose(): void {
        this._sender.dispose();
    }

    get canInsertDTMF(): boolean {
        return this._sender.canInsertDTMF;
    }

    /** `duration` and `interToneGap` are in milliseconds. */
    insertDTMF(tones: string, duration?: number, interToneGap?: number): void {
        const d = duration != null ? duration : 100.0;
        const i = interToneGap != null ? interToneGap : 70.0;
        if (!this._sender.insertDTMFWithTonesDurationInterToneGap(tones, d, i)) {
            throw domError('InvalidStateError', 'DTMF tones cannot be inserted');
        }
    }

    public get toneBuffer(): string {
        return this._sender.toneBuffer;
    }

    get ios() {
        return this._sender.sender;
    }

    get android() {
        return null;
    }

    get instance() {
        return this._sender;
    }
}
