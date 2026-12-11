export abstract class TNSRTCIceCandidateBase {
    _iceCandidate;
    abstract candidate: string;
    abstract sdp: string;
    abstract sdpMid: string | null;
    abstract sdpMLineIndex: number;
    abstract usernameFragment: string;
    abstract serverUrl: string;

    constructor(sdp: string, sdpMid: string | null, sdpMLineIndex: number) {
    }
}
