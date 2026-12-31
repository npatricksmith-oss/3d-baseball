// Run with node --test analysis/play-inspector/trace.test.mjs.
// Exercise exactly the reader shipped inside the offline page.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { runInNewContext } from 'node:vm';

const html = readFileSync(new URL('./index.html', import.meta.url), 'utf8');
const reader = html.match(/<script id="trace">([\s\S]*?)<\/script>/)[1];
const { readRecording, moments, nearest, gloveAxes, faceDepth, firstImpact } = runInNewContext(
  reader + '\n({readRecording, moments, nearest, gloveAxes, faceDepth, firstImpact})');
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

function bothPlayers() {
  const p = play();
  Object.assign(p, {
    runnerHeight: 1.92, runnerMass: 88, runnerSpeed: 8.2, runnerLane: .18, fielderMass: 95,
    contactKind: 'Hip', impulse: 41.5, contactNormal: [.6, -.8, 0],
    runnerContact: .1, runnerContactPoint: [.15, .37, .91], runnerRecovery: .25, fielderRecovery: .3,
  });
  p.events.push({t: .1, label: 'Players touch'}, {t: .25, label: 'Runner recovers'});
  for (const f of p.frames) Object.assign(f, {
    runnerJoints: Array(14).fill([.34, .41, 1.15]), runnerOther: [.2, .4, .1],
    runnerCom: [.3, .4, .9], runnerPhase: 'Left support', runnerLeftPlanted: true,
    runnerRightPlanted: false, runnerLean: 2.3, fielderLean: 3.4,
  });
  return p;
}

test('the runner, both recoveries and the exact contact survive alongside older recordings', () => {
  const sample = bothPlayers();
  const [old, current] = read(recording(play(), sample)).plays;
  assert.ok(old.frames.every(f => f.runnerJoints === undefined));
  assert.equal(JSON.stringify(current), JSON.stringify(sample));
  const labels = t => [...moments(current).find(e => e.t === t).labels];
  assert.deepEqual(labels(.1), ['Glove plane', 'Players touch', 'Stretch']);
  assert.deepEqual(labels(.25), ['Runner touches first', 'Runner recovers']);
  assert.deepEqual(labels(.3), ['Fielder recovers']);
  for (const name of ['runnerRecovery', 'fielderRecovery']) {
    assert.throws(() => read(recording({...sample, [name]: .12})), /Missing sample/);
  }
});

test('incomplete runner poses and inconsistent impact evidence fail before playback', () => {
  const missingCom = bothPlayers();
  for (const f of missingCom.frames) delete f.com;
  assert.throws(() => read([missingCom]), /weight transfer/);
  assert.throws(() => read([{...bothPlayers(), runnerHeight: undefined}]), /runner or balance/);
  for (const broken of [
    { runnerJoints: [[0, 1, 2]] }, { runnerOther: undefined }, { runnerCom: null }, { runnerPhase: '' },
    { runnerLeftPlanted: 1 }, { runnerRightPlanted: null }, { runnerLean: -1 }, { fielderLean: null },
  ]) {
    const p = bothPlayers();
    Object.assign(p.frames.at(-1), broken);
    assert.throws(() => read(recording(p)), /runner or balance/);
  }
  for (const broken of [
    { runnerHeight: -1 }, { runnerMass: '90' }, { fielderMass: 0 }, { impulse: -3 },
    { contactKind: '' }, { fielderRecovery: .09 }, { runnerContact: null }, { contactNormal: [0, 1, 1] },
    { runnerLane: -1 }, { runnerSpeed: 0 }, { runnerContactPoint: null },
  ]) {
    assert.throws(() => read(recording({...bothPlayers(), ...broken})), /measurements|contact/);
  }
});

test('a throw deflected by the runner replaces the glove event and keeps separate player contact', () => {
  const p = {
    ...bothPlayers(), contact: 'Miss', catch: null, force: null, out: false,
    closest: .125, ballContact: .125, ballPart: 'Shoulder',
  };
  p.events.push({t: .125, label: 'Ball hits runner'});
  for (const f of p.frames) {
    f.held = false;
    f.gloveNormal = [-1, 0, 0];
    f.ball = [1, 0, 1.4];
  }
  const trace = read(recording(p)).plays[0];
  const jumps = moments(trace);
  assert.equal(firstImpact(trace), .1);
  assert.equal(firstImpact({...trace, runnerContact: .25}), .125);
  assert.deepEqual([...jumps.find(e => e.t === .125).labels], ['Ball hits runner']);
  assert.ok(jumps.find(e => e.t === .1).labels.has('Players touch'));
  assert.ok(jumps.every(e => !e.labels.has('Glove plane') && !e.labels.has('Ball passes glove')));
  const ballOnly = {
    ...play(), frames: p.frames, contact: 'Miss', closest: .125, ballContact: .125,
    runnerHeight: p.runnerHeight, catch: null, force: null, out: false,
  };
  assert.equal(firstImpact(ballOnly), .125);
  assert.ok(moments(read(recording(ballOnly)).plays[0]).find(e => e.t === .125).labels.has('Ball hits runner'));
  for (const broken of [
    {ballContact: .101}, {ballPart: ''}, {ballPart: 1}, {ballContact: null},
    {catch: .125}, {force: .25}, {contact: 'Rim'},
  ]) {
    assert.throws(() => read(recording({...p, ...broken})), /contact/);
  }
  assert.throws(() => read(recording({...p, ballContact: .12, closest: .12})), /Missing sample/);
});

function swipePlay() {
  const p = { ...bothPlayers(), intercept: true, breakTime: 0, force: null,
    swipe: .15, tag: .181, tagPoint: [.25, .1, .97] };
  for (const [t, label] of [[p.breakTime, 'Break down the line'], [p.swipe, 'Swipe starts'],
                            [p.tag, 'Glove touches runner']]) {
    p.events.push({ t, label });
    if (t > 0) p.frames.push({ ...p.frames.at(-1), t });
  }
  for (const f of p.frames) f.onBag = false;
  p.frames.sort((a, b) => a.t - b.t);
  return p;
}

test('a swipe and a tag have independent evidence even without a ruling or force', () => {
  const p = swipePlay();
  const tagged = read(recording({ ...p, out: undefined })).plays[0];
  assert.deepEqual([...tagged.tagPoint], p.tagPoint);
  assert.equal(tagged.force, null);
  const jumps = moments(tagged);
  for (const { t, label } of p.events) {
    const event = jumps.find(e => e.t === t);
    assert.ok(event.labels.has(label));
    assert.equal(tagged.frames[event.idx].t, t);
  }
  const missed = { ...p, tag: null, tagPoint: null, out: false, events: [] };
  const noCatch = { ...missed, catch: null, swipe: null, contact: 'Miss',
    frames: p.frames.map(f => ({...f, held: false})) };
  const labels = sample => moments(read(recording(sample)).plays[0]).flatMap(e => [...e.labels]);
  assert.ok(labels(missed).includes('Swipe starts'));
  assert.ok(!labels(missed).includes('Glove touches runner'));
  assert.ok(labels(noCatch).includes('Break down the line'));
  assert.ok(!labels(noCatch).includes('Swipe starts'));
});

test('a tag requires an exact held-ball sample before first and a recorded point', () => {
  const p = swipePlay();
  for (const broken of [
    {intercept: 'true'}, {breakTime: -1}, {swipe: null}, {swipe: .1}, {swipe: .25},
    {tag: p.runner}, {tag: null}, {tagPoint: null}, {tagPoint: [1, 2]}, {catch: null},
  ]) assert.throws(() => read(recording({...p, ...broken})), /tag evidence/);
  assert.throws(() => read(recording({...p, tag: .1801})), /Missing sample/);
  p.frames.find(f => f.t === p.tag).held = false;
  assert.throws(() => read(recording(p)), /requires control/);
});
