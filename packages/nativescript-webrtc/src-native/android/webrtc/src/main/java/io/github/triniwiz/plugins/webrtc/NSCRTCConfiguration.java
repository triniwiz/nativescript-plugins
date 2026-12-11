package io.github.triniwiz.plugins.webrtc;

import org.webrtc.PeerConnection;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;

/**
 * Created by triniwiz on 1/7/19
 */
public class NSCRTCConfiguration {
    private NSCRTCBundlePolicy bundlePolicy;
    private int iceCandidatePoolSize = 0;
    private List<NSCRTCIceServer> iceServers;
    private NSCRTCIceTransportPolicy iceTransportPolicy;
    private String peerIdentity;
    private NSCRTCRtcpMuxPolicy rtcpMuxPolicy;
    private PeerConnection.RTCConfiguration configuration;

    public NSCRTCConfiguration() {
        configuration = new PeerConnection.RTCConfiguration(new ArrayList<>());

       // configuration.enableDtlsSrtp = true;
       // configuration.enableRtpDataChannel = true;

       // configuration.tcpCandidatePolicy = PeerConnection.TcpCandidatePolicy.DISABLED;
       // configuration.bundlePolicy = PeerConnection.BundlePolicy.BALANCED;
       // configuration.rtcpMuxPolicy = PeerConnection.RtcpMuxPolicy.REQUIRE;
       // configuration.continualGatheringPolicy = PeerConnection.ContinualGatheringPolicy.GATHER_CONTINUALLY;
       // configuration.keyType = PeerConnection.KeyType.ECDSA;
    }

    @SuppressWarnings("unchecked")
    public NSCRTCConfiguration(Map<String, Object> options) {
        configuration = new PeerConnection.RTCConfiguration(new ArrayList<>());
        for (String key : options.keySet()) {
            Object value = options.get(key);
            switch (key) {
                case "bundlePolicy":
                    setBundlePolicy((NSCRTCBundlePolicy) value);
                    break;
                case "sdpSemantics":
                    setSdpSemantics((NSCRTCSdpSemantics) value);
                    break;
                case "iceCandidatePoolSize":
                    setIceCandidatePoolSize((int) value);
                    break;
                case "iceTransportPolicy":
                    setIceTransportPolicy((NSCRTCIceTransportPolicy) value);
                    break;
                case "rtcpMuxPolicy":
                    setRtcpMuxPolicy((NSCRTCRtcpMuxPolicy) value);
                    break;
                case "iceServers":
                    if(value instanceof List) setIceServers((List<NSCRTCIceServer>) value);
                    break;
            }
        }
    }

    private void initProperties() {
        switch (configuration.bundlePolicy) {
            case BALANCED:
                bundlePolicy = NSCRTCBundlePolicy.BALANCED;
                break;
            case MAXBUNDLE:
                bundlePolicy = NSCRTCBundlePolicy.MAX_BUNDLE;
                break;
            case MAXCOMPAT:
                bundlePolicy = NSCRTCBundlePolicy.MAX_COMPAT;
                break;
        }

        iceCandidatePoolSize = configuration.iceCandidatePoolSize;
        switch (configuration.iceTransportsType) {
            case ALL:
                iceTransportPolicy = NSCRTCIceTransportPolicy.ALL;
                break;
            case NONE:

                break;
            case NOHOST:

                break;
            case RELAY:
                iceTransportPolicy = NSCRTCIceTransportPolicy.RELAY;
                break;
        }

        switch (configuration.rtcpMuxPolicy) {
            case REQUIRE:
                rtcpMuxPolicy = NSCRTCRtcpMuxPolicy.REQUIRE;
                break;
            case NEGOTIATE:
                rtcpMuxPolicy = NSCRTCRtcpMuxPolicy.NEGOTIATE;
                break;
        }
    }

    public NSCRTCConfiguration(List<NSCRTCIceServer> iceServers) {
        this.iceServers = iceServers;
        List<PeerConnection.IceServer> list = new ArrayList<>();
        for (NSCRTCIceServer server : iceServers) {
            list.add(server.toWebRtc());
        }
        configuration = new PeerConnection.RTCConfiguration(list);
    }

    /**
     * Plan B was removed from libwebrtc, so every connection uses Unified Plan.
     * The setter is kept so existing callers keep compiling.
     */
    public void setSdpSemantics(NSCRTCSdpSemantics semantics) {
        configuration.sdpSemantics = PeerConnection.SdpSemantics.UNIFIED_PLAN;
    }

    public NSCRTCSdpSemantics getSdpSemantics() {
        return NSCRTCSdpSemantics.UNIFIED_PLAN;
    }


    public void setBundlePolicy(NSCRTCBundlePolicy bundlePolicy) {
        this.bundlePolicy = bundlePolicy;
        switch (bundlePolicy) {
            case BALANCED:
                configuration.bundlePolicy = PeerConnection.BundlePolicy.BALANCED;
                break;
            case MAX_BUNDLE:
                configuration.bundlePolicy = PeerConnection.BundlePolicy.MAXBUNDLE;
                break;
            case MAX_COMPAT:
                configuration.bundlePolicy = PeerConnection.BundlePolicy.MAXCOMPAT;
                break;
        }
    }

    public NSCRTCBundlePolicy getBundlePolicy() {
        return bundlePolicy;
    }

    public void setIceCandidatePoolSize(int iceCandidatePoolSize) {
        this.iceCandidatePoolSize = iceCandidatePoolSize;
        configuration.iceCandidatePoolSize = iceCandidatePoolSize;
    }

    public int getIceCandidatePoolSize() {
        return iceCandidatePoolSize;
    }

    public NSCRTCIceTransportPolicy getIceTransportPolicy() {
        return iceTransportPolicy;
    }

    public void setIceTransportPolicy(NSCRTCIceTransportPolicy iceTransportPolicy) {
        this.iceTransportPolicy = iceTransportPolicy;
        switch (iceTransportPolicy) {
            case RELAY:
                configuration.iceTransportsType = PeerConnection.IceTransportsType.RELAY;
                break;
            case ALL:
                configuration.iceTransportsType = PeerConnection.IceTransportsType.ALL;
                break;
            default:
                break;
        }
    }

    public NSCRTCRtcpMuxPolicy getRtcpMuxPolicy() {
        return rtcpMuxPolicy;
    }

    public void setRtcpMuxPolicy(NSCRTCRtcpMuxPolicy rtcpMuxPolicy) {
        this.rtcpMuxPolicy = rtcpMuxPolicy;
        switch (rtcpMuxPolicy) {
            case NEGOTIATE:
                configuration.rtcpMuxPolicy = PeerConnection.RtcpMuxPolicy.NEGOTIATE;
                break;
            case REQUIRE:
                configuration.rtcpMuxPolicy = PeerConnection.RtcpMuxPolicy.REQUIRE;
                break;
        }
    }

    public void setIceServers(List<NSCRTCIceServer> iceServers) {
        for (NSCRTCIceServer server : iceServers) {
            this.iceServers.add(server);
            configuration.iceServers.add(server.toWebRtc());
        }

    }

    public List<NSCRTCIceServer> getIceServers() {
        return iceServers;
    }

    public void setPeerIdentity(String peerIdentity) {
        this.peerIdentity = peerIdentity;
    }

    public String getPeerIdentity() {
        return peerIdentity;
    }

    public PeerConnection.RTCConfiguration getConfiguration() {
        return configuration;
    }
}
