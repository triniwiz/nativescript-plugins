import { TNSRTCConfigurationBase } from '../base/TNSRTCConfigurationBase';
import { TNSRTCConfigurationOptions } from '../core/TNSRTCConfigurationOptions';
import { TNSRTCIceServer } from './TNSRTCIceServer';
import { TNSRTCBundlePolicy } from '../core/TNSRTCBundlePolicy';
import { TNSRTCRtcpMuxPolicy } from '../core/TNSRTCRtcpMuxPolicy';
import { TNSRTCIceTransportPolicy } from '../core/TNSRTCIceTransportPolicy';
import { TNSRTCSdpSemantics } from '../core/TNSRTCSdpSemantics';

export class TNSRTCConfiguration extends TNSRTCConfigurationBase {
    private _configuration;

    constructor(options?: TNSRTCConfigurationOptions) {
        super(options);
        if (options != null) {
            if (Array.isArray(options.iceServers) && options.iceServers.length) {
                const nativeArray = (options.iceServers as any[]).map((server) => (server instanceof TNSRTCIceServer ? server : new TNSRTCIceServer(server.urls ?? server.url, server.username, server.credential)).instance);
                this._configuration = NSCRTCConfiguration.alloc().initWithIceServers(nativeArray as any);
            } else {
                this._configuration = NSCRTCConfiguration.new();
            }

            if (options.bundlePolicy != null) {
                switch (options.bundlePolicy) {
                    case TNSRTCBundlePolicy.BALANCED:
                        this._configuration.bundlePolicy = NSCRTCBundlePolicy.BALANCED;
                        break;
                    case TNSRTCBundlePolicy.MAX_BUNDLE:
                        this._configuration.bundlePolicy = NSCRTCBundlePolicy.MAX_BUNDLE;
                        break;
                    case TNSRTCBundlePolicy.MAX_COMPAT:
                        this._configuration.bundlePolicy = NSCRTCBundlePolicy.MAX_COMPAT;
                        break;
                }
            }

            if (options.iceCandidatePoolSize != null) {
                this._configuration.iceCandidatePoolSize = options.iceCandidatePoolSize;
            }

            if (options.rtcpMuxPolicy != null) {
                switch (options.rtcpMuxPolicy) {
                    case TNSRTCRtcpMuxPolicy.NEGOTIATE:
                        this._configuration.rtcpMuxPolicy = NSCRTCRtcpMuxPolicy.NEGOTIATE;
                        break;
                    case TNSRTCRtcpMuxPolicy.REQUIRE:
                        this._configuration.rtcpMuxPolicy = NSCRTCRtcpMuxPolicy.REQUIRE;
                        break;
                }
            }

            if (options.iceTransportPolicy != null) {
                switch (options.iceTransportPolicy) {
                    case TNSRTCIceTransportPolicy.ALL:
                        this._configuration.iceTransportPolicy = NSCRTCIceTransportPolicy.ALL;
                        break;
                    case TNSRTCIceTransportPolicy.PUBLIC:
                        this._configuration.iceTransportPolicy = NSCRTCIceTransportPolicy.PUBLIC;
                        break;
                    case TNSRTCIceTransportPolicy.RELAY:
                        this._configuration.iceTransportPolicy = NSCRTCIceTransportPolicy.RELAY;
                        break;
                }
            }

            if (options.sdpSemantics != null) {
                switch (options.sdpSemantics) {
                    case TNSRTCSdpSemantics.PLAN_B:
                        this._configuration.sdpSemantics = NSCRTCSdpSemantics.PLAN_B;
                        break;
                    case TNSRTCSdpSemantics.UNIFIED_PLAN:
                        this._configuration.sdpSemantics = NSCRTCSdpSemantics.UNIFIED_PLAN;
                        break;
                }
            }
            if (options.peerIdentity) {

            }
        } else {
            this._configuration = NSCRTCConfiguration.new();
        }
    }

    public get instance() {
        return this._configuration;
    }

    public get ios() {
        return this._configuration.configuration;
    }

    public get android() {
        return null;
    }
}
