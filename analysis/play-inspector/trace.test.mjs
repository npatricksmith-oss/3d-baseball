// Run with node --test analysis/play-inspector/trace.test.mjs.
// Exercise exactly the reader shipped inside the offline page.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { runInNewContext } from 'node:vm';

const html = readFileSync(new URL('./index.html', import.meta.url), 'utf8');
const reader = html.match(/<script id="trace">([\s\S]*?)<\/script>/)[1];
const { readRecording, moments, nearest, gloveAxes, faceDepth } = runInNewContext(
  reader + '\n({readRecording, moments, nearest, gloveAxes, faceDepth})');
const read = data => readRecording(JSON.stringify(data));

function play() {
  const point = [0, 0, 0];
  const frames = [0, .1, .101, .125, .25, .3].map(t => ({
    t, ball: point, runner: point, bagFoot: point, leadFoot: point, glove: point,
    joints: Array(14).fill(point), held: t >= .125, onBag: true,
    phase: 'Plant', com: [0, 0, 1], rearPlanted: true, leadPlanted: true, leadLoad: .4,
  }));
  return {
    kind: 'first-base', label: 'Ground ball', hand: 'Left', height: 1.8, speed: 30,
    wide: 1, aLat: 7, contact: 'Pocket', closest: .1, catch: .125, force: .125,
    runner: .25, out: true, pocket: .06, rim: .12, frames,
    events: [{ t: .101, label: 'Plant' }, { t: .1, label: 'Stretch' }],
  };
}
const recording = (...plays) => ({
  format: '3d-baseball/play-inspector', version: 1, title: 'Infield', plays,
});

test('legacy recordings remain usable with missing weight data', () => {
  const old = play();
  delete old.kind;
  delete old.events;
  for (const f of old.frames) {
    for (const key of ['phase', 'com', 'rearPlanted', 'leadPlanted', 'leadLoad']) delete f[key];
  }
  const result = read([old]);
  assert.equal(result.plays.length, 1);
  for (const f of result.plays[0].frames) assert.equal(f.com, undefined);
  assert.throws(() => read(recording(old)), /weight transfer/);
});

test('many plays retain their order, labels and independently timed samples', () => {
  const collection = Array.from({ length: 150 }, (_, i) => ({ ...play(), label: 'Play ' + (i + 1) }));
  collection.at(-1).label = 'A & B <script> is text';
  const parsed = read(recording(...collection));
  assert.equal(parsed.title, 'Infield');
  assert.equal(JSON.stringify(parsed.plays), JSON.stringify(collection));
});

test('event jumps are ordered, retain close events and combine simultaneous labels', () => {
  const sample = play();
  const jumps = moments(sample);
  assert.deepEqual(Array.from(jumps, j => j.t), [.1, .101, .125, .25]);
  assert.deepEqual([...jumps[0].labels], ['Glove plane', 'Stretch']);
  for (const jump of jumps) assert.equal(sample.frames[jump.idx].t, jump.t);
  sample.events.push({ t: .102, label: 'Unrecorded' });
  assert.throws(() => read(recording(sample)), /Missing sample/);
});

test('seeking uses recorded times and clamps to the first and last frame', () => {
  const { frames } = play();
  for (const f of frames) assert.equal(frames[nearest(frames, f.t)].t, f.t);
  assert.equal(frames[nearest(frames, .1008)].t, .101);
  assert.equal(nearest(frames, -1), 0);
  assert.equal(nearest(frames, 10), frames.length - 1);
});

test('withholding the ruling leaves samples and events unchanged', () => {
  const sample = play();
  const original = read(recording(sample)).plays[0];
  delete sample.out;
  const unknown = read(recording(sample)).plays[0];
  assert.deepEqual(unknown.frames, original.frames);
  assert.deepEqual(moments(unknown), moments(original));
});

test('invalid recordings fail with an explanation before replacing playback', () => {
  assert.throws(() => readRecording('{'), /JSON/);
  assert.throws(() => read({ plays: [] }), /Game saves/);
  assert.throws(() => read({ ...recording(play()), version: 2 }), /version/);
  assert.throws(() => read(recording()), /No plays/);
  assert.throws(() => read(recording({ ...play(), kind: 'other' })), /first-base/);
  for (const broken of [
    { joints: [[0, 0, 0]] }, { glove: ['bad', 0, 0] }, { ball: null },
    { t: 0 }, { leadPlanted: 1 }, { leadLoad: -.1 }, { leadLoad: 1.01 }, { com: [0, 0] },
  ]) {
    const bad = play();
    Object.assign(bad.frames.at(-1), broken);
    assert.throws(() => read(recording(play(), bad)), /Play 2/);
  }
});

test('returning to the bag and planting a few nanoseconds apart share a jump', () => {
  for (const [back, land] of [[.2, .200000001], [.200000001, .2]]) {
    const p = play();
    p.back = p.force = back;
    p.events = [{ t: land, label: 'Rear foot plants' }];
    const f = p.frames.find(f => f.t === p.catch);
    f.onBag = false;
    f.rearPlanted = false;
    for (const t of [back, land]) {
      p.frames.push({ ...f, t, onBag: t >= back, rearPlanted: t >= land });
    }
    p.frames.sort((a, b) => a.t - b.t);
    const trace = read(recording(p)).plays[0];
    const jumps = moments(trace).filter(e => e.labels.has('Rear foot plants') || e.labels.has('Foot back on first'));
    assert.equal(jumps.length, 1);
    const jump = jumps[0];
    assert.equal(jump.idx - jump.first, 1);
    assert.equal(jump.t, Math.max(land, back));
    assert.ok(trace.frames[jump.idx].onBag && trace.frames[jump.idx].rearPlanted);
    assert.equal(trace.force, back);
  }
});

test('the inset preserves distances on horizontal, vertical and tilted glove faces', () => {
  const dot = (a, b) => a.reduce((sum, value, i) => sum + value * b[i], 0);
  for (const normal of [[-1,0,0], [0,0,-1], [0,0,1], [-.48,.64,.6]]) {
    const f = { gloveNormal: normal, glove: [.5, -.3, 1.7] };
    const {u, v, n} = gloveAxes(f);
    assert.deepEqual(n, normal);
    const offset = normal.map((_, i) => .03 * u[i] + .04 * v[i]);
    f.ball = offset.map((d, i) => f.glove[i] + d);
    assert.ok(Math.abs(faceDepth(f)) < 1e-10);
    assert.ok(Math.abs(Math.hypot(...offset) - .05) < 1e-10);
    assert.ok(Math.abs(dot(offset, u) - .03) < 1e-10);
    assert.ok(Math.abs(dot(offset, v) - .04) < 1e-10);
    f.ball = f.ball.map((value, i) => value + .09 * n[i]);
    assert.ok(Math.abs(faceDepth(f) - .09) < 1e-10);
  }
});

test('a miss off the face plane is labeled as a pass and keeps the recorded location', () => {
  const sample = play();
  sample.contact = 'Miss';
  sample.catch = sample.force = null;
  for (const f of sample.frames) {
    f.gloveNormal = [0, 1, 0];
    f.ball = [0, .02, 0];
    f.held = false;
  }
  const p = read(recording(sample)).plays[0];
  const pass = moments(p).find(e => e.t === p.closest);
  assert.ok(pass.labels.has('Ball passes glove'));
  assert.equal(faceDepth(p.frames[pass.idx]), .02);
  for (const bad of [undefined, null, [0,0,0], [.45,.45,0], [1,0]]) {
    sample.frames.at(-1).gloveNormal = bad;
    assert.throws(() => read(recording(sample)), /glove direction/);
  }
});

test('shoe collision is one exact jump and does not replace the actual runner touch', () => {
  const p = play();
  p.runnerContact = .101;
  p.runnerContactPoint = [-.4, -.5, .09];
  p.nominalRunner = .2;
  p.events.push({t: p.runnerContact, label: 'Shoes touch'});
  const jumps = moments(read(recording(p)).plays[0]);
  assert.deepEqual(Array.from(jumps, j => j.t), [.1, .101, .125, .25]);
  assert.equal(jumps.filter(e => e.labels.has('Shoes touch')).length, 1);
  assert.ok(jumps.find(e => e.t === p.runner).labels.has('Runner touches first'));
  assert.throws(() => read(recording({...p, runnerContact: .19})), /Missing sample/);
  assert.throws(() => read(recording({...p, runnerContactPoint: [1,2]})), /contact/);
  assert.throws(() => read(recording({...p, runnerContact: null})), /contact/);
});
