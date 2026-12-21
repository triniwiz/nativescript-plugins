export function domError(name: string, message: string): Error {
    const error = new Error(message);
    error.name = name;
    return error;
}

export function nativeStats(request: (listener: (json: string) => void) => void): Promise<Array<Record<string, any>>> {
    return new Promise((resolve, reject) => {
        try {
            request((json) => {
                try {
                    resolve(json ? JSON.parse(json) : []);
                } catch (e) {
                    reject(toDomError(e));
                }
            });
        } catch (e) {
            reject(toDomError(e));
        }
    });
}

export function nativeCapabilities<T>(json: string): T | null {
    return json ? JSON.parse(json) : null;
}

/** Native errors read `NotFoundError: ...`; the prefix becomes `error.name`. */
export function toDomError(error: any, fallbackName = 'OperationError'): Error {
    if (error instanceof Error) {
        return error;
    }
    const message = error == null ? '' : String(error);
    const index = message.indexOf(': ');
    if (index > 0) {
        const name = message.substring(0, index);
        if (name.endsWith('Error') && name.indexOf(' ') === -1) {
            return domError(name, message.substring(index + 2));
        }
    }
    return domError(fallbackName, message);
}
