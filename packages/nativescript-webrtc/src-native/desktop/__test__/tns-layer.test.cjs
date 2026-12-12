// The TNSRTC* desktop layer against webrtc.node:
//   cd packages/nativescript-webrtc
//   npx tsc src/desktop/index.ts --outDir /tmp/tns-desktop --rootDir . --module commonjs --target es2021 --skipLibCheck
//   echo "exports.Native = require('$PWD/src-native/desktop/target/debug/webrtc.node');" > /tmp/tns-desktop/native-module.js
//   TNS_DESKTOP=/tmp/tns-desktop/src/desktop/index.js node --test src-native/desktop/__test__/tns-layer.test.cjs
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
