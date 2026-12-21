import { TNSRTCIceCandidateBase } from '../base/TNSRTCIceCandidateBase';

export class TNSRTCIceCandidate extends TNSRTCIceCandidateBase {
    _iceCandidate;

    constructor(sdp: string, sdpMid: string | null, sdpMLineIndex: number) {
        super(sdp, sdpMid, sdpMLineIndex);
        this._iceCandidate = NSCRTCIceCandidate.alloc().initWithSdpSdpMidSdpMLineIndex(sdp, sdpMid, sdpMLineIndex);
    }

    /** Accepts a native NSCRTCIceCandidate or a plain `{ candidate, sdpMid, sdpMLineIndex }`. */
    public static fromNative(candidate) {
        if (!candidate) return null;
        return new TNSRTCIceCandidate(candidate.candidate ?? candidate.sdp, candidate.sdpMid ?? null, candidate.sdpMLineIndex ?? 0);
    }

    get candidate(): string {
        return this._iceCandidate.candidate;
    }

    get sdp(): string {
        return this._iceCandidate.sdp;
    }

    get sdpMid(): string | null {
        return this._iceCandidate.sdpMid;
    }

    get sdpMLineIndex(): number {
        return this._iceCandidate.sdpMLineIndex;
    }

    get usernameFragment(): string {
        const sdp = this._iceCandidate.sdp ?? '';
        const index = sdp.indexOf(' ufrag ');
        if (index === -1) return null;
        const end = sdp.indexOf(' ', index + 7);
        return sdp.substring(index + 7, end === -1 ? sdp.length : end);
    }

    get serverUrl(): string {
        return this._iceCandidate.serverUrl;
    }

    get ios() {
        return this._iceCandidate.iceCandidate;
    }

    get android() {
        return null;
    }

    get instance() {
        return this._iceCandidate;
    }
}
