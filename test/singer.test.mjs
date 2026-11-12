// Part of the APK.audio project — http://APK.audio — made by Anthony Kuzub
// MIT Licence. Free, for everyone, for ever. Full text in LICENSE at the root.
import test from 'node:test';
import assert from 'node:assert/strict';
import {
  topics, groupFaders, faderText, isOff, singJob, dayJob, parseTune, readResult, songUrl, speakerOf, rollOf, Sender, SingerClient,
} from '../js/singer.js';
import '../js/karaoke.js';

const { timeline, ballAt } = globalThis.APKKaraoke;

const T = { protocols: { topic: ({ proto, path }) => ['APK.audio/System/Protocols', proto, ...path].join('/') } };
const level = { key: 'voice_level', label: 'Level', group: 'Voice', min: 0, max: 100, step: 1, default: 85, unit: '%', help: 'The lead; 0 leaves only the band' };
const pitch = { key: 'pitch', label: 'Pitch', group: 'Voice', min: -12, max: 12, step: 1, default: 0, unit: 'st', help: 'Moves the song' };
const on = { key: 'about_errors', label: 'Errors', group: 'Sing about', min: 0, max: 1, step: 1, default: 1, unit: '', help: '0 is off' };

test('the topics come from the contracts builder', () => {
  const t = topics(T);
  assert.equal(t.detail, 'APK.audio/System/Protocols/singer/incoming/detail');
  assert.equal(t.command, 'APK.audio/System/Protocols/singer/outgoing/command');
});

test('faders stay in the strips and the order the worker declares', () => {
  const strips = groupFaders([level, on, pitch]);
  assert.deepEqual(strips.map((s) => s.group), ['Voice', 'Sing about']);
  assert.deepEqual(strips[0].faders.map((f) => f.key), ['voice_level', 'pitch']);
  assert.deepEqual(groupFaders(undefined), []);
});

test('a fader says its value, and off where 0 means off', () => {
  assert.equal(faderText(level, 40), '40 %');
  assert.equal(faderText(level, 0), 'off');
  assert.equal(faderText(pitch, 0), '0 st', '0 semitones is not off');
  assert.equal(faderText(on, 1), 'on');
  assert.equal(faderText(on, 0), 'off');
  assert.equal(isOff(pitch, 0), false);
  assert.equal(isOff(level, 0), true);
});

test('a sing job takes words, a mood and an optional tune', () => {
  const { job } = singJob({ text: ' hello ', mood: 'fault', tune: '60:1 62:0.5 64' }, 'j');
  assert.deepEqual(job, { job_id: 'j', op: 'sing', text: 'hello', mood: 'fault', speaker: true, notes: [{ midi: 60, beats: 1 }, { midi: 62, beats: 0.5 }, { midi: 64, beats: 1 }] });
  assert.equal(singJob({ text: '   ' }).problem, 'bad_input');
  assert.equal(singJob({ text: 'x', tune: 'do re mi' }).problem, 'bad_input');
  assert.equal(singJob({ text: 'x', tune: '' }, 'j').job.notes, undefined);
  assert.deepEqual(dayJob('d'), { job_id: 'd', op: 'day' });
  assert.equal(parseTune('60:x').problem, 'bad_input');
});

test('results read to what the page does', () => {
  assert.equal(readResult({ ok: true, result: { url: 'x' } }).ok, true);
  assert.equal(readResult(null).problem, 'bad_json');
  assert.equal(readResult({ ok: false, error: 'the WAV could not be stored: 404' }).problem, 'save_failed');
  assert.equal(readResult({ ok: false, error: 'no words' }).problem, 'bad_input');
});

test('only the file store plays', () => {
  assert.equal(songUrl({ url: '/api/files/singer/a.wav' }), '/api/files/singer/a.wav');
  assert.equal(songUrl({ url: 'http://evil/a.wav' }), null);
  assert.equal(songUrl({ url: '/api/files/other/a.wav' }), null);
  assert.equal(songUrl(null), null);
});

test('speakers are read off the chromecast tree', () => {
  assert.equal(speakerOf('APK.audio/System/Protocols/chromecast/Device/Speaker/Basement_speaker/name'), 'Speaker/Basement_speaker');
  assert.equal(speakerOf('APK.audio/System/Protocols/chromecast/Device/TV/Den/name'), null);
  assert.equal(speakerOf('nonsense'), null);
});

test('the roll draws higher notes higher and survives no notes', () => {
  const roll = rollOf({ beats: 8, notes: [{ midi: 60, start: 0, beats: 1, word: 'a' }, { midi: 67, start: 1, beats: 1 }], chords: [{ start: 0, beats: 4 }] });
  assert.ok(roll.notes[1].y < roll.notes[0].y);
  assert.equal(roll.notes[0].word, 'a');
  assert.deepEqual(rollOf({}), { notes: [], chords: [] });
  assert.deepEqual(rollOf(null), { notes: [], chords: [] });
});

test('a dragged fader sends few messages and always the last position', () => {
  const sent = [];
  const timers = [];
  const s = new Sender((d) => sent.push(d), { setTimer: (f) => timers.push(f) });
  s.set('a', 1);
  s.set('a', 2);
  s.set('a', 3);
  s.set('b', 9);
  assert.deepEqual(sent, [{ set: { a: 1 } }]);
  timers.shift()();
  assert.deepEqual(sent[1], { set: { a: 3, b: 9 } });
  timers.shift()();
  assert.equal(sent.length, 2);
  s.set('a', 4);
  assert.deepEqual(sent[2], { set: { a: 4 } }, 'after a pause the next move goes at once');
});

function stubBus() {
  const subs = new Map();
  const out = [];
  return { subs, out, subscribe: (t, cb) => subs.set(t, cb), publish: (t, p, o) => out.push({ t, p, o }) };
}

test('a job is answered by its id, and every song shows, asked for or not', async () => {
  const bus = stubBus();
  const songs = [];
  const c = new SingerClient(bus, T, { setTimer: () => 0, clearTimer: () => {}, onSong: (r) => songs.push(r) });
  const answer = c.send({ job_id: 'j1', op: 'day' });
  assert.equal(bus.out[0].o.retain, false);
  const result = bus.subs.get(c.topics.result);
  result(c.topics.result, JSON.stringify({ job_id: 'other', ok: true, result: { url: '/api/files/singer/o.wav' } }));
  result(c.topics.result, 'not json');
  result(c.topics.result, JSON.stringify({ job_id: 'j1', ok: true, result: { url: '/api/files/singer/j1.wav' } }));
  assert.equal((await answer).job_id, 'j1');
  assert.equal(songs.length, 2);
});

test('no answer becomes a timeout problem', async () => {
  const bus = stubBus();
  let fire;
  const c = new SingerClient(bus, T, { setTimer: (f) => { fire = f; return 1; }, clearTimer: () => {} });
  const answer = c.send({ job_id: 'j2' }, 5000);
  fire();
  await assert.rejects(answer, (e) => e.problem === 'timeout');
});

test('the retained detail reaches the page and a fader is never retained', () => {
  const bus = stubBus();
  const docs = [];
  const c = new SingerClient(bus, T, { setTimer: () => 0, onDetail: (d) => docs.push(d) });
  bus.subs.get(c.topics.detail)(c.topics.detail, '{"faders":[]}');
  assert.deepEqual(docs, [{ faders: [] }]);
  c.setFader('voice_level', 10);
  assert.deepEqual(bus.out[0], { t: c.topics.command, p: { set: { voice_level: 10 } }, o: { qos: 1, retain: false } });
});

test('the default timers are safe to call as methods, where a browser throws on a bare setTimeout', () => {
  const s = new Sender(() => {});
  assert.notEqual(s.setTimer, setTimeout);
  const c = new SingerClient(stubBus(), T);
  assert.notEqual(c.setTimer, setTimeout);
  assert.notEqual(c.clearTimer, clearTimeout);
});

const score = {
  tempo: 120,
  notes: [
    { start: 4, beats: 1, text: 'hel', word_start: true },
    { start: 5, beats: 1, text: 'lo', word_start: false },
    { start: 6, beats: 2, text: 'world', word_start: true },
    { start: 8, beats: 2, text: '', word_start: false },
  ],
};

test('the sing-along timeline is in seconds and a held note draws nothing', () => {
  const steps = timeline(score);
  assert.deepEqual(steps.map((s) => s.text), ['hel', 'lo', 'world']);
  assert.deepEqual(steps.map((s) => s.at), [2, 2.5, 3]);
  assert.equal(steps[2].wordStart, true);
  assert.deepEqual(timeline(null), []);
  assert.equal(ballAt([], 1), null);
});

test('the ball lands on each syllable as it is sung and is highest between them', () => {
  const steps = timeline(score);
  const on = ballAt(steps, 2.5);
  assert.deepEqual([on.index, on.hop, on.height], [1, 0, 0], 'on "lo" exactly when it starts');
  const mid = ballAt(steps, 2.75);
  assert.equal(mid.index, 1);
  assert.equal(mid.height, 1, 'the top of the hop is halfway');
  assert.ok(ballAt(steps, 2.95).height < mid.height, 'and it comes down to land');
});

test('the ball comes in before the first word and rests on the last', () => {
  const steps = timeline(score);
  assert.equal(ballAt(steps, 0).index, -1);
  assert.equal(ballAt(steps, 0).hop, 0, 'it waits through the intro');
  assert.equal(ballAt(steps, 2 - 0.3).index, -1);
  assert.ok(ballAt(steps, 2 - 0.3).height > 0.9, 'hopping in');
  assert.deepEqual(ballAt(steps, 99), { index: 2, hop: 0, height: 0 });
});

import '../js/overlay.js';
const { moreText, linesToShow } = globalThis.APKSingerOverlay;

test('the overlay lists every failed line the song only counted', () => {
  const song = { lyric: 'the scope failed and the dmm failed and 2 more', lines: ['the scope failed', 'the dmm failed', 'the psu failed', 'the load failed', ''] };
  const lines = linesToShow(song);
  assert.deepEqual(lines, ['the scope failed', 'the dmm failed', 'the psu failed', 'the load failed']);
  assert.equal(moreText(lines, 2, false), '2 more ▾');
  assert.equal(moreText(lines, 2, true), '2 more ▴');
  assert.equal(moreText(lines, 4, false), '');
  assert.deepEqual(linesToShow({ lyric: 'x' }), []);
});

test('the overlay never takes its host\'s place: its own position rule has no specificity', async () => {
  const fs = await import('node:fs');
  const src = fs.readFileSync(new URL('../js/overlay.js', import.meta.url), 'utf8');
  const css = src.slice(src.indexOf('const CSS = `'), src.indexOf('`;', src.indexOf('const CSS = `')));
  assert.match(css, /:where\(\.apk-singer-overlay\)\s*\{\s*position:\s*relative;/);
  assert.doesNotMatch(css.replace(/\/\*[\s\S]*?\*\//g, ''), /(^|\n)\.apk-singer-overlay\s*\{[^}]*position/, 'a bare class would override the shell\'s position: fixed');
});
