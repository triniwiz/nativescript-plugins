import { MediaStream, MediaStreamTrack } from './media';

const bindings = new WeakMap<object, { stream: MediaStream; observer: () => void }>();

/**
 * Maps a web `MediaStream`/`MediaStreamTrack` to the native track a view renders. A view showing a
 * stream follows its first video track as tracks are added or removed, like `<video>`; `refresh`
 * reapplies the source.
 */
export function resolveViewSource(view: object, value: any, refresh: () => void): any {
	const bound = bindings.get(view);
	if (bound && bound.stream !== value) {
		bound.stream._observers?.delete(bound.observer);
		bindings.delete(view);
	}
	if (value instanceof MediaStream) {
		if (!bindings.has(view)) {
			(value._observers ??= new Set()).add(refresh);
			bindings.set(view, { stream: value, observer: refresh });
		}
		return value.getVideoTracks()[0]?._tns ?? null;
	}
	if (value instanceof MediaStreamTrack) return value.kind === 'video' ? value._tns : null;
	return value;
}
