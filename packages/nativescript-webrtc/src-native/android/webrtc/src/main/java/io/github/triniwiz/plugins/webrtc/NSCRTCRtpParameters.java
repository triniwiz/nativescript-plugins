package io.github.triniwiz.plugins.webrtc;

import androidx.annotation.Nullable;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;
import org.webrtc.RtpParameters;

/**
 * Created by triniwiz on 1/17/19
 */
public class NSCRTCRtpParameters {
    RtpParameters parameters;
    @Nullable
    private final String kind;

    public NSCRTCRtpParameters(RtpParameters parameters) {
        this(parameters, null);
    }

    NSCRTCRtpParameters(RtpParameters parameters, @Nullable String kind) {
        this.parameters = parameters;
        this.kind = kind;
    }

    public RtpParameters getParameters() {
        return parameters;
    }

    private static String priorityName(double priority) {
        if (priority <= 0.5) return "very-low";
        if (priority <= 1.0) return "low";
        if (priority <= 2.0) return "medium";
        return "high";
    }

    private static double priorityValue(String name) {
        switch (name) {
            case "very-low":
                return 0.5;
            case "medium":
                return 2.0;
            case "high":
                return 4.0;
            default:
                return 1.0;
        }
    }

    public String toJSON() {
        JSONObject out = new JSONObject();
        try {
            JSONArray codecs = new JSONArray();
            for (RtpParameters.Codec codec : parameters.codecs) {
                JSONObject c = new JSONObject();
                // Codec.kind isn't public; audio codecs are the ones that carry a channel count.
                String type = kind != null ? kind : (codec.numChannels != null ? "audio" : "video");
                c.put("payloadType", codec.payloadType);
                c.put("mimeType", type + "/" + codec.name);
                if (codec.clockRate != null) c.put("clockRate", codec.clockRate);
                if (codec.numChannels != null) c.put("channels", codec.numChannels);
                codecs.put(c);
            }
            out.put("codecs", codecs);

            JSONArray encodings = new JSONArray();
            for (RtpParameters.Encoding encoding : parameters.encodings) {
                JSONObject e = new JSONObject();
                if (encoding.rid != null && !encoding.rid.isEmpty()) e.put("rid", encoding.rid);
                e.put("active", encoding.active);
                if (encoding.maxBitrateBps != null) e.put("maxBitrate", encoding.maxBitrateBps);
                if (encoding.maxFramerate != null) e.put("maxFramerate", encoding.maxFramerate);
                if (encoding.scaleResolutionDownBy != null) e.put("scaleResolutionDownBy", encoding.scaleResolutionDownBy);
                e.put("priority", priorityName(encoding.bitratePriority));
                if (encoding.scalabilityMode != null) e.put("scalabilityMode", encoding.scalabilityMode);
                encodings.put(e);
            }
            out.put("encodings", encodings);

            RtpParameters.Rtcp rtcp = parameters.getRtcp();
            out.put("rtcpCname", rtcp != null && rtcp.getCname() != null ? rtcp.getCname() : "");
            out.put("rtcpReducedSize", rtcp != null && rtcp.getReducedSize());
        } catch (JSONException ignored) {
        }
        return out.toString();
    }

    /** Encodings are matched by index. */
    static void applyEncodings(RtpParameters parameters, String json) {
        JSONArray encodings;
        try {
            encodings = new JSONObject(json).optJSONArray("encodings");
        } catch (JSONException e) {
            throw new IllegalArgumentException("TypeError: Invalid RTCRtpSendParameters.");
        }
        if (encodings == null) return;
        if (encodings.length() != parameters.encodings.size()) {
            throw new IllegalStateException("InvalidModificationError: The number of encodings can't change.");
        }
        for (int i = 0; i < encodings.length(); i++) {
            JSONObject src = encodings.optJSONObject(i);
            if (src == null) continue;
            RtpParameters.Encoding dst = parameters.encodings.get(i);
            if (src.has("active")) dst.active = src.optBoolean("active", dst.active);
            dst.maxBitrateBps = src.has("maxBitrate") && !src.isNull("maxBitrate") ? (Integer) Math.max(0, (int) src.optDouble("maxBitrate")) : null;
            dst.maxFramerate = src.has("maxFramerate") && !src.isNull("maxFramerate") ? (Integer) (int) src.optDouble("maxFramerate") : null;
            dst.scaleResolutionDownBy = src.has("scaleResolutionDownBy") && !src.isNull("scaleResolutionDownBy") ? (Double) src.optDouble("scaleResolutionDownBy") : null;
            if (src.has("priority")) dst.bitratePriority = priorityValue(src.optString("priority"));
            if (src.has("scalabilityMode") && !src.isNull("scalabilityMode")) dst.scalabilityMode = src.optString("scalabilityMode");
        }
    }
}
