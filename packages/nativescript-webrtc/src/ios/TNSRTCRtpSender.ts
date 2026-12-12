import { TNSRTCRtpSenderBase } from '../base/TNSRTCRtpSenderBase';
import { TNSRTCMediaStreamTrack } from './TNSRTCMediaStreamTrack';
import { TNSRTCDTMFSender } from './TNSRTCDTMFSender';
import { TNSRTCRtpCapabilities, TNSRTCRtpEncoding, TNSRTCRtpParameters } from './TNSRTCRtpParameters';
import { domError, nativeCapabilities, nativeStats } from './utils';

export class TNSRTCRtpSender extends TNSRTCRtpSenderBase {
    private _sender: NSCRTCRtpSender;

    private constructor(sender: NSCRTCRtpSender) {
        super(sender);
        this._sender = sender;
    }

    public static fromNative(sender: NSCRTCRtpSender) {
        return sender ? new TNSRTCRtpSender(sender) : null;
    }

    /** `null` for kinds other than 'audio' and 'video'. */
    public static getCapabilities(kind: 'audio' | 'video'): TNSRTCRtpCapabilities | null {
        if (kind !== 'audio' && kind !== 'video') return null;
        return nativeCapabilities(NSCRTCRtpSender.capabilitiesWithKind(kind));
    }

    getStats(): Promise<Array<Record<string, any>>> {
        return nativeStats((listener) => this._sender.getStatsWithListener(listener));
    }

    get instance() {
        return this._sender;
    }

    get ios() {
        return this._sender.sender;
    }

    get android() {
        return null;
    }

    dispose(): void {
        this._sender.dispose();
    }

    replaceTrack(track: TNSRTCMediaStreamTrack | null): void {
        this._sender.replaceTrackWithTrack(track ? track.instance : null);
    }

    public get dtmf(): TNSRTCDTMFSender {
        return TNSRTCDTMFSender.fromNative(this._sender.dtmf);
    }

    public get id(): string {
        return this._sender.id;
    }

    public get track(): TNSRTCMediaStreamTrack {
        return TNSRTCMediaStreamTrack.fromNative(this._sender.track);
    }

    public get parameters(): TNSRTCRtpParameters {
        return TNSRTCRtpParameters.fromNative(this._sender.parameters);
    }

    /** Accepts parameters read from this sender (optionally edited) or a plain `{ encodings }` object. */
    setParameters(parameters: TNSRTCRtpParameters | { encodings: TNSRTCRtpEncoding[] }): Promise<void> {
        const target = parameters instanceof TNSRTCRtpParameters ? parameters : this.parameters;
        if (!target._apply(parameters?.encodings)) {
            return Promise.reject(domError('InvalidModificationError', 'Encodings do not match the sender'));
        }
        if (!this._sender.setParametersWithParameters(target.instance)) {
            return Promise.reject(domError('InvalidModificationError', 'The parameters could not be applied'));
        }
        return Promise.resolve();
    }
}
