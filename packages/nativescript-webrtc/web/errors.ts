const CODES: Record<string, number> = {
	IndexSizeError: 1,
	NotFoundError: 8,
	NotSupportedError: 9,
	InvalidStateError: 11,
	SyntaxError: 12,
	InvalidModificationError: 13,
	InvalidAccessError: 15,
	TypeMismatchError: 17,
	AbortError: 20,
};

export class DOMException extends Error {
	readonly code: number;

	constructor(message = '', name = 'Error') {
		super(message);
		Object.defineProperty(this, 'name', { value: name, configurable: true, writable: true });
		this.code = CODES[name] ?? 0;
	}
}

/** Native errors arrive as `Error`s whose name may already be set, as `NameError: message` strings, or as plain strings. */
export function toDOMException(error: any, fallbackName = 'OperationError'): Error {
	if (error instanceof DOMException) return error;
	if (error instanceof Error) {
		if (error.name && error.name !== 'Error') return new DOMException(error.message, error.name);
		return parse(error.message, fallbackName);
	}
	return parse(error == null ? '' : String(error?.localizedDescription ?? error), fallbackName);
}

function parse(message: string, fallbackName: string) {
	const sep = message.indexOf(': ');
	if (sep > 0) {
		const name = message.slice(0, sep);
		if (name !== 'Error' && name.endsWith('Error') && name.indexOf(' ') < 0) return new DOMException(message.slice(sep + 2), name);
	}
	return new DOMException(message, fallbackName);
}

export function invalidState(message: string) {
	return new DOMException(message, 'InvalidStateError');
}

export function notSupported(message: string) {
	return new DOMException(message, 'NotSupportedError');
}

/** Runs `call`, turning a synchronous throw into a rejection, and normalizes rejections to DOMExceptions. */
export function settle<T>(call: () => T | Promise<T>, fallbackName?: string): Promise<T> {
	try {
		return Promise.resolve(call()).catch((e) => {
			throw toDOMException(e, fallbackName);
		});
	} catch (e) {
		return Promise.reject(toDOMException(e, fallbackName));
	}
}
