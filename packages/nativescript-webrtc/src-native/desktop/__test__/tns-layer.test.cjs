// The TNSRTC* desktop layer against webrtc.node:
//   cd packages/nativescript-webrtc
//   npx tsc src/desktop/index.ts --outDir /tmp/tns-desktop --rootDir . --module commonjs --target es2021 --skipLibCheck
//   echo "exports.Native = require('$PWD/src-native/desktop/target/debug/webrtc.node');" > /tmp/tns-desktop/native-module.js
//   TNS_DESKTOP=/tmp/tns-desktop/src/desktop/index.js node --expose-gc --test src-native/desktop/__test__/tns-layer.test.cjs
const { test } = require('node:test');
const assert = require('node:assert/strict');
const T = require(process.env.TNS_DESKTOP);

const timeout = (p, ms, what) => Promise.race([p, new Promise((_, r) => setTimeout(() => r(new Error('timed out: ' + what)), ms))]);

test('TNSRTC* loopback: data channel, video track, addstream, descriptions', async () => {
  const config = new T.TNSRTCConfiguration({ iceServers: [] });
  assert.equal(config.iceServers.length, 5, 'default STUN servers when none given');
  const a = new T.TNSRTCPeerConnection(new T.TNSRTCConfiguration({ iceServers: [new T.TNSRTCIceServer(['stun:127.0.0.1:9'])] }));
  const b = new T.TNSRTCPeerConnection(new T.TNSRTCConfiguration({ iceServers: [new T.TNSRTCIceServer(['stun:127.0.0.1:9'])] }));
  a.onIceCandidate((c) => { assert.ok(c instanceof T.TNSRTCIceCandidate); b.addIceCandidate(c).catch(() => {}); });
  b.onIceCandidate((c) => a.addIceCandidate(c).catch(() => {}));

  const source = new T.TNSRTCVideoSource(160, 120);
  const track = source.createTrack('pattern');
  assert.ok(track instanceof T.TNSRTCVideoTrack);
  const sender = a.addTrack(track, ['s1']);
  assert.ok(sender instanceof T.TNSRTCRtpSender);
  assert.equal(sender.track.id, track.id);
  const px = new Uint8Array(160 * 120 * 4).fill(200);
  const pump = setInterval(() => source.pushRgba(px, 160, 120), 33);

  const channel = a.createDataChannel('chat', { ordered: true });
  assert.ok(channel instanceof T.TNSRTCDataChannel);
  assert.throws(() => channel.send('too early'), (e) => e.name === 'InvalidStateError');

  const gotTrack = new Promise((r) => b.onTrack(r));
  const gotStream = new Promise((r) => b.onAddStream(r));
  const gotChannel = new Promise((r) => b.onDataChannel(r));
  const opened = new Promise((r) => channel.onOpen(r));

  try {
    const offer = await a.createOffer({ mandatory: [{ key: 'OfferToReceiveAudio', value: 'true' }] });
    assert.ok(offer instanceof T.TNSRTCSessionDescription);
    assert.equal(offer.type, 'offer');
    assert.equal(JSON.parse(offer.toJSON()).type, 'offer');
    await a.setLocalDescription(offer);
    await b.setRemoteDescription(new T.TNSRTCSessionDescription(offer.type, offer.sdp));
    const answer = await b.createAnswer({});
    await b.setLocalDescription(answer);
    await a.setRemoteDescription(answer);
    assert.equal(a.localDescription.type, 'offer');
    assert.equal(a.remoteDescription.type, 'answer');
    await assert.rejects(a.setRemoteDescription(new T.TNSRTCSessionDescription('answer', 'garbage')));

    const ev = await timeout(gotTrack, 10000, 'track');
    assert.ok(ev instanceof T.TNSRTCTrackEvent);
    assert.equal(ev.mediaTrack.kind, 'video');
    assert.equal(ev.streams[0].id, 's1');
    assert.equal(ev.transceiver.mid, '0');
    const stream = await timeout(gotStream, 10000, 'addstream');
    assert.equal(stream.videoTracks.length, 1);

    await timeout(opened, 10000, 'open');
    const remote = (await timeout(gotChannel, 10000, 'datachannel')).channel;
    assert.equal(remote.label, 'chat');
    const messages = [];
    const two = new Promise((r) => remote.onMessage((d) => { messages.push(d); if (messages.length === 2) r(); }));
    channel.send('hello');
    channel.send(new Uint16Array([1, 2]).subarray(1)); // a view with an offset
    await timeout(two, 10000, 'messages');
    assert.equal(messages[0], 'hello');
    assert.deepEqual([...new Uint8Array(messages[1])], [2, 0]);

    const devices = await T.TNSRTCMediaDevices.enumerateDevices();
    assert.ok(devices.every((d) => d instanceof T.TNSMediaDevicesInfo));
    assert.ok(['connected', 'connecting'].includes(a.connectionState), 'connectionState: ' + a.connectionState + ' ice: ' + a.iceConnectionState);
    const transceivers = a.getTransceivers();
    assert.equal(transceivers.length, 2, 'video + recvonly audio from OfferToReceiveAudio');
    assert.equal(transceivers[1].direction, 'recvonly');
  } finally {
    clearInterval(pump);
    track.stop();
    a.dispose();
    b.dispose();
  }
});

test('TNSRTCVideoFrameReader: reads pushed frames as RGBA', async () => {
  const source = new T.TNSRTCVideoSource(64, 48);
  const track = source.createTrack('reader');
  const reader = new T.TNSRTCVideoFrameReader(track);
  const px = new Uint8Array(64 * 48 * 4);
  for (let i = 0; i < px.length; i += 4) px.set([255, 0, 0, 255], i);
  const pump = setInterval(() => source.pushRgba(px, 64, 48), 20);
  try {
    const frames = [];
    await timeout(new Promise((resolve) => reader.onFrame((f) => { frames.push({ ...f, data: f.data.slice(0, 4) }); if (frames.length === 3) resolve(); })), 5000, 'frames');
    const f = frames[2];
    assert.equal(f.width, 64);
    assert.equal(f.height, 48);
    assert.ok(f.frameId > frames[0].frameId);
    assert.ok(f.data[0] > 200 && f.data[1] < 60 && f.data[2] < 60, 'red pixel: ' + [...f.data]);
    reader.track = null;
    assert.equal(reader.track, null);
  } finally {
    clearInterval(pump);
    reader.dispose();
    track.stop();
  }
});

async function loopback() {
  const a = new T.TNSRTCPeerConnection(new T.TNSRTCConfiguration({ iceServers: [new T.TNSRTCIceServer(['stun:127.0.0.1:9'])] }));
  const b = new T.TNSRTCPeerConnection(new T.TNSRTCConfiguration({ iceServers: [new T.TNSRTCIceServer(['stun:127.0.0.1:9'])] }));
  a.onIceCandidate((c) => b.addIceCandidate(c).catch(() => {}));
  b.onIceCandidate((c) => a.addIceCandidate(c).catch(() => {}));
  const source = new T.TNSRTCVideoSource(160, 120);
  const track = source.createTrack('pattern');
  const sender = a.addTrack(track, ['s1']);
  const px = new Uint8Array(160 * 120 * 4).fill(200);
  const pump = setInterval(() => source.pushRgba(px, 160, 120), 33);
  const gotTrack = new Promise((r) => b.onTrack(r));
  const offer = await a.createOffer();
  await a.setLocalDescription(offer);
  await b.setRemoteDescription(offer);
  const answer = await b.createAnswer();
  await b.setLocalDescription(answer);
  await a.setRemoteDescription(answer);
  const event = await timeout(gotTrack, 10000, 'track');
  const connected = new Promise((r) => {
    const check = () => a.connectionState === 'connected' && r();
    a.onConnectionStateChange(check);
    check();
  });
  await timeout(connected, 10000, 'connected');
  return {
    a, b, track, sender, receiver: event.receiver, remoteTrack: event.mediaTrack,
    close() { clearInterval(pump); track.stop(); a.dispose(); b.dispose(); },
  };
}

const ofType = (entries, type) => entries.filter((e) => e.type === type);

test('getStats: connection, sender and receiver', async () => {
  const link = await loopback();
  try {
    await new Promise((r) => setTimeout(r, 1500));
    const before = Date.now();
    const stats = await link.a.getStats();
    assert.ok(Array.isArray(stats));
    const outbound = ofType(stats, 'outbound-rtp');
    assert.equal(outbound.length, 1);
    assert.equal(outbound[0].kind, 'video');
    assert.ok(outbound[0].packetsSent > 0 && outbound[0].framesEncoded > 0, JSON.stringify(outbound[0]));
    const transport = ofType(stats, 'transport')[0];
    const pair = stats.find((e) => e.id === transport?.selectedCandidatePairId);
    assert.ok(pair && pair.state === 'succeeded', JSON.stringify(ofType(stats, 'candidate-pair')));
    assert.equal(typeof pair.priority, 'number');
    assert.equal(pair.writable, true);
    const local = stats.find((e) => e.id === pair.localCandidateId);
    assert.ok(local && local.isRemote === false && local.address, JSON.stringify(local));
    for (const entry of stats) {
      assert.equal(typeof entry.id, 'string');
      assert.ok(Math.abs(entry.timestamp - before) < 60000, `${entry.type} timestamp ${entry.timestamp} is not in ms`);
    }
    assert.ok(stats.some((e) => e.id === outbound[0].codecId && e.type === 'codec'));

    const inbound = ofType(await link.b.getStats(), 'inbound-rtp');
    assert.equal(inbound.length, 1);
    assert.ok(inbound[0].packetsReceived > 0 && inbound[0].frameWidth === 160, JSON.stringify(inbound[0]));
    assert.ok(!('totalSamplesReceived' in inbound[0]), JSON.stringify(inbound[0]));

    const senderStats = await link.sender.getStats();
    assert.equal(ofType(senderStats, 'outbound-rtp').length, 1);
    assert.equal(ofType(senderStats, 'inbound-rtp').length, 0);
    const receiverStats = await link.receiver.getStats();
    assert.equal(ofType(receiverStats, 'inbound-rtp').length, 1);
    assert.equal(ofType(receiverStats, 'outbound-rtp').length, 0);
  } finally {
    link.close();
  }
});

test('clone: independent tracks on one source', async () => {
  const source = new T.TNSRTCVideoSource(64, 48);
  const track = source.createTrack('original');
  const copy = track.clone();
  assert.ok(copy instanceof T.TNSRTCVideoTrack);
  assert.notEqual(copy.id, track.id);
  assert.equal(copy.label, 'original');
  assert.equal(copy.kind, 'video');
  assert.equal(copy.readyState, 'live');
  copy.enabled = false;
  assert.equal(track.enabled, true);
  copy.enabled = true;

  const reader = new T.TNSRTCVideoFrameReader(track);
  const copyReader = new T.TNSRTCVideoFrameReader(copy);
  const px = new Uint8Array(64 * 48 * 4).fill(128);
  const pump = setInterval(() => source.pushRgba(px, 64, 48), 20);
  const frames = (r, n) => timeout(new Promise((resolve) => { let count = 0; r.onFrame(() => ++count === n && resolve()); }), 5000, 'frames');
  try {
    await Promise.all([frames(reader, 2), frames(copyReader, 2)]);
    copy.stop();
    assert.equal(copy.readyState, 'ended');
    assert.equal(track.readyState, 'live');
    await frames(reader, 3);
    const ended = copy.clone();
    assert.equal(ended.readyState, 'ended');
    assert.notEqual(ended.id, copy.id);
  } finally {
    clearInterval(pump);
    reader.dispose();
    copyReader.dispose();
    track.stop();
  }

  const audio = new T.TNSRTCAudioSource(48000, 1).createTrack('tone');
  const audioCopy = audio.clone();
  assert.ok(audioCopy instanceof T.TNSRTCAudioTrack);
  audio.stop();
  assert.equal(audioCopy.readyState, 'live');
  audioCopy.stop();
});

test('clone: remote tracks throw NotSupportedError', async () => {
  const link = await loopback();
  try {
    assert.throws(() => link.remoteTrack.clone(), (e) => e.name === 'NotSupportedError');
  } finally {
    link.close();
  }
});

test('getCapabilities', () => {
  for (const Owner of [T.TNSRTCRtpSender, T.TNSRTCRtpReceiver]) {
    const video = Owner.getCapabilities('video');
    assert.ok(video.codecs.some((c) => c.mimeType === 'video/VP8' && c.clockRate === 90000 && c.channels === undefined));
    assert.ok(video.headerExtensions.length > 0 && video.headerExtensions.every((h) => typeof h.uri === 'string'));
    const audio = Owner.getCapabilities('audio');
    assert.ok(audio.codecs.some((c) => c.mimeType === 'audio/opus' && c.clockRate === 48000 && c.channels === 2));
    assert.equal(Owner.getCapabilities('data'), null);
  }
});

test('setCodecPreferences reorders the offer', async () => {
  const pc = new T.TNSRTCPeerConnection(new T.TNSRTCConfiguration({ iceServers: [new T.TNSRTCIceServer(['stun:127.0.0.1:9'])] }));
  try {
    const transceiver = pc.addTransceiver('video');
    const codecs = T.TNSRTCRtpReceiver.getCapabilities('video').codecs;
    const firstCodec = async () => {
      const sdp = (await pc.createOffer()).sdp.split('\r\n');
      const pt = sdp.find((l) => l.startsWith('m=video')).split(' ')[3];
      return sdp.find((l) => l.startsWith(`a=rtpmap:${pt} `)).split(' ')[1].split('/')[0];
    };
    assert.equal(await firstCodec(), 'VP8');
    const vp9 = codecs.filter((c) => c.mimeType.toLowerCase() === 'video/vp9');
    assert.ok(vp9.length > 0);
    transceiver.setCodecPreferences([...vp9, ...codecs.filter((c) => !vp9.includes(c))]);
    assert.equal(await firstCodec(), 'VP9');
    transceiver.setCodecPreferences([{ ...vp9[0], mimeType: 'VIDEO/vp9' }]);
    assert.equal(await firstCodec(), 'VP9');
    transceiver.setCodecPreferences([]);
    assert.equal(await firstCodec(), 'VP8');

    assert.throws(() => transceiver.setCodecPreferences([{ mimeType: 'video/bogus', clockRate: 90000 }]), (e) => e.name === 'InvalidModificationError');
    assert.throws(() => transceiver.setCodecPreferences([{ mimeType: 'video/VP8', clockRate: 48000 }]), (e) => e.name === 'InvalidModificationError');
    assert.throws(() => transceiver.setCodecPreferences([{ ...vp9[0], sdpFmtpLine: 'profile-id=9' }]), (e) => e.name === 'InvalidModificationError');
    assert.equal(await firstCodec(), 'VP8');
  } finally {
    pc.dispose();
  }
});

test('open channels keep receiving when nothing else references them', async () => {
  const config = () => new T.TNSRTCConfiguration({ iceServers: [new T.TNSRTCIceServer(['stun:127.0.0.1:9'])] });
  const a = new T.TNSRTCPeerConnection(config());
  const b = new T.TNSRTCPeerConnection(config());
  const early = [];
  let described = false;
  a.onIceCandidate((c) => (described ? b.addIceCandidate(c).catch(() => {}) : early.push(c)));
  b.onIceCandidate((c) => a.addIceCandidate(c).catch(() => {}));
  let received = 0;
  let far;
  b.onDataChannel(({ channel }) => {
    far = new WeakRef(channel);
    channel.onMessage(() => received++);
  });
  const near = a.createDataChannel('kept');
  const opened = new Promise((r) => near.onOpen(r));
  const collect = async () => {
    for (let i = 0; i < 5; i++) {
      global.gc?.();
      await new Promise((r) => setTimeout(r, 20));
    }
  };
  try {
    const offer = await a.createOffer({});
    await a.setLocalDescription(offer);
    await b.setRemoteDescription(offer);
    described = true;
    early.forEach((c) => b.addIceCandidate(c).catch(() => {}));
    const answer = await b.createAnswer({});
    await b.setLocalDescription(answer);
    await a.setRemoteDescription(answer);
    await timeout(opened, 10000, 'open');
    for (let i = 0; i < 5; i++) {
      await collect();
      near.send('x');
    }
    await collect();
    assert.equal(received, 5);
  } finally {
    a.close();
    b.close();
  }
  await collect();
  if (global.gc) assert.equal(far.deref(), undefined);
});
