import { TNSRTCConfigurationOptions } from '../core/TNSRTCConfigurationOptions';
import { TNSRTCIceServer } from './TNSRTCIceServer';
import { TNSRTCBundlePolicy } from '../core/TNSRTCBundlePolicy';
import { TNSRTCRtcpMuxPolicy } from '../core/TNSRTCRtcpMuxPolicy';
import { TNSRTCConfigurationBase } from '../base/TNSRTCConfigurationBase';
import { TNSRTCIceTransportPolicy } from '../core/TNSRTCIceTransportPolicy';
import { TNSRTCSdpSemantics } from '../core/TNSRTCSdpSemantics';

const DEFAULT_ICE_SERVERS = ['stun:stun.l.google.com:19302', 'stun:stun1.l.google.com:19302', 'stun:stun2.l.google.com:19302', 'stun:stun3.l.google.com:19302', 'stun:stun4.l.google.com:19302'];

export class TNSRTCConfiguration extends TNSRTCConfigurationBase {
    private _configuration;
    private _iceServers: TNSRTCIceServer[];

    constructor(options: TNSRTCConfigurationOptions = {}) {
        super(options);
        options = options ?? {};
        const servers = (options.iceServers as any[]) ?? [];
        this._iceServers = servers.length
            ? servers.map((s: any) => (s instanceof TNSRTCIceServer ? s : new TNSRTCIceServer(s.urls ?? s.url, s.username, s.credential)))
            : DEFAULT_ICE_SERVERS.map((url) => new TNSRTCIceServer([url]));
        const nativeArray = new java.util.ArrayList();
        for (const server of this._iceServers) {
            nativeArray.add(server.instance);
        }
        this._configuration = new io.github.triniwiz.plugins.webrtc.NSCRTCConfiguration(nativeArray);

        switch (options.bundlePolicy) {
            case TNSRTCBundlePolicy.BALANCED:
                this._configuration.setBundlePolicy(io.github.triniwiz.plugins.webrtc.NSCRTCBundlePolicy.BALANCED);
                break;
            case TNSRTCBundlePolicy.MAX_BUNDLE:
                this._configuration.setBundlePolicy(io.github.triniwiz.plugins.webrtc.NSCRTCBundlePolicy.MAX_BUNDLE);
                break;
            case TNSRTCBundlePolicy.MAX_COMPAT:
                this._configuration.setBundlePolicy(io.github.triniwiz.plugins.webrtc.NSCRTCBundlePolicy.MAX_COMPAT);
                break;
        }

        if (options.iceCandidatePoolSize != null) {
            this._configuration.setIceCandidatePoolSize(options.iceCandidatePoolSize);
        }

        switch (options.rtcpMuxPolicy) {
            case TNSRTCRtcpMuxPolicy.NEGOTIATE:
                this._configuration.setRtcpMuxPolicy(io.github.triniwiz.plugins.webrtc.NSCRTCRtcpMuxPolicy.NEGOTIATE);
                break;
            case TNSRTCRtcpMuxPolicy.REQUIRE:
                this._configuration.setRtcpMuxPolicy(io.github.triniwiz.plugins.webrtc.NSCRTCRtcpMuxPolicy.REQUIRE);
                break;
        }

        switch (options.iceTransportPolicy) {
            case TNSRTCIceTransportPolicy.ALL:
                this._configuration.setIceTransportPolicy(io.github.triniwiz.plugins.webrtc.NSCRTCIceTransportPolicy.ALL);
                break;
            case TNSRTCIceTransportPolicy.PUBLIC:
                this._configuration.setIceTransportPolicy(io.github.triniwiz.plugins.webrtc.NSCRTCIceTransportPolicy.PUBLIC);
                break;
            case TNSRTCIceTransportPolicy.RELAY:
                this._configuration.setIceTransportPolicy(io.github.triniwiz.plugins.webrtc.NSCRTCIceTransportPolicy.RELAY);
                break;
        }

        if (options.sdpSemantics === TNSRTCSdpSemantics.PLAN_B) {
            this._configuration.setSdpSemantics(io.github.triniwiz.plugins.webrtc.NSCRTCSdpSemantics.PLAN_B);
        } else if (options.sdpSemantics === TNSRTCSdpSemantics.UNIFIED_PLAN) {
            this._configuration.setSdpSemantics(io.github.triniwiz.plugins.webrtc.NSCRTCSdpSemantics.UNIFIED_PLAN);
        }

        if (options.peerIdentity) {
            this._configuration.setPeerIdentity(options.peerIdentity);
        }
    }

    get iceServers(): TNSRTCIceServer[] {
        return this._iceServers;
    }

    public get instance() {
        return this._configuration;
    }

    public get android() {
        return this._configuration.getConfiguration();
    }
}
