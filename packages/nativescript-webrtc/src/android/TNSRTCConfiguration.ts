import { TNSRTCConfigurationOptions } from '../core/TNSRTCConfigurationOptions';
import { TNSRTCIceServer } from './TNSRTCIceServer';
import { TNSRTCBundlePolicy } from '../core/TNSRTCBundlePolicy';
import { TNSRTCRtcpMuxPolicy } from '../core/TNSRTCRtcpMuxPolicy';
import { TNSRTCConfigurationBase } from '../base/TNSRTCConfigurationBase';
import { TNSRTCIceTransportPolicy } from '../core/TNSRTCIceTransportPolicy';
import { TNSRTCSdpSemantics } from '../core/TNSRTCSdpSemantics';

export class TNSRTCConfiguration extends TNSRTCConfigurationBase {
    private _configuration;

    constructor(options?: TNSRTCConfigurationOptions) {
        super(options);
        if (Array.isArray(options.iceServers)) {
            if (options.iceServers != null) {
                let count = options.iceServers.length;
                let nativeArray = new java.util.ArrayList();
                for (let i = 0; i < count; i++) {
                    const server = options.iceServers[i] as TNSRTCIceServer;
                    nativeArray.add(server.instance);
                }
                this._configuration = new io.github.triniwiz.plugins.webrtc.NSCRTCConfiguration(nativeArray);
            } else {
                this._configuration = new io.github.triniwiz.plugins.webrtc.NSCRTCConfiguration();
            }

            if (options.bundlePolicy != null) {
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
            }

            if (options.iceCandidatePoolSize != null) {
                this._configuration.setIceCandidatePoolSize(options.iceCandidatePoolSize);
            }

            if (options.rtcpMuxPolicy != null) {
                switch (options.rtcpMuxPolicy) {
                    case TNSRTCRtcpMuxPolicy.NEGOTIATE:
                        this._configuration.setIceTransportPolicy(io.github.triniwiz.plugins.webrtc.NSCRTCRtcpMuxPolicy.NEGOTIATE);
                        break;
                    case TNSRTCRtcpMuxPolicy.REQUIRE:
                        this._configuration.setIceTransportPolicy(io.github.triniwiz.plugins.webrtc.NSCRTCRtcpMuxPolicy.REQUIRE);
                        break;
                }
            }

            if (options.iceTransportPolicy != null) {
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
            }

            if (options.sdpSemantics != null) {
                switch (options.sdpSemantics) {
                    case TNSRTCSdpSemantics.PLAN_B:
                        this._configuration.setSdpSemantics(io.github.triniwiz.plugins.webrtc.NSCRTCSdpSemantics.PLAN_B);
                        break;
                    case TNSRTCSdpSemantics.UNIFIED_PLAN:
                        this._configuration.setSdpSemantics(io.github.triniwiz.plugins.webrtc.NSCRTCSdpSemantics.UNIFIED_PLAN);
                        break;
                }
            }
            if (options.peerIdentity) {
                this._configuration.setPeerIdentity(options.peerIdentity);
            }
        } else {
            this._configuration = new io.github.triniwiz.plugins.webrtc.NSCRTCConfiguration();
        }
    }

    public get instance() {
        return this._configuration;
    }

    public get android() {
        return this._configuration.getConfiguration();
    }
}
