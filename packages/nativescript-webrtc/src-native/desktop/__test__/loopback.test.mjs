// node --test __test__/*.test.mjs   (WEBRTC_NODE overrides the debug build)
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';
import { copyFileSync, existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

const here = path.dirname(fileURLToPath(import.meta.url));
const require = createRequire(import.meta.url);

function loadAddon() {
  if (process.env.WEBRTC_NODE) return require(process.env.WEBRTC_NODE);
  const ext = process.platform === 'darwin' ? 'dylib' : process.platform === 'win32' ? 'dll' : 'so';
  const prefix = process.platform === 'win32' ? '' : 'lib';
  const built = path.join(here, '..', 'target', 'debug', `${prefix}webrtc_napi.${ext}`);
  const node = path.join(here, '..', 'target', 'debug', 'webrtc.node');
  if (existsSync(built)) copyFileSync(built, node);
  return require(node);
}

const W = loadAddon();

const withTimeout = (p, ms, what) =>
  Promise.race([p, new Promise((_, rej) => setTimeout(() => rej(new Error(`timed out: ${what}`)), ms))]);

/** Wires two connections together (trickle ICE) and returns per-connection event queues. */
function pair() {
  const a = new W.NSCRTCPeerConnection({ iceServers: [] });
  const b = new W.NSCRTCPeerConnection({ iceServers: [] });
  const events = { a: [], b: [] };
  const waiters = [];
  const notify = () => waiters.splice(0).forEach((w) => w());
  const route = (self, other, name) => (e) => {
    events[name].push(e);
    if (e.type === 'icecandidate' && e.candidate) {
      other.addIceCandidate({ candidate: e.candidate, sdpMid: e.sdpMid, sdpMLineIndex: e.sdpMLineIndex }).catch(() => {});
    }
    notify();
  };
  a.setEventHandler(route(a, b, 'a'));
  b.setEventHandler(route(b, a, 'b'));
  const until = (name, pred, what, ms = 10000) =>
    withTimeout(
      new Promise((resolve) => {
        const check = () => {
          const hit = events[name].find(pred);
          if (hit) resolve(hit);
          else waiters.push(check);
        };
        check();
      }),
      ms,
      what,
    );
  return { a, b, events, until };
}

async function negotiate(a, b) {
  const offer = await a.createOffer();
  assert.equal(offer.type, 'offer');
  await a.setLocalDescription(offer);
  assert.equal(a.signalingState, 'have-local-offer');
  assert.equal(a.localDescription?.type, 'offer', 'pending local description is exposed');
  await b.setRemoteDescription(offer);
  const answer = await b.createAnswer();
  await b.setLocalDescription(answer);
  await a.setRemoteDescription(answer);
  assert.equal(a.signalingState, 'stable');
}

test('bad descriptions and candidates reject instead of throwing', async () => {
  const pc = new W.NSCRTCPeerConnection({ iceServers: [] });
  const p1 = pc.setRemoteDescription({ type: 'answer', sdp: 'garbage' });
  assert.ok(p1 instanceof Promise);
  await assert.rejects(p1);
  await assert.rejects(pc.setLocalDescription({ type: 'bogus', sdp: '' }));
  await assert.rejects(pc.addIceCandidate({ candidate: 'not a candidate', sdpMid: '0', sdpMLineIndex: 0 }));
  await pc.addIceCandidate({ candidate: '', sdpMid: '0', sdpMLineIndex: 0 });
  pc.close();
});

test('version', () => {
  assert.match(W.version(), /^\d+\.\d+\.\d+/);
});

test('data channel: bufferedAmount grows on send, drains and fires bufferedamountlow once', async () => {
  const { a, b, until } = pair();
  const dcA = a.createDataChannel('bulk', { ordered: true });
  const eventsA = [];
  const opened = new Promise((r) =>
    dcA.setEventHandler((e) => {
      eventsA.push(e.type);
      if (e.type === 'open') r();
    }),
  );
  await negotiate(a, b);
  const { channel: dcB } = await until('b', (e) => e.type === 'datachannel', 'remote datachannel');
  let received = 0;
  dcB.setEventHandler((e) => {
    if (e.type === 'message') received += e.data.byteLength;
  });
  await withTimeout(opened, 10000, 'channel open');

  const chunk = new Uint8Array(64 * 1024);
  const total = chunk.byteLength * 32;
  dcA.bufferedAmountLowThreshold = 256 * 1024;
  assert.equal(dcA.bufferedAmount, 0);
  for (let i = 0; i < 32; i++) dcA.send(chunk);
  assert.ok(dcA.bufferedAmount > 0 && dcA.bufferedAmount <= total, `bufferedAmount right after send: ${dcA.bufferedAmount}`);

  await withTimeout(
    (async () => {
      while (received < total || dcA.bufferedAmount > 0) await new Promise((r) => setTimeout(r, 10));
    })(),
    10000,
    'drain',
  );
  assert.equal(dcA.bufferedAmount, 0);
  assert.equal(eventsA.filter((t) => t === 'bufferedamountlow').length, 1);
  a.close();
  b.close();
});

test('data channel: text and binary both ways', async () => {
  const { a, b, until } = pair();
  const dcA = a.createDataChannel('chat', { ordered: true });
  const messagesA = [];
  dcA.setEventHandler((e) => e.type === 'message' && messagesA.push(e.data));
  const opened = new Promise((r) => {
    const prev = [];
    dcA.setEventHandler((e) => {
      if (e.type === 'open') r();
      if (e.type === 'message') messagesA.push(e.data);
      prev.push(e);
    });
  });

  await negotiate(a, b);
  const { channel: dcB } = await until('b', (e) => e.type === 'datachannel', 'remote datachannel');
  assert.equal(dcB.label, 'chat');
  const messagesB = [];
  dcB.setEventHandler((e) => e.type === 'message' && messagesB.push(e.data));

  await withTimeout(opened, 10000, 'channel open');
  assert.equal(dcA.readyState, 'open');
  await until('a', (e) => e.type === 'connectionstatechange' && e.state === 'connected', 'connected');
  assert.equal(a.connectionState, 'connected');

  dcA.send('hello from a');
  dcA.send(new Uint8Array([1, 2, 3, 250]));
  await withTimeout(
    (async () => {
      while (messagesB.length < 2) await new Promise((r) => setTimeout(r, 10));
    })(),
    5000,
    'messages at b',
  );
  assert.equal(messagesB[0], 'hello from a');
  assert.ok(messagesB[1] instanceof ArrayBuffer, 'binary arrives as ArrayBuffer');
  assert.deepEqual([...new Uint8Array(messagesB[1])], [1, 2, 3, 250]);

  dcB.send('hi back');
  await withTimeout(
    (async () => {
      while (messagesA.length < 1) await new Promise((r) => setTimeout(r, 10));
    })(),
    5000,
    'message at a',
  );
  assert.equal(messagesA[0], 'hi back');

  assert.throws(() => new W.NSCRTCPeerConnection({ iceTransportPolicy: 'bogus' }), /iceTransportPolicy/);
  a.close();
  b.close();
  assert.equal(a.signalingState, 'closed');
});

test('video: pushed frames arrive at the remote renderer', async () => {
  const { a, b, until } = pair();
  const width = 320, height = 240;
  const source = new W.NSCRTCVideoSource(width, height);
  const track = source.createTrack('test-pattern');
  assert.equal(track.kind, 'video');
  assert.equal(track.readyState, 'live');
  const sender = a.addTrack(track, ['stream-1']);
  assert.equal(sender.track.id, track.id, 'sender.track maps back to the local wrapper');
  assert.equal(sender.track.label, 'test-pattern');

  // Solid orange frames.
  const pixels = new Uint8Array(width * height * 4);
  for (let i = 0; i < pixels.length; i += 4) pixels.set([255, 128, 0, 255], i);
  const pump = setInterval(() => source.pushRgba(pixels, width, height), 33);

  try {
    await negotiate(a, b);
    const ev = await until('b', (e) => e.type === 'track', 'remote track');
    assert.equal(ev.track.kind, 'video');
    assert.equal(ev.track.remote, true);
    assert.deepEqual(ev.streams.map((s) => s.id), ['stream-1']);
    assert.equal(ev.transceiver.mid, '0');

    const renderer = new W.NSCVideoRenderer();
    const frames = [];
    renderer.setEventHandler((e) => frames.push(e));
    renderer.setTrack(ev.track);
    await withTimeout(
      (async () => {
        while (!frames.some((f) => f.type === 'frame')) await new Promise((r) => setTimeout(r, 20));
      })(),
      15000,
      'first remote frame',
    );
    assert.equal(renderer.videoWidth, width);
    assert.equal(renderer.videoHeight, height);
    const out = new Uint8Array(width * height * 4);
    assert.equal(renderer.readPixels(out), true);
    const mid = ((height / 2) * width + width / 2) * 4;
    const [r, g, bl, al] = out.subarray(mid, mid + 4);
    // Lossy codec + YUV round trip: allow some slack.
    assert.ok(Math.abs(r - 255) < 24 && Math.abs(g - 128) < 24 && bl < 24 && al === 255, `got rgba(${r},${g},${bl},${al})`);

    // View settings exist everywhere; native views only on Linux (GTK) and Windows/Xbox (XAML).
    assert.equal(renderer.mirror, false);
    renderer.mirror = true;
    assert.equal(renderer.mirror, true);
    assert.equal(renderer.objectFit, 'contain');
    renderer.objectFit = 'cover';
    assert.equal(renderer.objectFit, 'cover');
    assert.throws(() => (renderer.objectFit = 'stretch'));
    if (process.platform !== 'linux') assert.equal(renderer.widget, 0);
    if (process.platform !== 'win32') {
      assert.throws(() => renderer.attachSurfaceImageSource('0x1', width, height));
      assert.equal(renderer.present(), false);
    }
    renderer.dispose();
  } finally {
    clearInterval(pump);
    track.stop();
    assert.equal(track.readyState, 'ended');
    a.close();
    b.close();
  }
});

test('media devices: enumerate does not throw', () => {
  const devices = W.NSCMediaDevices.enumerateDevices();
  assert.ok(Array.isArray(devices));
  for (const d of devices) assert.ok(['audioinput', 'audiooutput', 'videoinput'].includes(d.kind));
});

test('audio: pushed PCM reaches the remote side', async () => {
  const { a, b, until } = pair();
  assert.throws(() => new W.NSCRTCAudioSource(44101, 1), 'sample rate must allow 10 ms frames');
  const rate = 48000;
  const source = new W.NSCRTCAudioSource(rate, 1);
  assert.equal(source.sampleRate, rate);
  assert.equal(source.channelCount, 1);
  const track = source.createTrack('tone');
  assert.equal(track.kind, 'audio');
  a.addTrack(track, ['audio-stream']);

  // 440 Hz tone in odd-sized chunks (the source re-frames into 10 ms).
  let phase = 0;
  const chunk = () => {
    const n = 733;
    const pcm = new Int16Array(n);
    for (let i = 0; i < n; i++) pcm[i] = Math.round(Math.sin(((phase + i) * 2 * Math.PI * 440) / rate) * 8000);
    phase += n;
    source.pushPcm(pcm);
  };
  const pump = setInterval(() => { chunk(); chunk(); }, 30);
  try {
    assert.throws(() => new W.NSCRTCAudioSource(48000, 2).pushPcm(new Int16Array(3)));
    await negotiate(a, b);
    const ev = await until('b', (e) => e.type === 'track', 'remote audio track');
    assert.equal(ev.track.kind, 'audio');
    assert.deepEqual(ev.streams.map((s) => s.id), ['audio-stream']);
    if (W.nscAudioDebugStats) {
      // cpal-audio builds: remote audio is pulled into the mixer.
      await withTimeout(
        (async () => {
          while (W.nscAudioDebugStats().receivedSamples === 0) await new Promise((r) => setTimeout(r, 50));
        })(),
        15000,
        'remote audio in the mixer',
      );
      const stats = W.nscAudioDebugStats();
      assert.ok(stats.voices >= 1, JSON.stringify(stats));
    }
  } finally {
    clearInterval(pump);
    track.stop();
    a.close();
    b.close();
  }
});
