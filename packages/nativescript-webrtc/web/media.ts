import * as TNS from './native';
import { defineEventHandlers, Event, EventInit, EventTarget } from './events';
import { notSupported, settle, toDOMException } from './errors';
import type { DisplayMediaStreamOptions, MediaDeviceKind, MediaStreamConstraints, MediaStreamTrackState, MediaTrackConstraints, MediaTrackSettings, MediaTrackSupportedConstraints } from './types';

const ILLEGAL = 'Illegal constructor';
const INTERNAL = Symbol('internal');

export function randomId(): string {
	const c = (globalThis as any).crypto;
	if (typeof c?.randomUUID === 'function') return c.randomUUID();
	let out = '';
	for (let i = 0; i < 36; i++) {
		if (i === 8 || i === 13 || i === 18 || i === 23) out += '-';
		else if (i === 14) out += '4';
		else out += (i === 19 ? 8 + ((Math.random() * 4) | 0) : (Math.random() * 16) | 0).toString(16);
	}
	return out;
}

const liveTracks = new Map<string, MediaStreamTrack>();

export class MediaStreamTrack extends EventTarget {
	/** @internal */
	_tns: TNS.TNSRTCMediaStreamTrack;
	/** @internal */
	_constraints: MediaTrackConstraints = {};
	private _id: string;
	private _kind: 'audio' | 'video';
	private _label: string;
	private _ended = false;
	contentHint = '';

	declare onended: ((event: Event) => void) | null;
	declare onmute: ((event: Event) => void) | null;
	declare onunmute: ((event: Event) => void) | null;

	/** Not constructible; tracks come from `mediaDevices` and `RTCPeerConnection`. */
	constructor(token?: any, tns?: TNS.TNSRTCMediaStreamTrack) {
		if (token !== INTERNAL) throw new TypeError(ILLEGAL);
		super();
		this._tns = tns;
		this._id = tns.id;
		this._kind = tns.kind === 'video' ? 'video' : 'audio';
		this._label = (tns as any).label ?? '';
		if (typeof (tns as any).onEnded === 'function') {
			(tns as any).onEnded(() => this._end(true));
		}
	}

	/** @internal One wrapper per live native track, so identity holds across events and getters. */
	static _from(tns: TNS.TNSRTCMediaStreamTrack | null | undefined): MediaStreamTrack | null {
		if (!tns) return null;
		const id = tns.id;
		let track = liveTracks.get(id);
		if (!track) {
			track = new MediaStreamTrack(INTERNAL, tns);
			liveTracks.set(id, track);
		}
		return track;
	}

	get id(): string {
		return this._id;
	}

	get kind(): 'audio' | 'video' {
		return this._kind;
	}

	get label(): string {
		return this._label;
	}

	get enabled(): boolean {
		return this._ended ? false : this._tns.enabled;
	}

	set enabled(value: boolean) {
		if (!this._ended) this._tns.enabled = !!value;
	}

	/** The mobile layers' `mute` reflects `enabled`, not the source; only the desktop layer reports a muted source. */
	get muted(): boolean {
		if (this._ended) return false;
		const tns = this._tns as any;
		return 'remote' in tns ? !!tns.mute : false;
	}

	get readyState(): MediaStreamTrackState {
		if (this._ended) return 'ended';
		return this._tns.readyState === 'ended' ? 'ended' : 'live';
	}

	getSettings(): MediaTrackSettings {
		const out: MediaTrackSettings = {};
		if (this._ended) return out;
		const settings: any = this._tns.settings;
		if (!settings) return out;
		for (const key of ['deviceId', 'groupId', 'width', 'height', 'frameRate', 'aspectRatio', 'facingMode', 'displaySurface']) {
			const value = settings[key];
			if (value == null || value === '' || (typeof value === 'number' && !(value > 0))) continue;
			out[key] = value;
		}
		return out;
	}

	getConstraints(): MediaTrackConstraints {
		return { ...this._constraints };
	}

	getCapabilities(): Record<string, any> {
		return {};
	}

	applyConstraints(constraints: MediaTrackConstraints = {}): Promise<void> {
		const tns = this._tns as any;
		if (typeof tns.applyConstraints !== 'function') return Promise.reject(notSupported('applyConstraints is not supported on this platform'));
		const flat = flattenConstraints(constraints);
		return settle(() => tns.applyConstraints(flat === true ? {} : flat), 'OverconstrainedError').then(() => {
			this._constraints = { ...constraints };
		});
	}

	clone(): MediaStreamTrack {
		const tns = this._tns as any;
		if (typeof tns.clone !== 'function') throw notSupported('MediaStreamTrack.clone is not supported on this platform');
		let native: TNS.TNSRTCMediaStreamTrack;
		try {
			native = tns.clone();
		} catch (e) {
			throw toDOMException(e, 'NotSupportedError');
		}
		const clone = MediaStreamTrack._from(native);
		clone._constraints = { ...this._constraints };
		clone.contentHint = this.contentHint;
		if (this._ended) clone._end(false);
		else clone.enabled = this.enabled;
		return clone;
	}

	stop(): void {
		if (this._ended) return;
		this._end(false);
		try {
			this._tns.stop();
		} catch (e) {}
	}

	/** @internal */
	_end(fire: boolean) {
		if (this._ended) return;
		this._ended = true;
		if (liveTracks.get(this._id) === this) liveTracks.delete(this._id);
		if (fire) this.dispatchEvent(new Event('ended'));
	}
}

defineEventHandlers(MediaStreamTrack.prototype, ['ended', 'mute', 'unmute']);

export interface MediaStreamTrackEventInit extends EventInit {
	track: MediaStreamTrack;
}

export class MediaStreamTrackEvent extends Event {
	readonly track: MediaStreamTrack;

	constructor(type: string, init: MediaStreamTrackEventInit) {
		super(type, init);
		this.track = init.track;
	}
}

export class MediaStream extends EventTarget {
	private _id: string;
	private _tracks: MediaStreamTrack[] = [];

	declare onaddtrack: ((event: MediaStreamTrackEvent) => void) | null;
	declare onremovetrack: ((event: MediaStreamTrackEvent) => void) | null;

	constructor(streamOrTracks?: MediaStream | MediaStreamTrack[]) {
		super();
		this._id = randomId();
		const tracks = streamOrTracks instanceof MediaStream ? streamOrTracks._tracks : Array.isArray(streamOrTracks) ? streamOrTracks : [];
		for (const track of tracks) {
			if (!(track instanceof MediaStreamTrack)) throw new TypeError('Expected a MediaStreamTrack');
			if (this._tracks.indexOf(track) < 0) this._tracks.push(track);
		}
	}

	/** @internal */
	static _create(id: string, tracks: MediaStreamTrack[]): MediaStream {
		const stream = new MediaStream(tracks);
		stream._id = id || stream._id;
		return stream;
	}

	get id(): string {
		return this._id;
	}

	get active(): boolean {
		for (const track of this._tracks) {
			if (track.readyState === 'live') return true;
		}
		return false;
	}

	getTracks(): MediaStreamTrack[] {
		return this._tracks.slice();
	}

	getAudioTracks(): MediaStreamTrack[] {
		return this._tracks.filter((t) => t.kind === 'audio');
	}

	getVideoTracks(): MediaStreamTrack[] {
		return this._tracks.filter((t) => t.kind === 'video');
	}

	getTrackById(id: string): MediaStreamTrack | null {
		for (const track of this._tracks) {
			if (track.id === id) return track;
		}
		return null;
	}

	addTrack(track: MediaStreamTrack): void {
		if (!(track instanceof MediaStreamTrack)) throw new TypeError('Expected a MediaStreamTrack');
		if (this._tracks.indexOf(track) < 0) {
			this._tracks.push(track);
			this._changed();
		}
	}

	removeTrack(track: MediaStreamTrack): void {
		const index = this._tracks.indexOf(track);
		if (index >= 0) {
			this._tracks.splice(index, 1);
			this._changed();
		}
	}

	clone(): MediaStream {
		return new MediaStream(this._tracks.map((t) => t.clone()));
	}

	/** @internal Tracks added by the peer connection fire `addtrack`, as in browsers. */
	_addRemoteTrack(track: MediaStreamTrack) {
		if (this._tracks.indexOf(track) >= 0) return;
		this._tracks.push(track);
		this._changed();
		this.dispatchEvent(new MediaStreamTrackEvent('addtrack', { track }));
	}

	/** @internal */
	_observers: Set<() => void> | null = null;

	private _changed() {
		if (this._observers) for (const observer of this._observers) observer();
	}
}

defineEventHandlers(MediaStream.prototype, ['addtrack', 'removetrack']);

export class MediaDeviceInfo {
	readonly deviceId: string;
	readonly groupId: string;
	readonly kind: MediaDeviceKind;
	readonly label: string;

	constructor(token: any, deviceId: string, groupId: string, kind: MediaDeviceKind, label: string) {
		if (token !== INTERNAL) throw new TypeError(ILLEGAL);
		this.deviceId = deviceId ?? '';
		this.groupId = groupId ?? '';
		this.kind = kind;
		this.label = label ?? '';
	}

	toJSON() {
		return { deviceId: this.deviceId, groupId: this.groupId, kind: this.kind, label: this.label };
	}
}

function pick(value: any): any {
	if (Array.isArray(value)) return value[0];
	if (value && typeof value === 'object') {
		const v = value.exact ?? value.ideal ?? value.max ?? value.min;
		return Array.isArray(v) ? v[0] : v;
	}
	return value;
}

const FLATTENED = ['deviceId', 'facingMode', 'width', 'height', 'frameRate'];

/** Reduces web constraints to the plain values the native layers take. */
export function flattenConstraints(value: boolean | MediaTrackConstraints | undefined): boolean | Record<string, any> {
	if (!value) return false;
	if (value === true || typeof value !== 'object') return true;
	const out: Record<string, any> = {};
	let any = false;
	for (const key of FLATTENED) {
		const v = pick(value[key]);
		if (v != null && v !== '') {
			out[key] = v;
			any = true;
		}
	}
	return any ? out : true;
}

function wrapStream(stream: TNS.TNSRTCMediaStream, audio: any, video: any): MediaStream {
	const tracks = stream.tracks.map((t) => {
		const track = MediaStreamTrack._from(t);
		const requested = track.kind === 'video' ? video : audio;
		track._constraints = requested && typeof requested === 'object' ? { ...requested } : {};
		return track;
	});
	return MediaStream._create(stream.id, tracks);
}

export class MediaDevices extends EventTarget {
	declare ondevicechange: ((event: Event) => void) | null;

	constructor(token?: any) {
		if (token !== INTERNAL) throw new TypeError(ILLEGAL);
		super();
	}

	getUserMedia(constraints: MediaStreamConstraints = {}): Promise<MediaStream> {
		const audio = flattenConstraints(constraints?.audio);
		const video = flattenConstraints(constraints?.video);
		if (!audio && !video) {
			return Promise.reject(new TypeError("Failed to execute 'getUserMedia': at least one of audio and video must be requested"));
		}
		return settle(() => TNS.TNSRTCMediaDevices.getUserMedia(new TNS.TNSRTCMediaStreamConstraints(audio, video)), 'NotReadableError').then((stream) => wrapStream(stream, constraints.audio, constraints.video));
	}

	getDisplayMedia(options: DisplayMediaStreamOptions = {}): Promise<MediaStream> {
		const video = flattenConstraints(options.video ?? true);
		const audio = flattenConstraints(options.audio);
		return settle(() => TNS.TNSRTCMediaDevices.getDisplayMedia(new TNS.TNSRTCMediaStreamConstraints(audio, video)), 'NotReadableError').then((stream) => wrapStream(stream, options.audio, options.video));
	}

	enumerateDevices(): Promise<MediaDeviceInfo[]> {
		return settle(() => TNS.TNSRTCMediaDevices.enumerateDevices()).then((devices) => devices.map((d) => new MediaDeviceInfo(INTERNAL, d.deviceId, d.groupId, d.kind as MediaDeviceKind, d.label)));
	}

	getSupportedConstraints(): MediaTrackSupportedConstraints {
		return { deviceId: true, facingMode: true, width: true, height: true, frameRate: true };
	}
}

defineEventHandlers(MediaDevices.prototype, ['devicechange']);

export const mediaDevices = new MediaDevices(INTERNAL);

/** @internal */
export const _internal = INTERNAL;

/** The web track for a `TNSRTC*` track, e.g. one from `TNSRTCVideoSource.createTrack()`. */
export function toMediaStreamTrack(track: TNS.TNSRTCMediaStreamTrack): MediaStreamTrack {
	return MediaStreamTrack._from(track);
}

/** The `TNSRTC*` track behind a web track, for APIs such as `TNSRTCVideoFrameReader`. */
export function toTNSRTCMediaStreamTrack(track: MediaStreamTrack): TNS.TNSRTCMediaStreamTrack {
	return track?._tns ?? null;
}
