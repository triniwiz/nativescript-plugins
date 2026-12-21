import { TNSRTCDataChannelBase } from '../base/TNSRTCDataChannelBase';

function invalidState(message: string) {
    const error = new Error(message);
    error.name = 'InvalidStateError';
    return error;
}

export class TNSRTCDataChannel extends TNSRTCDataChannelBase {
    private _channel: io.github.triniwiz.plugins.webrtc.NSCRTCDataChannel;
    private _callbacks: { [type: string]: (...args: any[]) => void } = {};
    private _bufferedAmountLowThreshold = 0;

    private constructor(channel: io.github.triniwiz.plugins.webrtc.NSCRTCDataChannel) {
        super(channel);
        this._channel = channel;
        const owner = this;
        channel.setListener(new io.github.triniwiz.plugins.webrtc.NSCRTCDataChannel.Listener({
            onStateChange(state: string) {
                owner._emit(state === 'closed' ? 'close' : state);
            },
            onMessage(text: string) {
                owner._callbacks.message?.(text);
            },
            onBinaryMessage(data) {
                const callback = owner._callbacks.message;
                if (!callback) return;
                const out = new Uint8Array(data.length);
                for (let i = 0; i < out.length; i++) out[i] = data[i] & 0xff;
                callback(out.buffer);
            },
            onBufferedAmountChange(previous: number, current: number) {
                const threshold = owner._bufferedAmountLowThreshold;
                if (Number(previous) > threshold && Number(current) <= threshold) owner._emit('bufferedamountlow');
            },
        }));
    }

    public static fromNative(channel) {
        return channel ? new TNSRTCDataChannel(channel) : null;
    }

    private _emit(type: string) {
        this._callbacks[type]?.();
    }

    get label(): string {
        return this._channel.getLabel();
    }

    get id(): number | null {
        const id = this._channel.getId();
        return id < 0 ? null : id;
    }

    get readyState(): string {
        return this._channel.getReadyState();
    }

    get bufferedAmount(): number {
        return Number(this._channel.getBufferedAmount());
    }

    get bufferedAmountLowThreshold(): number {
        return this._bufferedAmountLowThreshold;
    }

    set bufferedAmountLowThreshold(value: number) {
        this._bufferedAmountLowThreshold = Math.max(0, Number(value) || 0);
    }

    send(data: string | ArrayBuffer | ArrayBufferView): void {
        if (this.readyState !== 'open') {
            throw invalidState(`Failed to execute 'send' on 'RTCDataChannel': RTCDataChannel.readyState is '${this.readyState}'`);
        }
        let sent: boolean;
        if (typeof data === 'string') {
            sent = this._channel.sendText(data);
        } else {
            const view = data instanceof ArrayBuffer ? new Uint8Array(data) : new Uint8Array(data.buffer, data.byteOffset, data.byteLength);
            const bytes = Array.create('byte', view.length);
            for (let i = 0; i < view.length; i++) bytes[i] = (view[i] << 24) >> 24;
            sent = this._channel.sendBinary(bytes);
        }
        if (!sent) throw invalidState('RTCDataChannel send queue is full');
    }

    close(): void {
        this._channel.close();
    }

    onOpen(callback: () => void) {
        this._callbacks.open = callback;
    }

    onClosing(callback: () => void) {
        this._callbacks.closing = callback;
    }

    onClose(callback: () => void) {
        this._callbacks.close = callback;
    }

    onMessage(callback: (data: string | ArrayBuffer) => void) {
        this._callbacks.message = callback;
    }

    onBufferedAmountLow(callback: () => void) {
        this._callbacks.bufferedamountlow = callback;
    }

    get android() {
        return this._channel.getDataChannel();
    }

    get instance() {
        return this._channel;
    }
}
