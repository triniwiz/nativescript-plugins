export interface EventInit {
	bubbles?: boolean;
	cancelable?: boolean;
	composed?: boolean;
}

export class Event {
	readonly type: string;
	readonly bubbles: boolean;
	readonly cancelable: boolean;
	readonly composed: boolean;
	readonly timeStamp: number;
	readonly isTrusted = false;
	target: any = null;
	currentTarget: any = null;
	defaultPrevented = false;
	/** @internal */
	_stop = false;

	constructor(type: string, init?: EventInit) {
		this.type = String(type);
		this.bubbles = !!init?.bubbles;
		this.cancelable = !!init?.cancelable;
		this.composed = !!init?.composed;
		this.timeStamp = Date.now();
	}

	get eventPhase(): number {
		return this.currentTarget ? 2 : 0;
	}

	preventDefault(): void {
		if (this.cancelable) this.defaultPrevented = true;
	}

	stopPropagation(): void {}

	stopImmediatePropagation(): void {
		this._stop = true;
	}

	composedPath(): any[] {
		return this.target ? [this.target] : [];
	}
}

export interface MessageEventInit<T = any> extends EventInit {
	data?: T;
	origin?: string;
	lastEventId?: string;
}

export class MessageEvent<T = any> extends Event {
	readonly data: T;
	readonly origin: string;
	readonly lastEventId: string;
	readonly source = null;
	readonly ports: readonly any[] = [];

	constructor(type: string, init?: MessageEventInit<T>) {
		super(type, init);
		this.data = init?.data;
		this.origin = init?.origin ?? '';
		this.lastEventId = init?.lastEventId ?? '';
	}
}

export type EventListener = ((event: any) => void) | { handleEvent(event: any): void };

export interface AddEventListenerOptions {
	once?: boolean;
	passive?: boolean;
	capture?: boolean;
	signal?: { aborted: boolean; addEventListener(type: 'abort', listener: () => void): void };
}

interface Entry {
	listener: EventListener;
	once: boolean;
	removed: boolean;
}

export class EventTarget {
	private _listeners: Map<string, Entry[]> | null = null;

	addEventListener(type: string, listener: EventListener | null, options?: boolean | AddEventListenerOptions): void {
		if (!listener) return;
		const opts = typeof options === 'object' && options ? options : null;
		if (opts?.signal?.aborted) return;
		const listeners = (this._listeners ??= new Map());
		let list = listeners.get(type);
		if (!list) {
			list = [];
			listeners.set(type, list);
		}
		for (const entry of list) {
			if (entry.listener === listener) return;
		}
		list.push({ listener, once: !!opts?.once, removed: false });
		opts?.signal?.addEventListener('abort', () => this.removeEventListener(type, listener));
	}

	removeEventListener(type: string, listener: EventListener | null): void {
		const list = this._listeners?.get(type);
		if (!list || !listener) return;
		for (let i = 0; i < list.length; i++) {
			if (list[i].listener === listener) {
				list[i].removed = true;
				list.splice(i, 1);
				return;
			}
		}
	}

	dispatchEvent(event: Event): boolean {
		setTarget(event, this);
		const list = this._listeners?.get(event.type);
		if (list && list.length) {
			const snapshot = list.length === 1 ? [list[0]] : list.slice();
			for (const entry of snapshot) {
				if (entry.removed) continue;
				if (entry.once) this.removeEventListener(event.type, entry.listener);
				const listener = entry.listener;
				try {
					if (typeof listener === 'function') listener.call(this, event);
					else listener.handleEvent(event);
				} catch (e) {
					reportError(e);
				}
				if (event._stop) break;
			}
		}
		event.currentTarget = null;
		return !event.defaultPrevented;
	}
}

function setTarget(event: Event, target: EventTarget) {
	if (event instanceof Event) {
		event.target = target;
		event.currentTarget = target;
	} else {
		try {
			Object.defineProperty(event, 'target', { value: target, configurable: true });
			Object.defineProperty(event, 'currentTarget', { value: target, configurable: true });
		} catch (e) {}
	}
}

// Browsers report listener errors without interrupting dispatch; rethrowing would crash the app.
function reportError(error: any) {
	console.error(error);
}

/** Adds `on<type>` handler properties that behave like the DOM's: one slot per type, kept in listener order. */
export function defineEventHandlers(proto: object, types: string[]) {
	for (const type of types) {
		const slot = Symbol(`on${type}`);
		Object.defineProperty(proto, `on${type}`, {
			configurable: true,
			enumerable: true,
			get(this: any) {
				return this[slot]?.handler ?? null;
			},
			set(this: any, handler: ((event: any) => void) | null) {
				let state = this[slot];
				if (typeof handler !== 'function') handler = null;
				if (!state) {
					if (!handler) return;
					state = this[slot] = {
						handler,
						listener(this: any, event: any) {
							return state.handler?.call(this, event);
						},
					};
					this.addEventListener(type, state.listener);
				} else {
					state.handler = handler;
					if (!handler) {
						this.removeEventListener(type, state.listener);
						this[slot] = undefined;
					}
				}
			},
		});
	}
}
