import type * as TNS from './native';
import { defineEventHandlers, Event, EventInit, EventTarget, MessageEvent } from './events';
import { invalidState, toDOMException } from './errors';
import type { BinaryType, RTCDataChannelInit, RTCDataChannelState } from './types';

const INTERNAL = Symbol('internal');

export class RTCDataChannel extends EventTarget {
	/** @internal */
	_tns: TNS.TNSRTCDataChannel;
	private _init: RTCDataChannelInit;
	private _binaryType: BinaryType = 'arraybuffer';
	private _opened = false;
	private _closed = false;

	declare onopen: ((event: Event) => void) | null;
	declare onmessage: ((event: MessageEvent) => void) | null;
	declare onbufferedamountlow: ((event: Event) => void) | null;
	declare onclosing: ((event: Event) => void) | null;
	declare onclose: ((event: Event) => void) | null;
	declare onerror: ((event: Event) => void) | null;

	/** Not constructible; use `RTCPeerConnection.createDataChannel`. */
	constructor(token?: any, tns?: TNS.TNSRTCDataChannel, init?: RTCDataChannelInit) {
		if (token !== INTERNAL) throw new TypeError('Illegal constructor');
		super();
		this._tns = tns;
		this._init = init ?? {};
		tns.onOpen(() => this._announceOpen());
		tns.onClosing(() => this.dispatchEvent(new Event('closing')));
		tns.onClose(() => {
			if (this._closed) return;
			this._closed = true;
			this.dispatchEvent(new Event('close'));
		});
		tns.onBufferedAmountLow(() => this.dispatchEvent(new Event('bufferedamountlow')));
		tns.onMessage((data) => this.dispatchEvent(new MessageEvent('message', { data: this._binaryType === 'blob' && typeof data !== 'string' ? toBlob(data) : data })));
	}

	/** @internal */
	static _wrap(tns: TNS.TNSRTCDataChannel | null, init?: RTCDataChannelInit): RTCDataChannel | null {
		return tns ? new RTCDataChannel(INTERNAL, tns, init) : null;
	}

	/** @internal Remote channels can already be open when they are announced. */
	_announceOpen() {
		if (this._opened || this._closed) return;
		this._opened = true;
		this.dispatchEvent(new Event('open'));
	}

	get label(): string {
		return this._tns.label;
	}

	get id(): number | null {
		return this._tns.id ?? this._init.id ?? null;
	}

	get readyState(): RTCDataChannelState {
		return (this._tns.readyState as RTCDataChannelState) ?? 'closed';
	}

	get bufferedAmount(): number {
		return this._tns.bufferedAmount ?? 0;
	}

	get bufferedAmountLowThreshold(): number {
		return this._tns.bufferedAmountLowThreshold;
	}

	set bufferedAmountLowThreshold(value: number) {
		this._tns.bufferedAmountLowThreshold = value;
	}

	get ordered(): boolean {
		return this._init.ordered ?? true;
	}

	get maxPacketLifeTime(): number | null {
		return this._init.maxPacketLifeTime ?? null;
	}

	get maxRetransmits(): number | null {
		return this._init.maxRetransmits ?? null;
	}

	get protocol(): string {
		return this._init.protocol ?? '';
	}

	get negotiated(): boolean {
		return !!this._init.negotiated;
	}

	get binaryType(): BinaryType {
		return this._binaryType;
	}

	/** `'arraybuffer'` by default; `'blob'` needs a global `Blob`. */
	set binaryType(value: BinaryType) {
		if (value === 'arraybuffer' || (value === 'blob' && typeof Blob === 'function')) this._binaryType = value;
	}

	send(data: string | ArrayBuffer | ArrayBufferView): void {
		if (this.readyState !== 'open') {
			throw invalidState(`Failed to execute 'send' on 'RTCDataChannel': RTCDataChannel.readyState is '${this.readyState}'`);
		}
		if (typeof data !== 'string' && !(data instanceof ArrayBuffer) && !ArrayBuffer.isView(data)) {
			throw new TypeError("Failed to execute 'send' on 'RTCDataChannel': expected a string, ArrayBuffer or ArrayBufferView");
		}
		try {
			this._tns.send(data);
		} catch (e) {
			throw toDOMException(e, 'OperationError');
		}
	}

	close(): void {
		const state = this.readyState;
		if (state === 'closing' || state === 'closed') return;
		this._tns.close();
	}
}

defineEventHandlers(RTCDataChannel.prototype, ['open', 'message', 'bufferedamountlow', 'closing', 'close', 'error']);

function toBlob(data: ArrayBuffer) {
	return new Blob([data]);
}

export interface RTCDataChannelEventInit extends EventInit {
	channel: RTCDataChannel;
}

export class RTCDataChannelEvent extends Event {
	readonly channel: RTCDataChannel;

	constructor(type: string, init: RTCDataChannelEventInit) {
		super(type, init);
		this.channel = init.channel;
	}
}
