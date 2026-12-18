import { Common } from './common';

export class SocketIO extends Common {
	protected socket: NSCSocketIO;

	auth_payload?: unknown;

	/**
	 * Class Constructor
	 * args[0]: Connection URL as String
	 * args[1]: Connection Options
	 */
	constructor(...args: any[]) {
		super();

		let opts = {} as any;
		let urlComponent;
		let count;
		let connectParams = {};
		const config = NSCSocketIOConfiguration.new();
		switch (args.length) {
			case 2:
				urlComponent = NSURLComponents.alloc().initWithString(args[0]);
				const obj = args[1];
				const keys = Object.keys(obj);

				count = urlComponent.queryItems ? urlComponent.queryItems.count : 0;
				for (let i = 0; i < count; i++) {
					const component = urlComponent.queryItems.objectAtIndex(i);
					const componentObj = {};
					componentObj[component.name] = component.value;
					Object.assign(connectParams, componentObj);
				}

				keys.forEach((key) => {
					if (key === 'query') {
						let query = obj[key];
						if (typeof query === 'object') {
							const queryKeys = Object.keys(query);
							for (let queryKey of queryKeys) {
								const value = query[queryKey];
								Object.assign(connectParams, {
									[queryKey]: value,
								});
							}
						} else if (typeof query === 'string') {
							if (query.startsWith('?')) {
								query = query.replace('?', '');
							}

							const optionsQuery = query
								.split('&')
								.map((p) => p.split('='))
								.reduce((obj, pair) => {
									const [key, value] = pair.map(decodeURIComponent);
									return { ...obj, [key]: value };
								}, {});

							Object.assign(connectParams, optionsQuery);
						}
					} else if (key === 'auth') {
						this.auth_payload = obj[key];
					} else if (key === 'debug' && obj[key]) {
						config.log = true;
					} else if (key === 'cookie') {
						const cookie = (Array.isArray(obj[key]) ? obj[key].join(';') : obj[key]) as string;
						const properties = {};
						properties[NSHTTPCookiePath] = '/';
						properties[NSHTTPCookieDomain] = (urlComponent.scheme || '') + '://' + (urlComponent.host || '');
						cookie.split(';').forEach((item, index) => {
							if (item.trim() === 'Secure') {
								properties[NSHTTPCookieSecure] = true;
							} else if (item.trim() === 'HttpOnly') {
							} else {
								const keyVal = item.trim();
								if (item.indexOf('=') > -1) {
									const keyValItems = keyVal.split('=');
									const key = keyValItems[0];
									const val = keyValItems[1];
									if (index === 0) {
										properties[NSHTTPCookieName] = key;
										properties[NSHTTPCookieValue] = val;
									} else {
										switch (key) {
											case 'path':
											case 'Path':
												properties[NSHTTPCookiePath] = val;
												break;
											case 'domain':
											case 'Domain':
												properties[NSHTTPCookieDomain] = val;
												break;
											case 'expires':
											case 'Expires':
												properties[NSHTTPCookieExpires] = val;
												break;
											case 'max-age':
											case 'Max-Age':
												properties[NSHTTPCookieMaximumAge] = val;
												break;
											default:
										}
									}
								}
							}
						});
						const props: NSDictionary<string, any> = NSDictionary.dictionaryWithDictionary(properties as any);
						const native_cookie = NSHTTPCookie.cookieWithProperties(props);
						if (native_cookie) {
							config.cookies = NSArray.arrayWithObject(native_cookie);
						}
					} else if (key === 'transports') {
						const transports = obj[key];
						if (Array.isArray(transports) && transports.length === 1) {
							if (transports.indexOf('websocket') > -1) {
								config.forceWebsockets = true;
							} else if (transports.indexOf('polling') > -1) {
								config.forcePolling = true;
							}
						}
					} else if (key === 'extraHeaders') {
						const extraHeaders = obj[key];
						if (extraHeaders && typeof extraHeaders === 'object') {
							const headers = {};
							Object.keys(extraHeaders).forEach((header) => {
								headers[header] = String(extraHeaders[header]);
							});
							config.extraHeaders = headers as never;
						}
					} else if (!applyOption(config, key, obj[key])) {
						opts[key] = serialize(obj[key]);
					}
				});
				if (opts.connectParams === null) {
					delete opts.connectParams;
				}

				Object.assign(opts, { connectParams: connectParams });
				config.connectParams = connectParams as never;

				this.socket = NSCSocketIO.alloc().init(args[0], config);
				break;
			case 3:
				const s = args.pop();
				this.socket = s;
				break;
			default:
				urlComponent = NSURLComponents.alloc().initWithString(args[0]);

				count = urlComponent.queryItems ? urlComponent.queryItems.count : 0;
				for (let i = 0; i < count; i++) {
					const component = urlComponent.queryItems.objectAtIndex(i);
					const componentObj = {};
					componentObj[component.name] = component.value;
					Object.assign(connectParams, componentObj);
				}

				if (urlComponent.queryItems) {
					config.connectParams = connectParams as never;
				}

				this.socket = this.socket = NSCSocketIO.alloc().init(args[0], config);
				break;
		}
	}

	connect() {
		if (!this.connected) {
			this.socket.connect(this.auth_payload as any);
		}
	}

	disconnect() {
		this.socket.disconnect();
	}

	get connected(): boolean {
		return this.socket.connected;
	}

	on(event: string, callback: (...payload) => void): () => void {
		const off = this.socket.onCallback(event, (data, ack) => {
			dispatch(callback, data, ack);
		});

		return () => {
			off();
		};
	}

	once(event: string, callback: (...payload) => void): () => void {
		const off = this.socket.onceCallback(event, (data, ack) => {
			dispatch(callback, data, ack);
		});

		return () => {
			off();
		};
	}

	off(event: string) {
		this.socket.off(event);
	}

	emit(event: string, ...payload: any[]): void {
		if (!event) {
			return console.error('Emit Failed: No Event argument');
		}

		// Check for ack callback
		let ack = payload.pop();
		// Remove ack if final argument is not a function
		if (ack && typeof ack !== 'function') {
			payload.push(ack);
			ack = null;
		}

		// Serialize Emit
		const final = (<any>payload).map(serialize);

		if (ack) {
			const _ack = function (args) {
				ack.apply(null, deserialize(args));
			};
			this.socket.emit(event, final, (args) => {
				_ack(args);
			});
		} else {
			// Emit without Ack Callback
			this.socket.emit(event, final, null);
		}
	}

	joinNamespace(nsp: string): SocketIO {
		return new SocketIO(null, null, this.socket.joinNamespaceWithNsp(nsp));
	}

	leaveNamespace(): void {
		this.socket.leaveNamespace();
	}
}

function dispatch(callback: (...payload) => void, data: NSArray<any>, ack: (p1: NSArray<any> | any[]) => void) {
	const count = data ? data.count : 0;
	const args = new Array(ack ? count + 1 : count);
	for (let i = 0; i < count; i++) {
		args[i] = deserialize(data.objectAtIndex(i));
	}
	if (ack) {
		args[count] = function (...values) {
			const items = new Array(values.length);
			for (let i = 0; i < values.length; i++) {
				items[i] = serialize(values[i]);
			}
			ack(items);
		};
	}
	callback.apply(null, args);
}

function toSeconds(ms: any): number {
	const value = Number(ms);
	if (!isFinite(value) || value < 0) {
		return -1;
	}
	return Math.ceil(value / 1000);
}

function applyOption(config: NSCSocketIOConfiguration, key: string, value: any): boolean {
	switch (key) {
		case 'path':
			config.path = String(value);
			return true;
		case 'secure':
			config.secure = !!value;
			return true;
		case 'forceNew':
			config.forceNew = !!value;
			return true;
		case 'compress':
			config.compress = !!value;
			return true;
		case 'log':
			config.log = !!value;
			return true;
		case 'forceWebsockets':
			config.forceWebsockets = !!value;
			return true;
		case 'forcePolling':
			config.forcePolling = !!value;
			return true;
		case 'reconnection':
		case 'reconnects':
			config.reconnects = !!value;
			return true;
		case 'reconnectionAttempts':
		case 'reconnectAttempts':
			config.reconnectAttempts = value === Infinity ? -1 : Number(value);
			return true;
		case 'reconnectionDelay':
		case 'reconnectWait':
			(config as any).reconnectWait = toSeconds(value);
			return true;
		case 'reconnectionDelayMax':
		case 'reconnectWaitMax':
			(config as any).reconnectWaitMax = toSeconds(value);
			return true;
		case 'randomizationFactor':
			(config as any).randomizationFactor = Number(value);
			return true;
		default:
			return false;
	}
}

export function serialize(data: any): any {
	switch (typeof data) {
		case 'string':
		case 'boolean':
		case 'number': {
			return data;
		}

		case 'object': {
			if (data instanceof Date) {
				return data.toJSON();
			}

			if (!data) {
				return NSNull.new();
			}

			if (Array.isArray(data)) {
				return NSArray.arrayWithArray((<any>data).map(serialize));
			}

			let node = {} as any;
			Object.keys(data).forEach(function (key) {
				let value = data[key];
				node[key] = serialize(value);
			});
			return NSDictionary.dictionaryWithDictionary(node);
		}

		default:
			return NSNull.new();
	}
}

export function deserialize(data): any {
	if (data instanceof NSNull) {
		return null;
	}

	if (data instanceof NSArray) {
		let array = [];
		for (let i = 0, n = data.count; i < n; i++) {
			array[i] = deserialize(data.objectAtIndex(i));
		}
		return array;
	}

	if (data instanceof NSDictionary) {
		let dict = {};
		for (let i = 0, n = data.allKeys.count; i < n; i++) {
			let key = data.allKeys.objectAtIndex(i);
			dict[key] = deserialize(data.objectForKey(key));
		}
		return dict;
	}

	return data;
}

export function connect(uri: string, options?: any): SocketIO {
	let socketio = new SocketIO(uri, options || {});
	socketio.connect();
	return socketio;
}
