package io.github.triniwiz.plugins.webrtc;

import org.webrtc.DataChannel;

/**
 * Created by triniwiz on 1/16/19
 */
public class NSCRTCDataChannel {
    DataChannel dataChannel;
    NSCRTCDataChannel(DataChannel channel){
        dataChannel = channel;
    }

    public DataChannel getDataChannel() {
        return dataChannel;
    }
}
