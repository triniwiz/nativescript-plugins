package io.github.triniwiz.plugins.webrtc;

import android.content.Context;

import androidx.annotation.Nullable;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;
import org.webrtc.MediaStreamTrack;
import org.webrtc.PeerConnectionFactory;
import org.webrtc.RtpCapabilities;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

final class NSCRTCRtpCapabilities {
    private NSCRTCRtpCapabilities() {
    }

    @Nullable
    static MediaStreamTrack.MediaType mediaType(@Nullable String kind) {
        if ("audio".equals(kind)) return MediaStreamTrack.MediaType.MEDIA_TYPE_AUDIO;
        if ("video".equals(kind)) return MediaStreamTrack.MediaType.MEDIA_TYPE_VIDEO;
        return null;
    }

    @Nullable
    static String toJSON(Context context, String kind, boolean sender) {
        MediaStreamTrack.MediaType type = mediaType(kind);
        if (type == null) return null;
        PeerConnectionFactory factory = NSCRTCPeerConnection.ensureFactory(context);
        RtpCapabilities capabilities = sender ? factory.getRtpSenderCapabilities(type) : factory.getRtpReceiverCapabilities(type);
        JSONObject out = new JSONObject();
        try {
            JSONArray codecs = new JSONArray();
            if (capabilities.codecs != null) {
                for (RtpCapabilities.CodecCapability codec : capabilities.codecs) {
                    JSONObject c = new JSONObject();
                    c.put("mimeType", mimeType(codec, kind));
                    if (codec.clockRate != null) c.put("clockRate", codec.clockRate);
                    if (codec.numChannels != null) c.put("channels", codec.numChannels);
                    String fmtp = sdpFmtpLine(codec);
                    if (fmtp != null) c.put("sdpFmtpLine", fmtp);
                    codecs.put(c);
                }
            }
            out.put("codecs", codecs);
            JSONArray extensions = new JSONArray();
            if (capabilities.headerExtensions != null) {
                for (RtpCapabilities.HeaderExtensionCapability extension : capabilities.headerExtensions) {
                    extensions.put(new JSONObject().put("uri", extension.getUri()));
                }
            }
            out.put("headerExtensions", extensions);
        } catch (JSONException ignored) {
        }
        return out.toString();
    }

    private static String mimeType(RtpCapabilities.CodecCapability codec, String kind) {
        return codec.mimeType != null && !codec.mimeType.isEmpty() ? codec.mimeType : kind + "/" + codec.name;
    }

    // Keys sorted as libwebrtc's std::map writes them; a parameter without a key is written as its value.
    @Nullable
    private static String sdpFmtpLine(RtpCapabilities.CodecCapability codec) {
        if (codec.parameters == null || codec.parameters.isEmpty()) return null;
        StringBuilder line = new StringBuilder();
        for (Map.Entry<String, String> entry : new TreeMap<>(codec.parameters).entrySet()) {
            if (line.length() > 0) line.append(';');
            String key = entry.getKey();
            if (key == null || key.isEmpty()) {
                line.append(entry.getValue());
            } else {
                line.append(key).append('=').append(entry.getValue());
            }
        }
        return line.toString();
    }

    /** Matches each requested codec against the receiver capabilities, dropping duplicates. */
    static List<RtpCapabilities.CodecCapability> select(MediaStreamTrack.MediaType type, String json) {
        JSONArray requested;
        try {
            requested = new JSONArray(json);
        } catch (JSONException e) {
            throw new IllegalArgumentException("TypeError: Invalid codec list.");
        }
        List<RtpCapabilities.CodecCapability> selected = new ArrayList<>();
        if (requested.length() == 0) return selected;
        PeerConnectionFactory factory = NSCRTCPeerConnection.factory;
        if (factory == null) {
            throw new IllegalStateException("InvalidStateError: The peer connection factory is not ready.");
        }
        List<RtpCapabilities.CodecCapability> available = factory.getRtpReceiverCapabilities(type).codecs;
        String kind = type == MediaStreamTrack.MediaType.MEDIA_TYPE_AUDIO ? "audio" : "video";
        for (int i = 0; i < requested.length(); i++) {
            JSONObject codec = requested.optJSONObject(i);
            if (codec == null) throw new IllegalArgumentException("TypeError: Invalid codec.");
            RtpCapabilities.CodecCapability match = null;
            if (available != null) {
                for (RtpCapabilities.CodecCapability capability : available) {
                    if (matches(codec, capability, kind)) {
                        match = capability;
                        break;
                    }
                }
            }
            if (match == null) {
                throw new IllegalStateException("InvalidModificationError: The codec " + codec.optString("mimeType") + " is not supported.");
            }
            if (!selected.contains(match)) selected.add(match);
        }
        return selected;
    }

    private static boolean matches(JSONObject codec, RtpCapabilities.CodecCapability capability, String kind) {
        if (!mimeType(capability, kind).equalsIgnoreCase(codec.optString("mimeType"))) return false;
        if (capability.clockRate == null || codec.isNull("clockRate") || codec.optInt("clockRate", -1) != capability.clockRate) return false;
        boolean hasChannels = !codec.isNull("channels");
        if (hasChannels != (capability.numChannels != null)) return false;
        if (hasChannels && codec.optInt("channels", -1) != capability.numChannels) return false;
        String fmtp = codec.isNull("sdpFmtpLine") ? null : codec.optString("sdpFmtpLine");
        String expected = sdpFmtpLine(capability);
        return fmtp == null ? expected == null : fmtp.equals(expected);
    }
}
