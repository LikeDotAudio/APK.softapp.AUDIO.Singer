// Part of the APK.audio project — http://APK.audio — made by Anthony Kuzub
// MIT Licence. Free, for everyone, for ever. Full text in LICENSE at the root.
/* singer.js — the page's logic, with no DOM: what it says to Worker-SINGER and
   what it makes of the answers.

     page ── …/singer/outgoing/command {"set":{…}} ──▶ the faders move
     page ◀─ …/singer/incoming/detail (retained)   ── the fader table, where each
                                                      stands, the engines, the day
     page ── …/singer/outgoing/job                 ──▶ sing, tune of the day
     page ◀─ …/singer/incoming/result              ── every song, asked for or not

   THE WORKER DECLARES THE FADERS. This file knows no fader by name, so one added
   in SRC/src/settings.rs appears here with no change. Every topic is built with
   APKContracts.Topics. Pure enough for node: the tests hand in stubs. */

export const TOKEN = 'singer';
export const ANSWER_MS = 30000;
/** A fader dragged sends at most this often; the last position always goes. */
export const SEND_EVERY_MS = 120;

/* Wrapped, never the bare globals: stored on an object, a bare setTimeout is
   called with that object as `this` and the browser throws "Illegal invocation". */
const defaultSetTimer = (fn, ms) => setTimeout(fn, ms);
const defaultClearTimer = (id) => clearTimeout(id);

export function topics(T) {
  const t = (path) => T.protocols.topic({ proto: TOKEN, path });
  return {
    job: t(['outgoing', 'job']),
    command: t(['outgoing', 'command']),
    result: t(['incoming', 'result']),
    detail: t(['incoming', 'detail']),
    state: t(['incoming', 'state']),
  };
}

export function newJobId(now = Date.now(), rand = Math.random) {
  return 'sg-' + now.toString(36) + '-' + Math.floor(rand() * 0x100000000).toString(36);
}

/** The worker's faders by strip, keeping the order it declares them in. */
export function groupFaders(faders) {
  const strips = new Map();
  for (const f of faders || []) {
    if (!strips.has(f.group)) strips.set(f.group, []);
    strips.get(f.group).push(f);
  }
  return [...strips].map(([group, list]) => ({ group, faders: list }));
}

/** A fader's readout. A switch-like one (0..1) says on or off; 0 of an option says off. */
export function faderText(f, value) {
  const v = Number(value);
  if (f.min === 0 && f.max === 1 && f.step === 1) return v > 0 ? 'on' : 'off';
  const text = `${Number.isInteger(f.step) ? Math.round(v) : v.toFixed(2)}${f.unit ? ' ' + f.unit : ''}`;
  return isOff(f, v) ? 'off' : text;
}

/** Whether this position turns its thing off, which the help text promises. */
export function isOff(f, value) {
  return f.min === 0 && Number(value) === 0 && /0 (is|only) /.test(String(f.help || '')) || (f.min === 0 && Number(value) === 0 && /0 leaves/.test(String(f.help || '')));
}

export function singJob(form, jobId = newJobId()) {
  const text = String((form && form.text) || '').trim();
  if (!text) return { problem: 'bad_input', detail: 'There are no words to sing.' };
  const job = { job_id: jobId, op: 'sing', text, mood: form.mood || 'info', speaker: true };
  if (form.tune && String(form.tune).trim()) {
    const notes = parseTune(form.tune);
    if (notes.problem) return notes;
    job.notes = notes;
  }
  return { job };
}

export function dayJob(jobId = newJobId()) {
  return { job_id: jobId, op: 'day' };
}

/** `60:1 62:0.5 64` — a note number and how many beats, one beat by default. */
export function parseTune(text) {
  const notes = [];
  for (const token of String(text).trim().split(/[\s,]+/)) {
    const m = /^(\d{1,3})(?::(\d*\.?\d+))?$/.exec(token);
    if (!m) return { problem: 'bad_input', detail: `"${token}" is not note:beats, like 60:1.` };
    notes.push({ midi: Number(m[1]), beats: m[2] === undefined ? 1 : Number(m[2]) });
  }
  return notes;
}

export function readResult(doc) {
  if (!doc || typeof doc !== 'object') return { ok: false, problem: 'bad_json', detail: 'The worker answered something that is not a JSON object.' };
  if (doc.ok === true && doc.result && typeof doc.result === 'object') return { ok: true, result: doc.result, elapsedMs: doc.elapsed_ms };
  const why = String(doc.error || 'The worker answered ok: false with no error.');
  return { ok: false, problem: /stored|store/.test(why) ? 'save_failed' : 'bad_input', detail: why };
}

/** The song's url, only when it is the file store's. */
export function songUrl(result) {
  const url = result && result.url;
  return typeof url === 'string' && url.startsWith('/api/files/singer/') ? url : null;
}

/** Speakers named on the retained chromecast tree: a topic → `Speaker/Basement_speaker`. */
export function speakerOf(topic) {
  const m = /\/chromecast\/Device\/([^/]+)\/([^/]+)\/name$/.exec(String(topic));
  return m && /speaker/i.test(m[1]) ? `${m[1]}/${m[2]}` : null;
}

/** Bars for the melody roll, in the SVG's own units. */
export function rollOf(score, width = 600, height = 120) {
  const notes = (score && score.notes) || [];
  const beats = (score && score.beats) || 1;
  const x = (b) => (b / beats) * width;
  if (!notes.length) return { notes: [], chords: [] };
  const low = Math.min(...notes.map((n) => n.midi));
  const high = Math.max(...notes.map((n) => n.midi));
  const span = Math.max(high - low, 7);
  const y = (m) => height - 18 - ((m - low) / span) * (height - 34);
  return {
    notes: notes.map((n) => ({ x: x(n.start), y: y(n.midi) - 3, w: Math.max(x(n.beats) - 1, 2), word: n.word || '' })),
    chords: ((score && score.chords) || []).map((c, i) => ({ x: x(c.start), w: x(c.beats), shade: i % 2 === 0 })),
  };
}

/** Drops all but the last position while a fader moves; the last one always goes. */
export class Sender {
  constructor(send, { everyMs = SEND_EVERY_MS, setTimer = defaultSetTimer } = {}) {
    this.send = send;
    this.everyMs = everyMs;
    this.setTimer = setTimer;
    this.held = null;
    this.waiting = false;
  }

  set(key, value) {
    this.held = { ...(this.held || {}), [key]: value };
    if (!this.waiting) this.flush();
  }

  flush() {
    if (!this.held) { this.waiting = false; return; }
    const set = this.held;
    this.held = null;
    this.waiting = true;
    this.send({ set });
    this.setTimer(() => this.flush(), this.everyMs);
  }
}

/**
 * Jobs, faders and every song over the bus.
 *   bus { subscribe(topic, cb(topic, text)), publish(topic, payload, opts) }
 */
export class SingerClient {
  constructor(bus, T, { setTimer = defaultSetTimer, clearTimer = defaultClearTimer, onDetail, onSong, onState } = {}) {
    this.bus = bus;
    this.topics = topics(T);
    this.pending = new Map();
    this.setTimer = setTimer;
    this.clearTimer = clearTimer;
    this.onSong = onSong;
    bus.subscribe(this.topics.result, (_t, text) => this.take(text));
    if (onDetail) bus.subscribe(this.topics.detail, (_t, text) => { const d = parseJson(text); if (d) onDetail(d); });
    if (onState) bus.subscribe(this.topics.state, (_t, text) => onState(String(text)));
    this.sender = new Sender((doc) => this.bus.publish(this.topics.command, doc, { qos: 1, retain: false }), { setTimer });
  }

  setFader(key, value) { this.sender.set(key, value); }

  send(job, timeoutMs = ANSWER_MS) {
    return new Promise((resolve, reject) => {
      const timer = this.setTimer(() => {
        this.pending.delete(job.job_id);
        reject({ problem: 'timeout', detail: `No answer to job ${job.job_id} in ${Math.round(timeoutMs / 1000)} s.` });
      }, timeoutMs);
      this.pending.set(job.job_id, { resolve, timer });
      this.bus.publish(this.topics.job, job, { qos: 1, retain: false });
    });
  }

  take(text) {
    const doc = parseJson(text);
    if (!doc) return false;
    const p = typeof doc.job_id === 'string' ? this.pending.get(doc.job_id) : null;
    if (p) {
      this.pending.delete(doc.job_id);
      this.clearTimer(p.timer);
      p.resolve(doc);
    }
    // Every song shows, the ones the bench sang by itself included.
    if (doc.ok === true && doc.result && doc.result.url && this.onSong) this.onSong(doc.result);
    return Boolean(p);
  }
}

function parseJson(text) {
  if (text && typeof text === 'object') return text;
  try { return JSON.parse(String(text)); } catch (e) { return null; }
}
