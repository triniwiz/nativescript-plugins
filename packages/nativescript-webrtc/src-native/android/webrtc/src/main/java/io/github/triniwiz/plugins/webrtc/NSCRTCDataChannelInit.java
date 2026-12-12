package io.github.triniwiz.plugins.webrtc;

import com.google.gson.Gson;

import org.webrtc.DataChannel;

/**
 * Created by triniwiz on 1/8/19
 */
public class NSCRTCDataChannelInit {
    // Callers configure the returned object in place, so it has to be the same instance every time.
    private final DataChannel.Init init = new DataChannel.Init();

    public NSCRTCDataChannelInit() {
    }

    public DataChannel.Init getInit() {
        return init;
    }

    public int getId() {
        return init.id;
    }

    public int getMaxPacketLifeTime() {
        return init.maxRetransmitTimeMs;
    }

    public int getMaxRetransmits() {
        return init.maxRetransmits;
    }

    public String getProtocol() {
        return init.protocol;
    }

    public boolean isOrdered() {
        return init.ordered;
    }

    public boolean isNegotiated() {
        return init.negotiated;
    }

    public String toJSON() {
        Gson gson = new Gson();
        return gson.toJson(init);
    }
}
