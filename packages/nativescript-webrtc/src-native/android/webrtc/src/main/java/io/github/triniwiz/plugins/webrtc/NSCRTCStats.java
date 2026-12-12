package io.github.triniwiz.plugins.webrtc;

import org.webrtc.RTCStats;
import org.webrtc.RTCStatsReport;

import java.lang.reflect.Array;
import java.util.Collection;
import java.util.Map;

final class NSCRTCStats {
    private NSCRTCStats() {
    }

    static String toJSON(RTCStatsReport report) {
        Map<String, RTCStats> map = report.getStatsMap();
        StringBuilder out = new StringBuilder(map.size() * 512);
        out.append('[');
        boolean first = true;
        for (RTCStats stats : map.values()) {
            if (!first) out.append(',');
            first = false;
            out.append("{\"id\":");
            string(out, stats.getId());
            out.append(",\"type\":");
            string(out, stats.getType());
            out.append(",\"timestamp\":");
            number(out, stats.getTimestampUs() / 1000.0);
            for (Map.Entry<String, Object> member : stats.getMembers().entrySet()) {
                Object value = member.getValue();
                if (value == null) continue;
                out.append(',');
                string(out, member.getKey());
                out.append(':');
                value(out, value);
            }
            out.append('}');
        }
        out.append(']');
        return out.toString();
    }

    private static void value(StringBuilder out, Object value) {
        if (value == null) {
            out.append("null");
        } else if (value instanceof String) {
            string(out, (String) value);
        } else if (value instanceof Boolean) {
            out.append(((Boolean) value).booleanValue());
        } else if (value instanceof Double || value instanceof Float) {
            number(out, ((Number) value).doubleValue());
        } else if (value instanceof Number) {
            out.append(value);
        } else if (value instanceof Map) {
            out.append('{');
            boolean first = true;
            for (Map.Entry<?, ?> entry : ((Map<?, ?>) value).entrySet()) {
                if (!first) out.append(',');
                first = false;
                string(out, String.valueOf(entry.getKey()));
                out.append(':');
                value(out, entry.getValue());
            }
            out.append('}');
        } else if (value instanceof Collection) {
            out.append('[');
            boolean first = true;
            for (Object item : (Collection<?>) value) {
                if (!first) out.append(',');
                first = false;
                value(out, item);
            }
            out.append(']');
        } else if (value.getClass().isArray()) {
            out.append('[');
            int length = Array.getLength(value);
            for (int i = 0; i < length; i++) {
                if (i > 0) out.append(',');
                value(out, Array.get(value, i));
            }
            out.append(']');
        } else {
            string(out, value.toString());
        }
    }

    private static void number(StringBuilder out, double value) {
        if (Double.isNaN(value) || Double.isInfinite(value)) {
            out.append("null");
        } else if (value == Math.rint(value) && Math.abs(value) < 1e15) {
            out.append((long) value);
        } else {
            out.append(value);
        }
    }

    private static void string(StringBuilder out, String value) {
        out.append('"');
        for (int i = 0, n = value.length(); i < n; i++) {
            char c = value.charAt(i);
            switch (c) {
                case '"':
                    out.append("\\\"");
                    break;
                case '\\':
                    out.append("\\\\");
                    break;
                case '\n':
                    out.append("\\n");
                    break;
                case '\r':
                    out.append("\\r");
                    break;
                case '\t':
                    out.append("\\t");
                    break;
                default:
                    if (c < 0x20) {
                        out.append("\\u00");
                        out.append(Character.forDigit(c >> 4, 16));
                        out.append(Character.forDigit(c & 0xF, 16));
                    } else {
                        out.append(c);
                    }
            }
        }
        out.append('"');
    }
}
