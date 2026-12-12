// The web API shim (src/web) over the desktop layer and webrtc.node:
//   cd packages/nativescript-webrtc
//   npx tsc src/web/index.ts --outDir /tmp/tns-web --rootDir . --module commonjs --target es2021 --skipLibCheck
//   echo "exports.Native = require('$PWD/src-native/desktop/target/debug/webrtc.node');" > /tmp/tns-web/native-module.js
//   TNS_WEB=/tmp/tns-web node --test src-native/desktop/__test__/web-shim.test.cjs
const { test } = require('node:test');
const assert = require('node:assert/strict');
const W = require(process.env.TNS_WEB + '/src/web/index.js');
const T = require(process.env.TNS_WEB + '/src/desktop/index.js');

const timeout = (p, ms, what) => Promise.race([p, new Promise((_, r) => setTimeout(() => r(new Error('timed out: ' + what)), ms))]);
const next = (target, type) => new Promise((r) => target.addEventListener(type, r, { once: true }));

function pattern() {
  const source = new T.TNSRTCVideoSource(160, 120);
  const track = W.MediaStreamTrack._from(source.createTrack('pattern'));
  const px = new Uint8Array(160 * 120 * 4).fill(200);
  const pump = setInterval(() => source.pushRgba(px, 160, 120), 33);
  return { track, stop: () => { clearInterval(pump); track.stop(); } };
}

function link(a, b) {
  const ends = { a: false, b: false };
  a.onicecandidate = ({ candidate }) => (candidate ? b.addIceCandidate(candidate).catch(() => {}) : (ends.a = true));
  b.onicecandidate = ({ candidate }) => (candidate ? a.addIceCandidate(candidate.toJSON()).catch(() => {}) : (ends.b = true));
  return ends;
}

test('constructors and plain objects', () => {
  assert.throws(() => new W.MediaStreamTrack(), TypeError);
  assert.throws(() => new W.RTCSessionDescription({ type: 'bogus' }), TypeError);
  assert.throws(() => new W.RTCIceCandidate({ candidate: 'x' }), TypeError);
  const c = new W.RTCIceCandidate({ candidate: 'candidate:842163049 1 udp 1677729535 1.2.3.4 61665 typ srflx raddr 10.0.0.1 rport 61665 generation 0 ufrag abcd network-cost 999', sdpMid: '0', sdpMLineIndex: 0 });
  assert.equal(c.type, 'srflx');
  assert.equal(c.address, '1.2.3.4');
  assert.equal(c.port, 61665);
  assert.equal(c.protocol, 'udp');
  assert.equal(c.component, 'rtp');
  assert.equal(c.relatedPort, 61665);
  assert.equal(c.usernameFragment, 'abcd');
  assert.deepEqual(JSON.parse(JSON.stringify(c)).sdpMid, '0');
  const stream = new W.MediaStream();
  assert.match(stream.id, /^[0-9a-f-]{36}$/);
  assert.equal(stream.active, false);
  const pc = new W.RTCPeerConnection({ iceServers: [{ urls: 'stun:127.0.0.1:9' }] });
  assert.equal(pc.signalingState, 'stable');
  assert.equal(pc.getConfiguration().iceServers[0].urls, 'stun:127.0.0.1:9');
  assert.throws(() => pc.createDataChannel('x', { negotiated: true }), TypeError);
  pc.close();
  assert.equal(pc.signalingState, 'closed');
  assert.equal(pc.connectionState, 'closed');
  assert.throws(() => pc.createDataChannel('x'), (e) => e.name === 'InvalidStateError');
});

test('loopback: implicit setLocalDescription, tracks, identity, data channels', async () => {
  const a = new W.RTCPeerConnection({ iceServers: [] });
  const b = new W.RTCPeerConnection({ iceServers: [] });
  const ends = link(a, b);
  const { track, stop } = pattern();
  const local = new W.MediaStream([track]);

  try {
    await assert.rejects(b.addIceCandidate({ candidate: 'candidate:1 1 udp 1 1.2.3.4 9 typ host', sdpMid: '0' }), (e) => e.name === 'InvalidStateError');
    await b.addIceCandidate(null);

    const negotiation = next(a, 'negotiationneeded');
    const sender = a.addTrack(track, local);
    assert.ok(sender instanceof W.RTCRtpSender);
    assert.equal(sender.track, track);
    assert.equal(a.getSenders()[0], sender, 'getSenders returns the same sender');
    assert.throws(() => a.addTrack(track, local), (e) => e.name === 'InvalidAccessError');

    const chat = a.createDataChannel('chat', { ordered: true, protocol: 'json' });
    assert.equal(chat.readyState, 'connecting');
    assert.equal(chat.binaryType, 'arraybuffer');
    assert.throws(() => chat.send('too early'), (e) => e.name === 'InvalidStateError');
    await timeout(negotiation, 5000, 'negotiationneeded');

    const states = [];
    a.addEventListener('connectionstatechange', () => states.push(a.connectionState));
    const gotTrack = next(b, 'track');
    const gotChannel = next(b, 'datachannel');
    const opened = next(chat, 'open');

    await a.setLocalDescription();
    assert.equal(a.signalingState, 'have-local-offer');
    assert.equal(a.pendingLocalDescription.type, 'offer');
    const offer = JSON.parse(JSON.stringify(a.localDescription));
    assert.equal(offer.type, 'offer');
    await b.setRemoteDescription(offer);
    await b.setLocalDescription();
    assert.equal(b.localDescription.type, 'answer');
    await a.setRemoteDescription(b.localDescription);
    assert.equal(a.signalingState, 'stable');
    assert.equal(a.currentRemoteDescription.type, 'answer');
    assert.equal(a.localDescription, a.localDescription, 'stable description object');

    const ev = await timeout(gotTrack, 10000, 'track');
    assert.ok(ev instanceof W.RTCTrackEvent);
    assert.equal(ev.track.kind, 'video');
    assert.equal(ev.streams[0].id, local.id);
    assert.equal(ev.streams[0].getVideoTracks()[0], ev.track);
    assert.equal(ev.receiver.track, ev.track);
    assert.equal(ev.transceiver.mid, '0');
    assert.equal(b.getTransceivers()[0], ev.transceiver, 'getTransceivers returns the same transceiver');
    assert.equal(b.getReceivers()[0], ev.receiver);

    await timeout(opened, 10000, 'open');
    const remote = (await timeout(gotChannel, 10000, 'datachannel')).channel;
    assert.ok(remote instanceof W.RTCDataChannel);
    assert.equal(remote.label, 'chat');
    let remoteOpens = 0;
    remote.addEventListener('open', () => remoteOpens++);
    const messages = [];
    const two = new Promise((r) => (remote.onmessage = (e) => { messages.push(e.data); if (messages.length === 2) r(); }));
    chat.send('hello');
    chat.send(new Uint16Array([1, 2]).subarray(1));
    await timeout(two, 10000, 'messages');
    assert.equal(messages[0], 'hello');
    assert.deepEqual([...new Uint8Array(messages[1])], [2, 0]);

    for (let i = 0; i < 50 && a.connectionState !== 'connected'; i++) await new Promise((r) => setTimeout(r, 100));
    assert.equal(a.connectionState, 'connected');
    assert.ok(states.includes('connected'));
    assert.ok(['connected', 'completed'].includes(a.iceConnectionState));
    for (let i = 0; i < 50 && !(ends.a && ends.b); i++) await new Promise((r) => setTimeout(r, 100));
    assert.ok(ends.a && ends.b, 'end-of-candidates on both sides');
    assert.equal(a.iceGatheringState, 'complete');

    const replacement = pattern();
    await sender.replaceTrack(replacement.track);
    assert.equal(sender.track, replacement.track);
    await sender.replaceTrack(null);
    assert.equal(sender.track, null);
    replacement.stop();

    const params = sender.getParameters();
    assert.ok(params.transactionId);
    assert.ok(Array.isArray(params.encodings));
    const report = await a.getStats();
    const types = [...report.values()].map((s) => s.type);
    assert.ok(types.includes('outbound-rtp') && types.includes('candidate-pair'), types.join());

    const closed = next(remote, 'close');
    chat.close();
    assert.ok(['closing', 'closed'].includes(chat.readyState));
    await timeout(closed, 10000, 'remote close');
    assert.equal(remoteOpens, 0, 'remote open fires once, before the listener above');

    const receiverTrack = ev.track;
    b.close();
    assert.equal(receiverTrack.readyState, 'ended');
    assert.equal(b.getTransceivers()[0], ev.transceiver);
  } finally {
    stop();
    a.close();
    b.close();
  }
});

test('track clone and codec capabilities', () => {
  const { track, stop } = pattern();
  try {
    const copy = track.clone();
    assert.ok(copy instanceof W.MediaStreamTrack);
    assert.notEqual(copy, track);
    assert.notEqual(copy.id, track.id);
    assert.equal(copy.kind, 'video');
    assert.equal(copy.readyState, 'live');
    copy.stop();
    assert.equal(copy.readyState, 'ended');
    assert.equal(track.readyState, 'live');
  } finally {
    stop();
  }
  assert.ok(W.RTCRtpSender.getCapabilities('video').codecs.length > 0);
  assert.ok(W.RTCRtpReceiver.getCapabilities('audio').codecs.some((c) => c.mimeType === 'audio/opus'));
});

test('glare: an offer received in have-local-offer rolls back', async () => {
  const a = new W.RTCPeerConnection({ iceServers: [] });
  const b = new W.RTCPeerConnection({ iceServers: [] });
  try {
    a.createDataChannel('x');
    b.createDataChannel('y');
    await a.setLocalDescription();
    await b.setLocalDescription();
    await b.setRemoteDescription(a.localDescription);
    assert.equal(b.signalingState, 'have-remote-offer');
    await b.setLocalDescription();
    await a.setRemoteDescription(b.localDescription);
    assert.equal(a.signalingState, 'stable');
  } finally {
    a.close();
    b.close();
  }
});

test('mediaDevices', async () => {
  assert.equal(typeof W.mediaDevices.getUserMedia, 'function');
  await assert.rejects(W.mediaDevices.getUserMedia({}), TypeError);
  const devices = await W.mediaDevices.enumerateDevices();
  assert.ok(devices.every((d) => d instanceof W.MediaDeviceInfo && typeof d.toJSON().kind === 'string'));
  assert.equal(W.mediaDevices.getSupportedConstraints().deviceId, true);
});

test('EventTarget semantics', () => {
  const target = new W.RTCPeerConnection({ iceServers: [] });
  const calls = [];
  const listener = () => calls.push('listener');
  target.addEventListener('signalingstatechange', listener);
  target.addEventListener('signalingstatechange', listener);
  target.onsignalingstatechange = () => calls.push('handler');
  target.addEventListener('signalingstatechange', () => calls.push('once'), { once: true });
  target.dispatchEvent(new W.Event('signalingstatechange'));
  target.dispatchEvent(new W.Event('signalingstatechange'));
  assert.deepEqual(calls, ['listener', 'handler', 'once', 'listener', 'handler']);
  target.onsignalingstatechange = null;
  assert.equal(target.onsignalingstatechange, null);
  target.close();
});
