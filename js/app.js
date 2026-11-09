// Part of the APK.audio project — http://APK.audio — made by Anthony Kuzub
// MIT Licence. Free, for everyone, for ever. Full text in LICENSE at the root.
/* app.js — the Singer page: a remote control for Worker-SINGER, which keeps
   singing when this page is closed. The logic it drives is js/singer.js; errors
   are APKSoftapp.showProblem cards with codes from contracts/problems/problems.json. */

import {
  SingerClient, groupFaders, faderText, isOff, singJob, dayJob, readResult, songUrl, speakerOf, rollOf, topics,
} from './singer.js';

const S = window.APKSoftapp;
const $ = (id) => document.getElementById(id);
const SVG = 'http://www.w3.org/2000/svg';

let client = null;
let drawnTable = '';
const inputs = new Map();
let held = null;       // the fader under the hand: the bus does not move it
let singAlongOn = true;
let singAlong = null;  // the bouncing ball following the player
let lastScore = null;

function state(text, tone) {
  const el = $('job-state');
  el.textContent = text;
  el.setAttribute('data-apk-state', tone);
}

function problem(code, detail, onRetry) {
  S.showProblem(code, { detail, subject: 'Singer', onRetry, into: $('problem-slot') });
}

function drawDesk(faders) {
  const table = JSON.stringify(faders);
  if (table === drawnTable) return;
  drawnTable = table;
  const desk = $('desk');
  desk.textContent = '';
  inputs.clear();
  for (const strip of groupFaders(faders)) {
    const box = document.createElement('section');
    box.className = 'strip';
    const h = document.createElement('h2');
    h.textContent = strip.group;
    const row = document.createElement('div');
    row.className = 'strip-faders';
    box.append(h, row);
    for (const f of strip.faders) row.appendChild(drawFader(f, strip.group));
    desk.appendChild(box);
  }
}

function drawFader(f, group) {
  const box = document.createElement('div');
  box.className = 'fader';
  box.title = `${f.help} — double-click to return to ${faderText(f, f.default)}`;
  const id = `fader-${f.key}`;
  const input = Object.assign(document.createElement('input'), { type: 'range', id, min: f.min, max: f.max, step: f.step, value: f.default });
  input.setAttribute('aria-label', `${group} ${f.label}`);
  const label = Object.assign(document.createElement('label'), { htmlFor: id, textContent: f.label });
  const out = document.createElement('output');
  const show = () => {
    out.textContent = faderText(f, input.value);
    box.classList.toggle('off', isOff(f, input.value));
  };
  input.addEventListener('pointerdown', () => { held = f.key; });
  for (const up of ['pointerup', 'pointercancel', 'blur']) input.addEventListener(up, () => { if (held === f.key) held = null; });
  input.addEventListener('input', () => {
    show();
    if (client) client.setFader(f.key, Number(input.value));
  });
  input.addEventListener('dblclick', () => {
    input.value = f.default;
    show();
    if (client) client.setFader(f.key, Number(f.default));
  });
  inputs.set(f.key, { input, show });
  box.append(input, out, label);
  show();
  return box;
}

function drawEngines(engines, current) {
  const host = $('engines');
  if (host.children.length !== engines.length) {
    host.textContent = '';
    for (const e of engines) {
      const b = Object.assign(document.createElement('button'), { type: 'button', textContent: e.label, title: e.help });
      b.dataset.id = e.id;
      b.setAttribute('role', 'radio');
      b.addEventListener('click', () => { pickEngine(e.id, engines); if (client) client.setFader('harmony_engine', e.id); });
      host.appendChild(b);
    }
  }
  pickEngine(current, engines);
}

function pickEngine(id, engines) {
  for (const b of $('engines').children) b.setAttribute('aria-checked', String(b.dataset.id === id));
  const e = engines.find((x) => x.id === id);
  $('engine-help').textContent = e ? e.help : '';
}

/** The retained document: draw whatever the engine says it has, where it says it stands. */
function takeDetail(doc) {
  drawDesk(doc.faders || []);
  const at = doc.positions || {};
  for (const [key, { input, show }] of inputs) {
    if (key !== held && at[key] !== undefined && Number(input.value) !== Number(at[key])) {
      input.value = at[key];
      show();
    }
  }
  drawEngines(doc.engines || [], at.harmony_engine);
  $('enabled').checked = at.enabled !== false;
  $('desktop').checked = at.desktop !== false;
  $('karaoke').checked = at.karaoke !== false;
  if (singAlongOn !== (at.karaoke !== false)) {
    singAlongOn = at.karaoke !== false;
    drawSingAlong();
  }
  if (at.speaker) addSpeaker(at.speaker);
  $('speaker').value = at.speaker || '';
  const d = doc.day || {};
  const waiting = doc.waiting ? ` · ${doc.waiting} waiting for the gap` : '';
  $('day').textContent = `Since the last tune of the day: ${d.faults || 0} faults, ${d.warnings || 0} warnings, ${d.recoveries || 0} came back${waiting}.`;
  drawRecent(doc.recent || []);
}

function drawRecent(list) {
  const ol = $('recent');
  ol.textContent = '';
  for (const r of list) {
    const li = document.createElement('li');
    const a = Object.assign(document.createElement('a'), { href: r.url, textContent: r.lyric });
    a.addEventListener('click', (e) => { e.preventDefault(); play(r.url); });
    li.append(a, ` — ${new Date(r.at * 1000).toLocaleTimeString()}`);
    ol.appendChild(li);
  }
}

function play(url) {
  const player = $('player');
  player.src = url;
  player.play().catch((err) => {
    if (err && err.name !== 'NotAllowedError') problem('file_unreadable', `${url}: ${err.message}`);
  });
}

function drawRoll(score) {
  const svg = $('roll');
  svg.textContent = '';
  const add = (name, attrs, text) => {
    const el = document.createElementNS(SVG, name);
    for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, v);
    if (text) el.textContent = text;
    svg.appendChild(el);
  };
  const roll = rollOf(score);
  for (const c of roll.chords) if (c.shade) add('rect', { class: 'chord', x: c.x, y: 0, width: c.w, height: 120 });
  for (const n of roll.notes) {
    add('rect', { class: 'note', x: n.x, y: n.y, width: n.w, height: 6, rx: 2 });
    if (n.word) add('text', { x: n.x, y: 116 }, n.word);
  }
}

/* The ball follows the player, so it goes wherever the player goes. */
function drawSingAlong() {
  if (singAlong) { singAlong.destroy(); singAlong = null; }
  if (singAlongOn && lastScore && window.APKKaraoke) {
    singAlong = window.APKKaraoke.mount($('sing-along'), $('player'), lastScore);
  }
}

function takeSong(result) {
  $('last-lyric').textContent = result.lyric;
  const s = result.score || {};
  $('last-facts').textContent = `${result.source} · ${s.key || ''} · ${result.engine} · ${result.seconds} s · rendered in ${result.render_ms} ms`;
  drawRoll(s);
  const url = songUrl(result);
  if (url) $('player').src = url;
  lastScore = s;
  drawSingAlong();
}

function addSpeaker(value) {
  const pick = $('speaker');
  if ([...pick.options].some((o) => o.value === value)) return;
  pick.appendChild(new Option(value.split('/').pop().replace(/_/g, ' '), value));
}

async function run(job, what) {
  clearProblem();
  if (!client) return problem('bus_missing', 'Singing needs the bus and Worker-SINGER.');
  state(`${what}: rendering…`, 'pending');
  try {
    const answer = readResult(await client.send(job));
    if (!answer.ok) { state(`${what}: failed.`, 'failed'); return problem(answer.problem, answer.detail); }
    state(`${what}: done in ${answer.elapsedMs} ms.`, 'ok');
    const url = songUrl(answer.result);
    if (url) play(url);
  } catch (err) {
    state(`${what}: no answer.`, 'failed');
    problem(err.problem || 'timeout', err.detail, null);
  }
}

function clearProblem() { $('problem-slot').textContent = ''; }

function sing() {
  const built = singJob({ text: $('text').value, mood: $('mood').value, tune: $('tune').value });
  if (built.problem) return problem(built.problem, built.detail);
  run(built.job, 'Song');
}

/* The window in front belongs to the shell; it reads and tells. */
function singWindow() {
  clearProblem();
  const notice = (() => { try { return window.parent !== window && window.parent.OS && window.parent.OS.singerNotice; } catch (e) { return null; } })();
  if (!notice) return problem('bad_input', 'Only the APK.audio OS has windows to sing: open Singer from there.');
  const line = notice.tellWindow({ force: true });
  state(line ? `Told: ${line}` : 'No other window is in front.', line ? 'ok' : 'pending');
}

async function connect() {
  const C = S.contracts();
  if (!C) { state('No SDK: the contracts bundle did not load.', 'failed'); return problem('sdk_missing'); }
  const link = await S.bus();
  if (!link) {
    state('No bus: open Singer from the APK.audio OS.', 'failed');
    return problem(window.APKBus ? 'broker_unreachable' : 'bus_missing', 'Singing needs the bus and Worker-SINGER.', connect);
  }
  client = new SingerClient(link, C.Topics, {
    onDetail: takeDetail,
    onSong: takeSong,
    onState: (word) => {
      const up = !String(word).includes('unavailable');
      $('engine').textContent = up ? 'Worker-SINGER: connected' : 'Worker-SINGER: not running';
      $('engine').setAttribute('data-apk-state', up ? 'ok' : 'failed');
    },
  });
  link.subscribe(C.Topics.protocols.topic({ proto: 'chromecast', path: ['Device'] }) + '/+/+/name', (topic) => {
    const speaker = speakerOf(topic);
    if (speaker) addSpeaker(speaker);
  });
  state('Ready.', 'ok');
}

document.addEventListener('DOMContentLoaded', () => {
  const C = S.contracts();
  const tp = C ? topics(C.Topics) : {};
  S.describe({
    name: 'Singer',
    does: 'The remote control of Worker-SINGER, which sings what happens on the bench in the background: connections, errors, values, trends and what is in the window. Every control is a fader; level 0 turns a layer or a subject off.',
    inputs: [
      { name: 'The faders, the engines, the day', from: 'the worker\'s retained document: the page draws whatever it declares', kind: 'bus', topic: tp.detail },
      { name: 'Every song', from: 'the worker, asked for or sung by itself: words, score, url', kind: 'bus', topic: tp.result },
      { name: 'Words and a tune', from: 'typed into the box', kind: 'screen' },
    ],
    outputs: [
      { name: 'Fader positions', to: 'Worker-SINGER, which clamps and keeps them across a restart', kind: 'bus', topic: tp.command },
      { name: 'Sing and day jobs', to: 'Worker-SINGER', kind: 'bus', topic: tp.job },
      { name: 'The WAV', to: 'played here, from /api/files/singer/ on the file store (swept after 24 h)', kind: 'file' },
    ],
    controls: [
      { name: 'Harmony engine', how: 'how the harmony and the chords are written: click one' },
      { name: 'Faders', how: 'drag; double-click returns one to its default; hover for what it does' },
      { name: 'Sings by itself', how: 'off: the bench still counts what happens but stays quiet' },
      { name: 'Plays on this desktop', how: 'the OS shell plays each song the bench sings by itself' },
      { name: 'Sing along', how: 'on by default: a bouncing ball over the words, here and on the desktop' },
      { name: 'Speaker', how: 'also send each song to this Cast speaker; it interrupts whatever that speaker is playing' },
      { name: '🎶 Sing', how: 'sing the words now, ignoring the gap, to your tune if you give one' },
      { name: '🌙 Tune of the day', how: 'sing everything since the last one, and start counting again' },
      { name: '🪟 Sing the window', how: 'ask the shell to tell the worker what is in the window in front' },
    ],
    problems: ['timeout', 'bad_input', 'save_failed', 'bad_json', 'bus_missing', 'broker_unreachable', 'sdk_missing', 'file_unreadable'],
  });
  const desk = $('desk');
  desk.innerHTML = '<div class="desk-empty">The faders come from the engine. Waiting for Worker-SINGER…</div>';
  $('btn-sing').addEventListener('click', sing);
  $('btn-day').addEventListener('click', () => run(dayJob(), 'Tune of the day'));
  $('btn-window').addEventListener('click', singWindow);
  for (const id of ['enabled', 'desktop', 'karaoke']) {
    $(id).addEventListener('change', (e) => { if (client) client.setFader(id, e.target.checked); });
  }
  $('speaker').addEventListener('change', (e) => { if (client) client.setFader('speaker', e.target.value); });
  $('text').addEventListener('keydown', (e) => { if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) sing(); });
  connect();
});
