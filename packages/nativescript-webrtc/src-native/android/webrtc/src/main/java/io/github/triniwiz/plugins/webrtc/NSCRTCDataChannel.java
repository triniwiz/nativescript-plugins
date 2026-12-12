package io.github.triniwiz.plugins.webrtc;

import android.os.Handler;
import android.os.Looper;

import org.webrtc.DataChannel;

import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;

/**
 * Created by triniwiz on 1/16/19
 */
public class NSCRTCDataChannel {
    public interface Listener {
        void onStateChange(String state);

        void onMessage(String text);

        void onBinaryMessage(byte[] data);

        void onBufferedAmountChange(long previousAmount, long currentAmount);
    }

    private interface Event {
        void dispatch(Listener listener);
    }

    private static final Handler MAIN = new Handler(Looper.getMainLooper());

    DataChannel dataChannel;
    private Listener listener;
    // Events that arrive before JS attaches its listener.
    private final List<Event> pending = new ArrayList<>();

    NSCRTCDataChannel(DataChannel channel) {
        dataChannel = channel;
        channel.registerObserver(new DataChannel.Observer() {
            @Override
            public void onBufferedAmountChange(long previousAmount) {
                final long current = dataChannel.bufferedAmount();
                post(l -> l.onBufferedAmountChange(previousAmount, current));
            }

            @Override
            public void onStateChange() {
                final String state = stateName(dataChannel.state());
                post(l -> l.onStateChange(state));
            }

            @Override
            public void onMessage(DataChannel.Buffer buffer) {
                final byte[] bytes = new byte[buffer.data.remaining()];
                buffer.data.get(bytes);
                if (buffer.binary) {
                    post(l -> l.onBinaryMessage(bytes));
                } else {
                    final String text = new String(bytes, StandardCharsets.UTF_8);
                    post(l -> l.onMessage(text));
                }
            }
        });
    }

    private void post(Event event) {
        MAIN.post(() -> {
            Listener current;
            synchronized (pending) {
                current = listener;
                if (current == null) {
                    pending.add(event);
                    return;
                }
            }
            event.dispatch(current);
        });
    }

    public void setListener(Listener listener) {
        List<Event> queued;
        synchronized (pending) {
            this.listener = listener;
            if (listener == null) {
                return;
            }
            queued = new ArrayList<>(pending);
            pending.clear();
        }
        for (Event event : queued) {
            event.dispatch(listener);
        }
    }

    private static String stateName(DataChannel.State state) {
        switch (state) {
            case CONNECTING:
                return "connecting";
            case OPEN:
                return "open";
            case CLOSING:
                return "closing";
            default:
                return "closed";
        }
    }

    public DataChannel getDataChannel() {
        return dataChannel;
    }

    public String getLabel() {
        return dataChannel.label();
    }

    public int getId() {
        return dataChannel.id();
    }

    public String getReadyState() {
        return stateName(dataChannel.state());
    }

    public long getBufferedAmount() {
        return dataChannel.bufferedAmount();
    }

    public boolean sendText(String text) {
        ByteBuffer data = ByteBuffer.wrap(text.getBytes(StandardCharsets.UTF_8));
        return dataChannel.send(new DataChannel.Buffer(data, false));
    }

    public boolean sendBinary(byte[] bytes) {
        return dataChannel.send(new DataChannel.Buffer(ByteBuffer.wrap(bytes), true));
    }

    public void close() {
        dataChannel.close();
    }
}
