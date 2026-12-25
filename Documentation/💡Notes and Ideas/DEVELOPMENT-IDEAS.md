# Development ideas — AUDIO.Singer

These ideas are visible in the files and the history. This page is not a plan. Roadmap items are only in the root `roadmap.htm`.

## A different voice
A sampled or neural voice would replace `render::sing` alone (`SRC/src/render.rs:217`). The score and the lyric stay.

## Declared controls
The fader table goes on the retained `detail`. A new fader in Rust appears on the page with no page change.

## One ball component
`js/karaoke.js` is used by the page and by the shell overlay. Any app that has a timed lyric could use it.

## Songs about new things
`value_leaves` and `error_leaves` are lists in `config.ini`. A new instrument family needs no code change.

## The roadmap ids in the code
The code cites ROAD-3695, ROAD-3700, ROAD-3714 and ROAD-3715. They are in the root `roadmap.htm`.
