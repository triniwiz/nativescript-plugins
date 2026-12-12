package io.github.triniwiz.plugins.webrtc;

import android.util.Log;

import com.google.gson.Gson;

import org.json.JSONObject;
import org.webrtc.SessionDescription;

/**
 * Created by triniwiz on 1/8/19
 */
public class NSCRTCSessionDescription {
    private SessionDescription sessionDescription;

    private NSCRTCSessionDescription(SessionDescription sdp) {
        sessionDescription = sdp;
    }

    public NSCRTCSessionDescription(NSCRTCSdpType type, String description) {
        SessionDescription.Type sdpType;
        switch (type) {
            case OFFER:
                sdpType = SessionDescription.Type.OFFER;
                break;
            case ANSWER:
                sdpType = SessionDescription.Type.ANSWER;
                break;
            case PRANSWER:
                sdpType = SessionDescription.Type.PRANSWER;
                break;
            case ROLLBACK:
                sdpType = SessionDescription.Type.ROLLBACK;
                break;
            default:
                sdpType = null;
        }
        sessionDescription = new SessionDescription(sdpType, description);
    }

    public NSCRTCSdpType getType() {
        switch (sessionDescription.type) {
            case OFFER:
                return NSCRTCSdpType.OFFER;
            case ANSWER:
                return NSCRTCSdpType.ANSWER;
            case PRANSWER:
                return NSCRTCSdpType.PRANSWER;
            case ROLLBACK:
                return NSCRTCSdpType.ROLLBACK;
            default:
                return null;
        }
    }

    public String getSDP() {
        return sessionDescription.description;
    }

    public String getDescription() {
        return sessionDescription.description;
    }

    public String toJSON() {
        Gson gson = new Gson();
        return gson.toJson(sessionDescription);
    }

    static NSCRTCSessionDescription fromRTCSessionDescription(SessionDescription sdp) {
        return new NSCRTCSessionDescription(sdp);
    }

    public SessionDescription getSessionDescription() {
        return sessionDescription;
    }

}
