import type * as TNS from './native';
import { Event, EventInit } from './events';
import { invalidState, notSupported, settle } from './errors';
import { MediaStream, MediaStreamTrack, randomId } from './media';
import type { RTCIceCandidate } from './description';
import type { RTCRtpEncodingParameters, RTCRtpReceiveParameters, RTCRtpSendParameters, RTCRtpTransceiverDirection } from './types';

const INTERNAL = Symbol('internal');

function emptyStats(): Promise<Map<string, any>> {
	return Promise.resolve(new Map());
}

function readParameters(tns: any) {
	const params: any = tns?.parameters ?? {};
	return {
		codecs: params.codecs ? Array.from(params.codecs as any[], (c: any) => ({ ...c })) : [],
		encodings: params.encodings ? Array.from(params.encodings as any[], (e: any) => ({ ...e })) : [],
		rtcp: { cname: params.rtcpCname ?? '', reducedSize: !!params.rtcpReducedSize },
	};
}

export class RTCRtpSender {
	/** @internal */
	_tns: TNS.TNSRTCRtpSender;
	private _transactionId: string | null = null;
	readonly transport = null;
	readonly rtcpTransport = null;
	readonly dtmf = null;

	/** Not constructible. */
	constructor(token?: any, tns?: TNS.TNSRTCRtpSender) {
		if (token !== INTERNAL) throw new TypeError('Illegal constructor');
		this._tns = tns;
	}

	/** @internal */
	static _wrap(tns: TNS.TNSRTCRtpSender | null | undefined): RTCRtpSender | null {
		return tns ? new RTCRtpSender(INTERNAL, tns) : null;
	}

	get track(): MediaStreamTrack | null {
		return MediaStreamTrack._from(this._tns.track);
	}

	replaceTrack(track: MediaStreamTrack | null): Promise<void> {
		if (track != null && !(track instanceof MediaStreamTrack)) return Promise.reject(new TypeError('Expected a MediaStreamTrack or null'));
		return settle(() => this._tns.replaceTrack(track ? track._tns : null), 'InvalidModificationError').then(() => undefined);
	}

	getParameters(): RTCRtpSendParameters {
		const params = readParameters(this._tns);
		this._transactionId = randomId();
		return { transactionId: this._transactionId, encodings: params.encodings as RTCRtpEncodingParameters[], codecs: params.codecs, headerExtensions: [], rtcp: params.rtcp };
	}

	setParameters(parameters: RTCRtpSendParameters): Promise<void> {
		const tns = this._tns as any;
		if (typeof tns.setParameters !== 'function') return Promise.reject(notSupported('RTCRtpSender.setParameters is not supported on this platform'));
		if (!parameters || parameters.transactionId !== this._transactionId) {
			return Promise.reject(invalidState('getParameters() must be called before setParameters()'));
		}
		this._transactionId = null;
		const current = readParameters(tns);
		return settle(() =>
			tns.setParameters({
				codecs: current.codecs,
				encodings: parameters.encodings ?? current.encodings,
				rtcpCname: current.rtcp.cname,
				rtcpReducedSize: current.rtcp.reducedSize,
			}),
		).then(() => undefined);
	}

	getStats(): Promise<Map<string, any>> {
		return emptyStats();
	}
}

export class RTCRtpReceiver {
	/** @internal */
	_tns: TNS.TNSRTCRtpReceiver;
	private _track: MediaStreamTrack | null;
	readonly transport = null;
	readonly rtcpTransport = null;

	/** Not constructible. */
	constructor(token?: any, tns?: TNS.TNSRTCRtpReceiver, track?: MediaStreamTrack | null) {
		if (token !== INTERNAL) throw new TypeError('Illegal constructor');
		this._tns = tns;
		this._track = track ?? MediaStreamTrack._from(tns.track);
	}

	/** @internal */
	static _wrap(tns: TNS.TNSRTCRtpReceiver | null | undefined, track?: MediaStreamTrack | null): RTCRtpReceiver | null {
		return tns ? new RTCRtpReceiver(INTERNAL, tns, track) : null;
	}

	get track(): MediaStreamTrack | null {
		return this._track;
	}

	getParameters(): RTCRtpReceiveParameters {
		const params = readParameters(this._tns);
		return { codecs: params.codecs, headerExtensions: [], rtcp: params.rtcp };
	}

	getContributingSources(): any[] {
		return [];
	}

	getSynchronizationSources(): any[] {
		return [];
	}

	getStats(): Promise<Map<string, any>> {
		return emptyStats();
	}
}

export class RTCRtpTransceiver {
	/** @internal */
	_tns: TNS.TNSRTCRtpTransceiver;
	readonly sender: RTCRtpSender;
	readonly receiver: RTCRtpReceiver;

	/** Not constructible. */
	constructor(token?: any, tns?: TNS.TNSRTCRtpTransceiver) {
		if (token !== INTERNAL) throw new TypeError('Illegal constructor');
		this._tns = tns;
		this.sender = RTCRtpSender._wrap(tns.sender);
		this.receiver = RTCRtpReceiver._wrap(tns.receiver);
	}

	/** @internal */
	static _wrap(tns: TNS.TNSRTCRtpTransceiver): RTCRtpTransceiver {
		return new RTCRtpTransceiver(INTERNAL, tns);
	}

	/** @internal Stable for the transceiver's lifetime on every backend. */
	static _key(tns: TNS.TNSRTCRtpTransceiver): string | null {
		return tns?.receiver?.track?.id ?? null;
	}

	get mid(): string | null {
		return this._tns.mid || null;
	}

	/** @internal */
	get _stopped(): boolean {
		return !!this._tns.stopped;
	}

	get direction(): RTCRtpTransceiverDirection {
		return this._stopped ? 'stopped' : ((this._tns.direction as RTCRtpTransceiverDirection) ?? 'inactive');
	}

	/** Linux, Windows and Xbox can't change a transceiver's direction after it is created. */
	set direction(value: RTCRtpTransceiverDirection) {
		if (value === this.direction) return;
		if (value === 'stopped') throw new TypeError("Use stop() to stop a transceiver");
		const tns = this._tns as any;
		if (typeof tns.setDirection !== 'function') throw notSupported("Changing a transceiver's direction is not supported on this platform");
		tns.setDirection(value);
	}

	get currentDirection(): RTCRtpTransceiverDirection | null {
		if (this._stopped) return 'stopped';
		return (this._tns.currentDirection as RTCRtpTransceiverDirection) || null;
	}

	stop(): void {
		this._tns.stop();
	}
}

export interface RTCTrackEventInit extends EventInit {
	receiver: RTCRtpReceiver;
	track: MediaStreamTrack;
	streams?: MediaStream[];
	transceiver: RTCRtpTransceiver | null;
}

export class RTCTrackEvent extends Event {
	readonly receiver: RTCRtpReceiver;
	readonly track: MediaStreamTrack;
	readonly streams: readonly MediaStream[];
	readonly transceiver: RTCRtpTransceiver | null;

	constructor(type: string, init: RTCTrackEventInit) {
		super(type, init);
		this.receiver = init.receiver;
		this.track = init.track;
		this.streams = Object.freeze((init.streams ?? []).slice());
		this.transceiver = init.transceiver;
	}
}

export interface RTCPeerConnectionIceEventInit extends EventInit {
	candidate?: RTCIceCandidate | null;
	url?: string | null;
}

export class RTCPeerConnectionIceEvent extends Event {
	readonly candidate: RTCIceCandidate | null;
	readonly url: string | null;

	constructor(type: string, init?: RTCPeerConnectionIceEventInit) {
		super(type, init);
		this.candidate = init?.candidate ?? null;
		this.url = init?.url ?? null;
	}
}
