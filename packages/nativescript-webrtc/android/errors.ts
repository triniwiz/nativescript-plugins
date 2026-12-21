const PREFIXED = /^(?:[\w$.]+(?:Exception|Error): )?([A-Za-z]+Error): ([\s\S]*)$/;

function inferName(message: string): string {
    if (/wrong state|remote description was null|is closed|'closed'/i.test(message)) return 'InvalidStateError';
    if (/permission|denied|not allowed/i.test(message)) return 'NotAllowedError';
    if (/overconstrained/i.test(message)) return 'OverconstrainedError';
    if (/not found|no camera|no device/i.test(message)) return 'NotFoundError';
    if (/could not (start|open)|camera (error|disconnected)|in use/i.test(message)) return 'NotReadableError';
    if (/fingerprint|ufrag|does not match|doesn't match/i.test(message)) return 'InvalidAccessError';
    return null;
}

function messageOf(error: any): string {
    const native = error?.nativeException;
    if (native && typeof native.getMessage === 'function') {
        const message = native.getMessage();
        if (message) return message;
    }
    if (error instanceof Error) return error.message;
    return error == null ? '' : String(error);
}

/** Native failures read `NotFoundError: ...`; the prefix becomes `error.name`, else it is inferred from the message. */
export function toDomError(error: any, fallback = 'OperationError'): Error {
    if (error instanceof Error && error.name && error.name !== 'Error' && !(error as any).nativeException) return error;
    const message = messageOf(error);
    const match = PREFIXED.exec(message);
    const e = new Error(match ? match[2] : message);
    e.name = match ? match[1] : inferName(message) ?? fallback;
    return e;
}

export function domError(name: string, message: string): Error {
    const e = new Error(message);
    e.name = name;
    return e;
}
