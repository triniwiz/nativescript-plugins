package io.github.triniwiz.plugins.webrtc;

import org.webrtc.RtpTransceiver;

/**
 * Created by triniwiz on 1/17/19
 */
public class NSCRTCRtpTransceiver {
    private RtpTransceiver rtpTransceiver;

    public NSCRTCRtpTransceiver(RtpTransceiver rtpTransceiver) {
        this.rtpTransceiver = rtpTransceiver;
    }

    public RtpTransceiver getRtpTransceiver() {
        return rtpTransceiver;
    }

    public NSCRTCRtpTransceiverDirection getDirection() {
        switch (rtpTransceiver.getDirection()) {
            case RECV_ONLY:
                return NSCRTCRtpTransceiverDirection.RECV_ONLY;
            case SEND_ONLY:
                return NSCRTCRtpTransceiverDirection.SEND_ONLY;
            case SEND_RECV:
                return NSCRTCRtpTransceiverDirection.SEND_RECV;
            default:
                return NSCRTCRtpTransceiverDirection.INACTIVE;
        }
    }

    public void setDirection(NSCRTCRtpTransceiverDirection direction) {
        switch (direction) {
            case RECV_ONLY:
                rtpTransceiver.setDirection(RtpTransceiver.RtpTransceiverDirection.RECV_ONLY);
                break;
            case SEND_ONLY:
                rtpTransceiver.setDirection(RtpTransceiver.RtpTransceiverDirection.SEND_ONLY);
                break;
            case SEND_RECV:
                rtpTransceiver.setDirection(RtpTransceiver.RtpTransceiverDirection.SEND_RECV);
                break;
            default:
                rtpTransceiver.setDirection(RtpTransceiver.RtpTransceiverDirection.INACTIVE);
                break;
        }
    }


    public NSCRTCRtpTransceiverDirection getCurrentDirection() {
        switch (rtpTransceiver.getCurrentDirection()) {
            case RECV_ONLY:
                return NSCRTCRtpTransceiverDirection.RECV_ONLY;
            case SEND_ONLY:
                return NSCRTCRtpTransceiverDirection.SEND_ONLY;
            case SEND_RECV:
                return NSCRTCRtpTransceiverDirection.SEND_RECV;
            default:
                return NSCRTCRtpTransceiverDirection.INACTIVE;
        }
    }

    public String getMid() {
        return rtpTransceiver.getMid();
    }

    public NSCRTCRtpReceiver getReceiver() {
        return new NSCRTCRtpReceiver(rtpTransceiver.getReceiver());
    }

    public NSCRTCRtpSender getSender() {
        return new NSCRTCRtpSender(rtpTransceiver.getSender());
    }

    public boolean getStopped() {
        return rtpTransceiver.isStopped();
    }

    public void stop() {
        rtpTransceiver.stop();
    }

}
