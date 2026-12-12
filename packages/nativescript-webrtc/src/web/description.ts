import type { RTCIceCandidateInit, RTCSdpType, RTCSessionDescriptionInit } from './types';

const SDP_TYPES = ['offer', 'pranswer', 'answer', 'rollback'];

export class RTCSessionDescription {
	readonly type: RTCSdpType;
	readonly sdp: string;

	constructor(init: RTCSessionDescriptionInit) {
		if (!init || SDP_TYPES.indexOf(init.type) < 0) {
			throw new TypeError(`Failed to construct 'RTCSessionDescription': The provided value '${init?.type}' is not a valid enum value of type RTCSdpType.`);
		}
		this.type = init.type;
		this.sdp = init.sdp ?? '';
	}

	toJSON(): RTCSessionDescriptionInit {
		return { type: this.type, sdp: this.sdp };
	}
}

type ParsedCandidate = {
	foundation: string | null;
	component: 'rtp' | 'rtcp' | null;
	priority: number | null;
	address: string | null;
	protocol: 'udp' | 'tcp' | null;
	port: number | null;
	type: 'host' | 'srflx' | 'prflx' | 'relay' | null;
	tcpType: 'active' | 'passive' | 'so' | null;
	relatedAddress: string | null;
	relatedPort: number | null;
	usernameFragment: string | null;
};

function parseCandidate(candidate: string): ParsedCandidate {
	const out: ParsedCandidate = { foundation: null, component: null, priority: null, address: null, protocol: null, port: null, type: null, tcpType: null, relatedAddress: null, relatedPort: null, usernameFragment: null };
	let line = candidate;
	if (line.startsWith('a=')) line = line.slice(2);
	if (!line.startsWith('candidate:')) return out;
	const parts = line.slice(10).split(' ');
	if (parts.length < 8) return out;
	out.foundation = parts[0];
	out.component = parts[1] === '1' ? 'rtp' : parts[1] === '2' ? 'rtcp' : null;
	const protocol = parts[2].toLowerCase();
	out.protocol = protocol === 'udp' || protocol === 'tcp' ? protocol : null;
	out.priority = Number(parts[3]);
	out.address = parts[4];
	out.port = Number(parts[5]);
	out.type = parts[7] as ParsedCandidate['type'];
	for (let i = 8; i + 1 < parts.length; i += 2) {
		const value = parts[i + 1];
		switch (parts[i]) {
			case 'raddr':
				out.relatedAddress = value;
				break;
			case 'rport':
				out.relatedPort = Number(value);
				break;
			case 'tcptype':
				out.tcpType = value as ParsedCandidate['tcpType'];
				break;
			case 'ufrag':
				out.usernameFragment = value;
				break;
		}
	}
	return out;
}

export class RTCIceCandidate {
	readonly candidate: string;
	readonly sdpMid: string | null;
	readonly sdpMLineIndex: number | null;
	private _usernameFragment: string | null;
	private _parsed: ParsedCandidate | null = null;

	constructor(init: RTCIceCandidateInit = {}) {
		if (init.sdpMid == null && init.sdpMLineIndex == null) {
			throw new TypeError("Failed to construct 'RTCIceCandidate': sdpMid and sdpMLineIndex are both null.");
		}
		this.candidate = init.candidate ?? '';
		this.sdpMid = init.sdpMid ?? null;
		this.sdpMLineIndex = init.sdpMLineIndex ?? null;
		this._usernameFragment = init.usernameFragment ?? null;
	}

	private get _fields(): ParsedCandidate {
		return (this._parsed ??= parseCandidate(this.candidate));
	}

	get foundation() {
		return this._fields.foundation;
	}

	get component() {
		return this._fields.component;
	}

	get priority() {
		return this._fields.priority;
	}

	get address() {
		return this._fields.address;
	}

	get protocol() {
		return this._fields.protocol;
	}

	get port() {
		return this._fields.port;
	}

	get type() {
		return this._fields.type;
	}

	get tcpType() {
		return this._fields.tcpType;
	}

	get relatedAddress() {
		return this._fields.relatedAddress;
	}

	get relatedPort() {
		return this._fields.relatedPort;
	}

	get usernameFragment(): string | null {
		return this._usernameFragment ?? this._fields.usernameFragment;
	}

	toJSON(): RTCIceCandidateInit {
		return { candidate: this.candidate, sdpMid: this.sdpMid, sdpMLineIndex: this.sdpMLineIndex, usernameFragment: this.usernameFragment };
	}
}
