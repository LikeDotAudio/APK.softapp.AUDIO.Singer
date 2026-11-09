// Part of the APK.audio project — http://APK.audio — made by Anthony Kuzub
// MIT Licence. Free, for everyone, for ever. Full text in LICENSE at the root.
/* karaoke.js — the bouncing ball, one component for the Singer page and the OS
   shell's overlay (OS/core/singer-notice loads this file by its url).

   THE AUDIO IS THE CLOCK. The ball is placed from audio.currentTime on every
   frame, never from a timer of its own, so a song that stalls, seeks or loads
   late cannot leave the ball ahead of the voice. Song and score come from the
   worker: score.notes[i] = {start, beats, text, word_start} in beats, and
   score.tempo. The ball lands on a syllable exactly when it is sung.

   A plain script rather than a module, because the shell's loader is not an
   importer. It stays out of the page's way: no styles outside its own class. */
(function (root) {
  'use strict';

  const STYLE_ID = 'apk-karaoke-style';
  const CSS = `
.apk-karaoke { position: relative; padding: 34px 14px 12px; text-align: center; line-height: 1.5; font: 600 22px/1.5 system-ui, sans-serif; color: var(--text-muted, #a0a0a0); }
.apk-karaoke-lines { display: flex; flex-wrap: wrap; justify-content: center; }
.apk-karaoke-syl { white-space: pre; transition: color .08s linear; }
.apk-karaoke-syl.sung { color: var(--apk-accent, #e0a030); }
.apk-karaoke-syl.now { color: #fff; }
.apk-karaoke-ball { position: absolute; left: 0; top: 0; width: 14px; height: 14px; margin: -7px 0 0 -7px; border-radius: 50%; background: var(--apk-accent, #e0a030); box-shadow: 0 0 10px var(--apk-accent, #e0a030); will-change: transform; }
`;

  /* The syllables in order, each with when it starts in seconds. Notes past the
     words hold the last syllable, so they have no text and draw nothing. */
  function timeline(score) {
    const beat = 60 / ((score && score.tempo) || 120);
    return ((score && score.notes) || [])
      .filter((n) => n.text)
      .map((n) => ({ text: n.text, wordStart: Boolean(n.word_start), at: n.start * beat, end: (n.start + n.beats) * beat }));
  }

  /* Where the ball is at time t: on syllable `index`, `hop` of the way (0..1) to
     the next, `height` above the words (0 on the landing). Before the first
     syllable it comes in from the left over one hop; after the last it stays. */
  function ballAt(steps, t) {
    if (!steps.length) return null;
    if (t < steps[0].at) {
      const lead = Math.min(steps[0].at, 0.6);
      const p = lead > 0 ? Math.max(0, 1 - (steps[0].at - t) / lead) : 1;
      return { index: -1, hop: p, height: 4 * p * (1 - p) };
    }
    let i = steps.length - 1;
    while (i > 0 && t < steps[i].at) i -= 1;
    const next = steps[i + 1];
    if (!next) return { index: i, hop: 0, height: 0 };
    const p = Math.min(1, (t - steps[i].at) / Math.max(next.at - steps[i].at, 0.001));
    return { index: i, hop: p, height: 4 * p * (1 - p) };
  }

  function addStyle(doc) {
    if (doc.getElementById(STYLE_ID)) return;
    const el = doc.createElement('style');
    el.id = STYLE_ID;
    el.textContent = CSS;
    doc.head.appendChild(el);
  }

  /* Draw this song in `host` and follow `audio` until destroy(). */
  function mount(host, audio, score) {
    const doc = host.ownerDocument;
    const steps = timeline(score);
    host.textContent = '';
    if (!steps.length) return { destroy() {} };
    addStyle(doc);
    const box = doc.createElement('div');
    box.className = 'apk-karaoke';
    const lines = doc.createElement('div');
    lines.className = 'apk-karaoke-lines';
    const spans = steps.map((step, i) => {
      const span = doc.createElement('span');
      span.className = 'apk-karaoke-syl';
      const opensWord = step.wordStart && i > 0;
      span.textContent = (opensWord ? ' ' : '') + step.text;
      lines.appendChild(span);
      return span;
    });
    const ball = doc.createElement('div');
    ball.className = 'apk-karaoke-ball';
    box.append(lines, ball);
    host.appendChild(box);

    const still = Boolean(doc.defaultView && doc.defaultView.matchMedia && doc.defaultView.matchMedia('(prefers-reduced-motion: reduce)').matches);
    const BOUNCE = 24;
    let frame = 0;
    let lastIndex = -2;

    /* Above the middle of the syllable's letters, ignoring a leading space. */
    const seat = (i) => {
      const r = spans[i].getBoundingClientRect();
      const b = box.getBoundingClientRect();
      const pad = spans[i].textContent.startsWith(' ') ? 6 : 0;
      return { x: r.left - b.left + pad + (r.width - pad) / 2, y: r.top - b.top - 2 };
    };

    function draw() {
      const at = ballAt(steps, audio.currentTime || 0);
      if (!at) return;
      if (at.index !== lastIndex) {
        spans.forEach((s, i) => {
          s.classList.toggle('sung', i < at.index);
          s.classList.toggle('now', i === at.index);
        });
        lastIndex = at.index;
      }
      const to = seat(Math.min(at.index + 1, spans.length - 1));
      const from = at.index >= 0 ? seat(at.index) : { x: to.x - 40, y: to.y };
      const x = from.x + (to.x - from.x) * at.hop;
      const y = from.y + (to.y - from.y) * at.hop - (still ? 0 : at.height * BOUNCE);
      ball.style.transform = `translate(${x}px, ${y}px)`;
    }

    function loop() {
      draw();
      frame = audio.paused || audio.ended ? 0 : doc.defaultView.requestAnimationFrame(loop);
    }
    const start = () => { if (!frame) frame = doc.defaultView.requestAnimationFrame(loop); };
    audio.addEventListener('play', start);
    audio.addEventListener('seeked', draw);
    draw();
    if (!audio.paused) start();

    return {
      destroy() {
        if (frame) doc.defaultView.cancelAnimationFrame(frame);
        audio.removeEventListener('play', start);
        audio.removeEventListener('seeked', draw);
        host.textContent = '';
      },
    };
  }

  root.APKKaraoke = { timeline, ballAt, mount };
})(globalThis);
