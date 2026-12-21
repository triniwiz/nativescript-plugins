import * as TNS from './native';
import { defineEventHandlers, Event, EventTarget } from './events';
import { DOMException, invalidState, notSupported, settle, toDOMException } from './errors';
import { RTCIceCandidate, RTCSessionDescription } from './description';
import { RTCDataChannel, RTCDataChannelEvent } from './data-channel';
import { MediaStream, MediaStreamTrack } from './media';
import { RTCPeerConnectionIceErrorEvent, RTCPeerConnectionIceEvent, RTCRtpReceiver, RTCRtpSender, RTCRtpTransceiver, RTCTrackEvent } from './rtp';
import { RTCStatsReport, statsReport } from './stats';
import type {
	RTCAnswerOptions,
	RTCConfiguration,
	RTCDataChannelInit,
	RTCIceCandidateInit,
	RTCIceConnectionState,
	RTCIceGatheringState,
	RTCLocalSessionDescriptionInit,
	RTCOfferOptions,
	RTCPeerConnectionState,
	RTCRtpTransceiverInit,
	RTCSdpType,
	RTCSessionDescriptionInit,
	RTCSignalingState,
} from './types';

const SDP_TYPES = ['offer', 'pranswer', 'answer', 'rollback'];
const noop = () => {};

function copyConfiguration(config: RTCConfiguration): RTCConfiguration {
	return {
		iceServers: (config.iceServers ?? []).map((s) => ({ ...s, urls: Array.isArray(s.urls) ? s.urls.slice() : s.urls })),
		iceTransportPolicy: config.iceTransportPolicy ?? 'all',
		bundlePolicy: config.bundlePolicy ?? 'balanced',
		rtcpMuxPolicy: config.rtcpMuxPolicy ?? 'require',
		iceCandidatePoolSize: config.iceCandidatePoolSize ?? 0,
	};
}

function toNativeConfiguration(config: RTCConfiguration) {
	const iceServers = config.iceServers.map((server) => {
		if (!server || server.urls == null) throw new TypeError("Failed to construct 'RTCPeerConnection': an iceServers entry has no urls");
		const urls = Array.isArray(server.urls) ? server.urls.map(String) : [String(server.urls)];
		return new TNS.TNSRTCIceServer(urls, server.username, server.credential);
	});
	return new TNS.TNSRTCConfiguration({
		iceServers,
		iceTransportPolicy: config.iceTransportPolicy as any,
		bundlePolicy: config.bundlePolicy as any,
		rtcpMuxPolicy: config.rtcpMuxPolicy as any,
		iceCandidatePoolSize: config.iceCandidatePoolSize,
		sdpSemantics: 'unified-plan' as any,
	});
}

function offerConstraints(options?: RTCOfferOptions): TNS.TNSRTCMediaConstraints {
	const mandatory: { key: string; value: string }[] = [];
	if (options?.offerToReceiveAudio != null) mandatory.push({ key: 'OfferToReceiveAudio', value: String(!!options.offerToReceiveAudio) });
	if (options?.offerToReceiveVideo != null) mandatory.push({ key: 'OfferToReceiveVideo', value: String(!!options.offerToReceiveVideo) });
	if (options?.iceRestart) mandatory.push({ key: 'IceRestart', value: 'true' });
	return { mandatory, optional: [] };
}

function toNativeDescription(type: RTCSdpType, sdp: string) {
	return new TNS.TNSRTCSessionDescription(type as any, sdp ?? '');
}

export class RTCPeerConnection extends EventTarget {
	private _pc: TNS.TNSRTCPeerConnection;
	private _configuration: RTCConfiguration;
	private _closed = false;
	private _chain: Promise<unknown> = Promise.resolve();
	private _transceivers = new Map<string, RTCRtpTransceiver>();
	private _remoteStreams = new Map<string, MediaStream>();
	private _states: Record<string, string> = { connection: 'new', ice: 'new', gathering: 'new', signaling: 'stable' };
	private _negotiationNeeded = false;
	private _negotiationScheduled = false;
	private _local: RTCSessionDescription | null = null;
	private _remote: RTCSessionDescription | null = null;

	declare onicecandidate: ((event: RTCPeerConnectionIceEvent) => void) | null;
	declare onicecandidateerror: ((event: RTCPeerConnectionIceErrorEvent) => void) | null;
	declare ontrack: ((event: RTCTrackEvent) => void) | null;
	declare ondatachannel: ((event: RTCDataChannelEvent) => void) | null;
	declare onnegotiationneeded: ((event: Event) => void) | null;
	declare onconnectionstatechange: ((event: Event) => void) | null;
	declare oniceconnectionstatechange: ((event: Event) => void) | null;
	declare onicegatheringstatechange: ((event: Event) => void) | null;
	declare onsignalingstatechange: ((event: Event) => void) | null;

	constructor(configuration: RTCConfiguration = {}) {
		super();
		this._configuration = copyConfiguration(configuration ?? {});
		this._pc = new TNS.TNSRTCPeerConnection(toNativeConfiguration(this._configuration));
		this._listen();
	}

	private _listen() {
		const pc = this._pc as any;
		pc.onIceCandidate((c: any) => {
			if (this._closed || !c) return;
			const candidate = new RTCIceCandidate({ candidate: c.candidate || c.sdp || '', sdpMid: c.sdpMid ?? null, sdpMLineIndex: c.sdpMLineIndex ?? (c.sdpMid == null ? 0 : null) });
			this.dispatchEvent(new RTCPeerConnectionIceEvent('icecandidate', { candidate }));
		});
		pc.onIceCandidateError?.((e: TNS.TNSRTCIceCandidateErrorEvent) => {
			if (this._closed || !e) return;
			this.dispatchEvent(new RTCPeerConnectionIceErrorEvent('icecandidateerror', e));
		});
		pc.onIceGatheringStateChange(() => {
			const state = this.iceGatheringState;
			if (!this._stateChanged('gathering', 'icegatheringstatechange', state)) return;
			if (state === 'complete') this.dispatchEvent(new RTCPeerConnectionIceEvent('icecandidate', { candidate: null }));
		});
		pc.onIceConnectionStateChange?.(() => this._stateChanged('ice', 'iceconnectionstatechange', this.iceConnectionState));
		pc.onConnectionStateChange(() => this._stateChanged('connection', 'connectionstatechange', this.connectionState));
		pc.onSignalingStateChange(() => {
			const state = this.signalingState;
			if (this._stateChanged('signaling', 'signalingstatechange', state) && state === 'stable' && this._negotiationNeeded) this._scheduleNegotiationNeeded();
		});
		pc.onNegotiationNeeded(() => {
			if (this._closed) return;
			this._negotiationNeeded = true;
			this._scheduleNegotiationNeeded();
		});
		pc.onTrack((event: TNS.TNSRTCTrackEvent) => this._onTrack(event));
		pc.onDataChannel((event: TNS.TNSRTCDataChannelEvent) => {
			if (this._closed) return;
			const channel = RTCDataChannel._wrap(event.channel);
			if (!channel) return;
			this.dispatchEvent(new RTCDataChannelEvent('datachannel', { channel }));
			if (channel.readyState === 'open') channel._announceOpen();
		});
	}

	private _detach() {
		const pc = this._pc as any;
		for (const name of ['onIceCandidate', 'onIceCandidateError', 'onIceGatheringStateChange', 'onIceConnectionStateChange', 'onConnectionStateChange', 'onSignalingStateChange', 'onNegotiationNeeded', 'onTrack', 'onDataChannel']) {
			try {
				pc[name]?.(noop);
			} catch (e) {}
		}
	}

	private _stateChanged(key: string, type: string, value: string): boolean {
		if (this._closed || this._states[key] === value) return false;
		this._states[key] = value;
		this.dispatchEvent(new Event(type));
		return true;
	}

	// libwebrtc can report negotiation as needed mid-negotiation; browsers hold the event until the signaling state is stable.
	private _scheduleNegotiationNeeded() {
		if (this._negotiationScheduled) return;
		this._negotiationScheduled = true;
		setTimeout(() => {
			this._negotiationScheduled = false;
			if (this._closed || !this._negotiationNeeded || this.signalingState !== 'stable') return;
			this._negotiationNeeded = false;
			this.dispatchEvent(new Event('negotiationneeded'));
		});
	}

	private _onTrack(event: TNS.TNSRTCTrackEvent) {
		if (this._closed) return;
		const transceiver = event.transceiver ? this._wrapTransceiver(event.transceiver) : null;
		const track = transceiver?.receiver?.track ?? MediaStreamTrack._from(event.mediaTrack);
		if (!track) return;
		const receiver = transceiver?.receiver ?? RTCRtpReceiver._wrap(event.receiver, track);
		const streams: MediaStream[] = [];
		for (const native of event.streams ?? []) {
			const id = native.id;
			let stream = this._remoteStreams.get(id);
			if (stream) {
				stream._addRemoteTrack(track);
			} else {
				stream = MediaStream._create(id, [track]);
				this._remoteStreams.set(id, stream);
			}
			streams.push(stream);
		}
		this.dispatchEvent(new RTCTrackEvent('track', { track, streams, receiver, transceiver }));
	}

	private _wrapTransceiver(native: TNS.TNSRTCRtpTransceiver): RTCRtpTransceiver {
		const key = RTCRtpTransceiver._key(native);
		let transceiver = key ? this._transceivers.get(key) : undefined;
		if (!transceiver) {
			transceiver = RTCRtpTransceiver._wrap(native);
			if (key) this._transceivers.set(key, transceiver);
		}
		return transceiver;
	}

	private _enqueue<T>(operation: () => Promise<T>): Promise<T> {
		const run = this._chain.then(() => {
			if (this._closed) throw invalidState('The RTCPeerConnection is closed');
			return operation();
		});
		this._chain = run.catch(noop);
		return run;
	}

	private _throwIfClosed() {
		if (this._closed) throw invalidState('The RTCPeerConnection is closed');
	}

	private _description(native: TNS.TNSRTCSessionDescription | null, cached: RTCSessionDescription | null): RTCSessionDescription | null {
		if (!native || !native.type) return null;
		const type = native.type as RTCSdpType;
		const sdp = native.sdp ?? '';
		return cached && cached.type === type && cached.sdp === sdp ? cached : new RTCSessionDescription({ type, sdp });
	}

	get localDescription(): RTCSessionDescription | null {
		return (this._local = this._description(this._pc.localDescription, this._local));
	}

	get remoteDescription(): RTCSessionDescription | null {
		return (this._remote = this._description(this._pc.remoteDescription, this._remote));
	}

	get pendingLocalDescription(): RTCSessionDescription | null {
		const state = this.signalingState;
		return state === 'have-local-offer' || state === 'have-local-pranswer' ? this.localDescription : null;
	}

	get currentLocalDescription(): RTCSessionDescription | null {
		return this.pendingLocalDescription ? null : this.localDescription;
	}

	get pendingRemoteDescription(): RTCSessionDescription | null {
		const state = this.signalingState;
		return state === 'have-remote-offer' || state === 'have-remote-pranswer' ? this.remoteDescription : null;
	}

	get currentRemoteDescription(): RTCSessionDescription | null {
		return this.pendingRemoteDescription ? null : this.remoteDescription;
	}

	get signalingState(): RTCSignalingState {
		if (this._closed) return 'closed';
		return ((this._pc as any).signalingState as RTCSignalingState) ?? 'stable';
	}

	get connectionState(): RTCPeerConnectionState {
		if (this._closed) return 'closed';
		return (this._pc.connectionState as RTCPeerConnectionState) ?? 'new';
	}

	get iceConnectionState(): RTCIceConnectionState {
		if (this._closed) return 'closed';
		return ((this._pc as any).iceConnectionState as RTCIceConnectionState) ?? 'new';
	}

	get iceGatheringState(): RTCIceGatheringState {
		if (this._closed) return this._states.gathering as RTCIceGatheringState;
		return ((this._pc as any).iceGatheringState as RTCIceGatheringState) ?? 'new';
	}

	get canTrickleIceCandidates(): boolean | null {
		return this.remoteDescription ? true : null;
	}

	readonly sctp = null;

	private _createOffer(options?: RTCOfferOptions): Promise<RTCSessionDescription> {
		return settle(() => this._pc.createOffer(offerConstraints(options))).then((d) => new RTCSessionDescription({ type: d.type as RTCSdpType, sdp: d.sdp }));
	}

	private _createAnswer(): Promise<RTCSessionDescription> {
		return settle(() => this._pc.createAnswer({ mandatory: [], optional: [] })).then((d) => new RTCSessionDescription({ type: d.type as RTCSdpType, sdp: d.sdp }));
	}

	createOffer(options?: RTCOfferOptions): Promise<RTCSessionDescription> {
		return this._enqueue(() => this._createOffer(options));
	}

	createAnswer(options?: RTCAnswerOptions): Promise<RTCSessionDescription> {
		return this._enqueue(() => {
			const state = this.signalingState;
			if (state !== 'have-remote-offer' && state !== 'have-local-pranswer') {
				throw invalidState(`Failed to execute 'createAnswer': The RTCPeerConnection's signalingState is '${state}'`);
			}
			return this._createAnswer();
		});
	}

	/** With no description (or one without `sdp`), creates the offer or answer the signaling state calls for. */
	setLocalDescription(description?: RTCLocalSessionDescriptionInit): Promise<void> {
		return this._enqueue(async () => {
			let type = description?.type;
			let sdp = description?.sdp;
			if (type != null && SDP_TYPES.indexOf(type) < 0) throw new TypeError(`Invalid RTCSdpType '${type}'`);
			if (type !== 'rollback' && !sdp) {
				const state = this.signalingState;
				const created = state === 'have-remote-offer' || state === 'have-local-pranswer' ? await this._createAnswer() : await this._createOffer();
				type = created.type;
				sdp = created.sdp;
			}
			await settle(() => this._pc.setLocalDescription(toNativeDescription(type, sdp ?? '')), 'InvalidModificationError');
		});
	}

	/** An offer received in `have-local-offer` rolls the local offer back first, as browsers do. */
	setRemoteDescription(description: RTCSessionDescriptionInit): Promise<void> {
		if (!description || SDP_TYPES.indexOf(description.type) < 0) {
			return Promise.reject(new TypeError("Failed to execute 'setRemoteDescription': a description with a valid type is required"));
		}
		return this._enqueue(async () => {
			if (description.type === 'offer' && this.signalingState === 'have-local-offer') {
				await settle(() => this._pc.setLocalDescription(toNativeDescription('rollback', '')), 'InvalidStateError');
			}
			await settle(() => this._pc.setRemoteDescription(toNativeDescription(description.type, description.sdp ?? '')), 'InvalidAccessError');
		});
	}

	addIceCandidate(candidate?: RTCIceCandidateInit | RTCIceCandidate | null): Promise<void> {
		if (candidate == null || !candidate.candidate) {
			return this._enqueue(() => Promise.resolve());
		}
		if (candidate.sdpMid == null && candidate.sdpMLineIndex == null) {
			return Promise.reject(new TypeError("Failed to execute 'addIceCandidate': sdpMid and sdpMLineIndex are both null"));
		}
		return this._enqueue(() => {
			if (!this._pc.remoteDescription) throw invalidState("Failed to execute 'addIceCandidate': The remote description was null");
			const native = new TNS.TNSRTCIceCandidate(candidate.candidate, candidate.sdpMid ?? null, candidate.sdpMLineIndex ?? 0);
			return settle(() => this._pc.addIceCandidate(native), 'OperationError').then(() => undefined);
		});
	}

	addTrack(track: MediaStreamTrack, ...streams: MediaStream[]): RTCRtpSender {
		this._throwIfClosed();
		if (!(track instanceof MediaStreamTrack)) throw new TypeError("Failed to execute 'addTrack': parameter 1 is not of type 'MediaStreamTrack'");
		const senders = this.getSenders();
		for (const sender of senders) {
			if (sender.track === track) throw new DOMException('A sender already exists for the track.', 'InvalidAccessError');
		}
		let native: TNS.TNSRTCRtpSender | void;
		try {
			native = this._pc.addTrack(track._tns, streams.map((s) => s.id));
		} catch (e) {
			throw toDOMException(e, 'InvalidAccessError');
		}
		for (const transceiver of this.getTransceivers()) {
			if (transceiver.sender.track === track) return transceiver.sender;
		}
		const sender = RTCRtpSender._wrap(native || null);
		if (!sender) throw new DOMException('Failed to add the track', 'OperationError');
		return sender;
	}

	removeTrack(sender: RTCRtpSender): void {
		this._throwIfClosed();
		if (!(sender instanceof RTCRtpSender)) throw new TypeError("Failed to execute 'removeTrack': parameter 1 is not of type 'RTCRtpSender'");
		const pc = this._pc as any;
		if (typeof pc.removeTrack !== 'function') throw notSupported('removeTrack is not supported on this platform');
		try {
			pc.removeTrack(sender._tns);
		} catch (e) {
			throw toDOMException(e, 'InvalidAccessError');
		}
	}

	addTransceiver(trackOrKind: MediaStreamTrack | 'audio' | 'video', init: RTCRtpTransceiverInit = {}): RTCRtpTransceiver {
		this._throwIfClosed();
		const pc = this._pc as any;
		if (typeof pc.addTransceiver !== 'function') throw notSupported('addTransceiver is not supported on this platform');
		let target: any;
		if (trackOrKind instanceof MediaStreamTrack) target = trackOrKind._tns;
		else if (trackOrKind === 'audio' || trackOrKind === 'video') target = trackOrKind;
		else throw new TypeError(`Failed to execute 'addTransceiver': '${trackOrKind}' is not a valid media kind`);
		let native: TNS.TNSRTCRtpTransceiver;
		try {
			native = pc.addTransceiver(target, { direction: init.direction ?? 'sendrecv', streamIds: (init.streams ?? []).map((s) => s.id) });
		} catch (e) {
			throw toDOMException(e, 'InvalidAccessError');
		}
		return this._wrapTransceiver(native);
	}

	getTransceivers(): RTCRtpTransceiver[] {
		const pc = this._pc as any;
		if (this._closed || typeof pc.getTransceivers !== 'function') return Array.from(this._transceivers.values());
		return (pc.getTransceivers() as TNS.TNSRTCRtpTransceiver[]).map((t) => this._wrapTransceiver(t));
	}

	getSenders(): RTCRtpSender[] {
		if (typeof (this._pc as any).getTransceivers !== 'function') {
			return (this._pc.getSenders?.() ?? []).map((s) => RTCRtpSender._wrap(s));
		}
		return this.getTransceivers()
			.filter((t) => !t._stopped)
			.map((t) => t.sender);
	}

	getReceivers(): RTCRtpReceiver[] {
		return this.getTransceivers()
			.filter((t) => !t._stopped)
			.map((t) => t.receiver);
	}

	createDataChannel(label: string, init: RTCDataChannelInit = {}): RTCDataChannel {
		this._throwIfClosed();
		if (init.negotiated && init.id == null) throw new TypeError("Failed to execute 'createDataChannel': negotiated channels need an id");
		if (init.maxPacketLifeTime != null && init.maxRetransmits != null) {
			throw new TypeError("Failed to execute 'createDataChannel': maxPacketLifeTime and maxRetransmits are mutually exclusive");
		}
		const native: Record<string, any> = {};
		if (init.ordered != null) native.ordered = !!init.ordered;
		if (init.maxPacketLifeTime != null) native.maxPacketLifeTime = init.maxPacketLifeTime;
		if (init.maxRetransmits != null) native.maxRetransmits = init.maxRetransmits;
		if (init.protocol != null) native.protocol = String(init.protocol);
		if (init.negotiated != null) native.negotiate = !!init.negotiated;
		if (init.id != null) native.id = init.id;
		let channel: TNS.TNSRTCDataChannel;
		try {
			channel = this._pc.createDataChannel(String(label ?? ''), native);
		} catch (e) {
			throw toDOMException(e, 'OperationError');
		}
		if (!channel) throw new DOMException('Failed to create the data channel', 'OperationError');
		return RTCDataChannel._wrap(channel, init);
	}

	/** With a track, the stats of the one sender or receiver that carries it. */
	getStats(selector?: MediaStreamTrack | null): Promise<RTCStatsReport> {
		if (selector == null) return statsReport(this._pc);
		if (!(selector instanceof MediaStreamTrack)) return Promise.reject(new TypeError("Failed to execute 'getStats': parameter 1 is not of type 'MediaStreamTrack'"));
		const senders = this.getSenders().filter((s) => s.track === selector);
		const receivers = this.getReceivers().filter((r) => r.track === selector);
		if (senders.length + receivers.length !== 1) {
			return Promise.reject(new DOMException('The track must belong to exactly one sender or receiver of this connection', 'InvalidAccessError'));
		}
		return (senders[0] ?? receivers[0]).getStats();
	}

	restartIce(): void {
		if (this._closed) return;
		(this._pc as any).restartIce?.();
	}

	getConfiguration(): RTCConfiguration {
		return copyConfiguration(this._configuration);
	}

	setConfiguration(configuration: RTCConfiguration = {}): void {
		this._throwIfClosed();
		const pc = this._pc as any;
		if (typeof pc.setConfiguration !== 'function') throw notSupported('setConfiguration is not supported on this platform');
		const next = copyConfiguration(configuration);
		if (next.bundlePolicy !== this._configuration.bundlePolicy || next.rtcpMuxPolicy !== this._configuration.rtcpMuxPolicy) {
			throw new DOMException('bundlePolicy and rtcpMuxPolicy cannot be changed', 'InvalidModificationError');
		}
		pc.setConfiguration(toNativeConfiguration(next));
		this._configuration = next;
	}

	close(): void {
		if (this._closed) return;
		const transceivers = this.getTransceivers();
		this._states.gathering = this.iceGatheringState;
		this._closed = true;
		this._detach();
		try {
			this._pc.close();
		} catch (e) {}
		for (const transceiver of transceivers) transceiver.receiver?.track?._end(false);
		this._remoteStreams.clear();
	}
}

defineEventHandlers(RTCPeerConnection.prototype, ['icecandidate', 'icecandidateerror', 'track', 'datachannel', 'negotiationneeded', 'connectionstatechange', 'iceconnectionstatechange', 'icegatheringstatechange', 'signalingstatechange']);
