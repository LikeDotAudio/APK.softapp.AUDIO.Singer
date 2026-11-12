// Part of the APK.audio project — http://APK.audio — made by Anthony Kuzub
// MIT Licence. Free, for everyone, for ever. Full text in LICENSE at the root.
/* overlay.js — the Singer's overlay: the card that floats over the desk while a
   song plays. Part of the Singer softapp (owner 2026-11-11: "the overlay should be
   a soft app"); the OS shell (OS/core/singer-notice) loads this file by url and
   only hands it the song and the playing audio.

   What it carries (owner 2026-11-11):
     · the bouncing ball over the words (karaoke.js, the same component as the page);
     · a 🔇 MUTE button, always there ("this should always show up with a mute
       button") — it calls the host's onMute, which mutes the Singer strip;
     · what "and N more" stands for: the worker sends every distinct line of the
       batch as result.lines, worst first, and the card lists them under the words
       ("it sang an error of 42 problems... but i have no idea what failed").

   A plain script like karaoke.js: the shell's loader is not an importer. Pure
   helpers (moreText, linesToShow) are exported for the tests. */
(function (root) {
  'use strict';

  const STYLE_ID = 'apk-singer-overlay-style';
  const CSS = `
/* :where — no specificity, so a host that places the card itself (the shell's
   .singer-notice-ball is position: fixed, low and centred) keeps its place. A plain
   class here, injected after the shell's sheet, won and turned the card relative:
   it sat off the top of the screen with its Mute (measured 2026-11-11, ROAD-3700). */
:where(.apk-singer-overlay) { position: relative; }
.apk-singer-overlay-bar { position: absolute; top: 6px; right: 8px; display: flex; gap: 6px; z-index: 1; }
.apk-singer-overlay-btn { font: 600 12px/1 system-ui, sans-serif; padding: 5px 9px; border-radius: 6px; cursor: pointer;
  color: var(--text, #e5e5e5); background: rgba(255,255,255,0.06); border: 1px solid rgba(255,255,255,0.18); }
.apk-singer-overlay-btn:hover { background: rgba(255,255,255,0.14); }
.apk-singer-overlay-btn.is-mute { border-color: rgba(var(--apk-accent-rgb, 255,140,40), 0.6); }
.apk-singer-overlay-list { margin: 0; padding: 0 16px 12px 34px; max-height: 32vh; overflow-y: auto;
  font: 13px/1.45 system-ui, sans-serif; color: var(--text-muted, #b0b0b0); text-align: left; }
.apk-singer-overlay-list li { padding: 1px 0; }
.apk-singer-overlay-list[hidden] { display: none; }
`;

  /* "6 more ▾" — the toggle's words for the lines the song did not name. */
  function moreText(lines, named, open) {
    const rest = Math.max(0, (lines ? lines.length : 0) - (named || 0));
    if (!rest) return '';
    return `${rest} more ${open ? '▴' : '▾'}`;
  }

  /* The lines the song named are already sung; the list shows them all anyway,
     worst first, so the whole failure set reads in one place. */
  function linesToShow(song) {
    const lines = song && Array.isArray(song.lines) ? song.lines : [];
    return lines.filter((l) => typeof l === 'string' && l.trim()).slice(0, 50);
  }

  function namedCount(song, lines) {
    const lyric = String((song && song.lyric) || '');
    return lines.filter((l) => lyric.includes(l)).length;
  }

  function ensureStyle(doc) {
    if (doc.getElementById(STYLE_ID)) return;
    const style = doc.createElement('style');
    style.id = STYLE_ID;
    style.textContent = CSS;
    doc.head.appendChild(style);
  }

  /* Mount the card into `host`. opts: { audio, song, karaoke, onMute, onClose }.
     Returns { destroy }. */
  function mount(host, opts) {
    const doc = host.ownerDocument;
    ensureStyle(doc);
    const { audio, song } = opts || {};
    const karaoke = (opts && opts.karaoke) || root.APKKaraoke;
    host.classList.add('apk-singer-overlay');

    const bar = doc.createElement('div');
    bar.className = 'apk-singer-overlay-bar';
    const mute = doc.createElement('button');
    mute.type = 'button';
    mute.className = 'apk-singer-overlay-btn is-mute';
    mute.textContent = '🔇 Mute';
    mute.title = 'Mute the Singer (its strip on the desk); unmute it there or in the speaker menu';
    mute.addEventListener('click', (e) => { e.stopPropagation(); if (opts && opts.onMute) opts.onMute(); });
    bar.appendChild(mute);

    const lines = linesToShow(song);
    const named = namedCount(song, lines);
    let list = null;
    if (lines.length > named) {
      const more = doc.createElement('button');
      more.type = 'button';
      more.className = 'apk-singer-overlay-btn';
      more.textContent = moreText(lines, named, false);
      more.title = 'What else failed';
      list = doc.createElement('ol');
      list.className = 'apk-singer-overlay-list';
      list.hidden = true;
      for (const l of lines) {
        const li = doc.createElement('li');
        li.textContent = l;
        list.appendChild(li);
      }
      more.addEventListener('click', (e) => {
        e.stopPropagation();
        list.hidden = !list.hidden;
        more.textContent = moreText(lines, named, !list.hidden);
      });
      bar.insertBefore(more, mute);
    }
    const close = doc.createElement('button');
    close.type = 'button';
    close.className = 'apk-singer-overlay-btn';
    close.textContent = '✕';
    close.title = 'Dismiss this song';
    close.addEventListener('click', (e) => { e.stopPropagation(); if (opts && opts.onClose) opts.onClose(); });
    bar.appendChild(close);
    host.appendChild(bar);

    const ballHost = doc.createElement('div');
    host.appendChild(ballHost);
    const ball = (karaoke && audio && song && song.karaoke !== false && song.score) ? karaoke.mount(ballHost, audio, song.score) : null;
    if (!ball && song && song.lyric) ballHost.textContent = song.lyric;
    if (list) host.appendChild(list);

    return {
      destroy() {
        if (ball) ball.destroy();
        host.textContent = '';
        host.classList.remove('apk-singer-overlay');
      },
    };
  }

  root.APKSingerOverlay = { mount, moreText, linesToShow };
})(globalThis);
