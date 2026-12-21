import { TNSRTCDataChannelBase } from '../base/TNSRTCDataChannelBase';

function invalidState(message: string) {
    const error = new Error(message);
    error.name = 'InvalidStateError';
    return error;
}

export class TNSRTCDataChannel extends TNSRTCDataChannelBase {
    private _channel: NSCRTCDataChannel;
    private _callbacks: { [type: string]: (...args: any[]) => void } = {};
    private _bufferedAmountLowThreshold = 0;

    private constructor(channel: NSCRTCDataChannel) {
        super(channel);
        this._channel = channel;
        const owner = this;
        channel.onStateChange = (state) => owner._emit(state === 'closed' ? 'close' : state);
        channel.onMessage = (text) => owner._callbacks.message?.(text);
        channel.onBinaryMessage = (data) => owner._callbacks.message?.(interop.bufferFromData(data).slice(0));
        channel.onBufferedAmountChange = (previous, current) => {
            const threshold = owner._bufferedAmountLowThreshold;
            if (previous > threshold && current <= threshold) owner._emit('bufferedamountlow');
        };
        channel.attach();
    }

    public static fromNative(channel: NSCRTCDataChannel) {
        return channel ? new TNSRTCDataChannel(channel) : null;
    }

    private _emit(type: string) {
        this._callbacks[type]?.();
    }

    get label(): string {
        return this._channel.label;
    }

    get id(): number | null {
        const id = this._channel.channelId;
        return id < 0 ? null : id;
    }

    get readyState(): string {
        return this._channel.readyState;
    }

    get bufferedAmount(): number {
        return this._channel.bufferedAmount;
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
            sent = this._channel.sendBinary(NSData.dataWithBytesLength(view as any, view.byteLength));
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

    get ios() {
        return this._channel.dataChannel;
    }

    get instance() {
        return this._channel;
    }
}
