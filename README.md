# AUDIO.Singer

> 🎶 **Singer** — the bench sings what happened. A Rust worker in the background (`Worker-SINGER`, token `singer`) turns connections, errors, values, trends and what is in the window into short songs: a lead voice, chord harmony and a background, rendered to a WAV and played as a notification. This page is its remote control: every control is a fader, plus a harmony engine selector.

📚 **Wiki:** [Documentation/README.md](Documentation/README.md) — [principles](Documentation/%F0%9F%8F%9BPhilosophy/PRINCIPLES.md), [architecture](Documentation/%F0%9F%A7%A9Manual%20and%20Artifacts/ARCHITECTURE.md), [delivery](Documentation/%F0%9F%8C%8DPublishing/DELIVERY.md).

---

## What it sings about

| Subject | Heard from | Sung like | Fader |
|---|---|---|---|
| Connections | `status`, `state`, `presence` leaves under `Device/` going alive ↔ dead (contracts `tokens/state.json`); `incoming/state` of a plugin | "the DMM 34401A lost its connection" | Connections |
| Errors | red flags with the instrument's words, the `error_leaves` readings, `System/Log/+/error`, a self-test failing, `System/Problems/#` | "the DMM 34401A says data out of range" | Errors |
| Values | the leaves `value_leaves` in `config.ini` names as measurements | "the power supply reads 12 point 5 volts" | Values (minutes between; 0 off) |
| Trends | a straight line that fits a reading's window and moved far enough | "the load is rising to 3 point 2 amps" | Trends (percent; 0 off), Trend span |
| The window | the OS shell, when a window has been in front six seconds | "the Digital Multimeter window shows reading 1 point 5 V" | Window |

The same words always sing the same tune, so a recurring event becomes a melody you recognise. A fault is minor and falls, good news is major and rises, and a value or a trend sings **its own history as its melody**. What happens during the Gap is sung together next: the worst by name, then "and 12 more".

## Sing along

On by default: wherever a song plays, a bouncing ball hops over the words, landing on each syllable as it is sung. `js/karaoke.js` is one component for this page and the OS shell's overlay (`OS/core/singer-notice`), and it reads the audio's own clock, so it cannot drift from the voice. Turn it off with **Sing along**; a click dismisses one song's overlay.

## The faders

The worker declares them (`SRC/src/settings.rs`) on the retained `incoming/detail`; the page draws whatever is declared. Level 0 is off: the harmony, the chords and the background are options by being faders.

**Voice** Level, Pitch, Vibrato, Breath, Size · **Melody** Tempo, Leap, Intro · **Harmony** Level, Voices, Spread · **Chords** Level, Richness, Pace · **Background** Level, Motion, Brightness · **Output** Master, Reverb · **Sing about** Connections, Errors, Values, Trends, Window · **Notify** Gap, Severity, Trend span, Day tune

**Harmony engines:** Choir, Parallel thirds, Barbershop, Open fifths, Jazz, Drone (`SRC/src/harmony.rs`).

## Repository

| Path | What |
|---|---|
| `SRC/src/events.rs` | What happened, read off the bus; a retained copy is only the baseline |
| `SRC/src/trend.rs` | Rolling windows of readings: trends and value songs |
| `SRC/src/phoneme.rs` | Words to syllables to sounds, numbers digit by digit |
| `SRC/src/compose.rs` | Words and a mood to a score, seeded from the words |
| `SRC/src/harmony.rs` | The harmony engines |
| `SRC/src/render.rs` | The formant voice, the choir, the background, the room, the WAV |
| `SRC/src/lib.rs` | The agent: bus loop, render thread, jobs, faders |
| `SRC/src/bin/apk-singer-render.rs` | A song on the command line, no bus |
| `index.html`, `css/`, `js/` | The page; `js/singer.js` is its logic with no DOM, `js/karaoke.js` the bouncing ball |
| `Docker/` | The worker's image and compose stack |
| `../../../OS/core/singer-notice/` (in APK.audio) | The shell's end: plays songs and tells the window |

## The job

```jsonc
// …/singer/outgoing/job (not retained); the answer, same job_id, on …/singer/incoming/result
{"job_id": "a1", "op": "sing", "text": "hello world", "mood": "good", "notes": [{"midi": 60, "beats": 1}]}
{"job_id": "a2", "op": "day"}
{"job_id": "a3", "op": "tell", "about": "window", "line": "the mixer window is in front"}
// …/singer/outgoing/command (not retained): fader positions; stood retained on …/singer/incoming/detail
{"set": {"voice_level": 70, "harmony_engine": "barbershop"}}
```

`notes` is optional: words and MIDI notes in, singing out. `mood` is `info`, `good`, `warning` or `fault`.

## Hear it without a bench

```bash
cargo run --release --manifest-path SRC/Cargo.toml --bin apk-singer-render -- out.wav "the oscilloscope failed" fault choir harmony_voices=3
```

## Manual and references
* [User manual](Documentation/%F0%9F%A7%A9Manual%20and%20Artifacts/MANUAL.md)
* [Contracts](Documentation/%F0%9F%A4%9DStandards%20and%20Protocols/CONTRACTS.md)
* [Character of the code](Documentation/%F0%9F%8F%9BPhilosophy/CHARACTER.md)
* [Development ideas](Documentation/%F0%9F%92%A1Notes%20and%20Ideas/DEVELOPMENT-IDEAS.md)

<!-- wiki:smoke -->
**Smoke test** — ✅ PASS 4/4 since 2026-11-12 00:15 EST — [results](Documentation/%F0%9F%A7%A9Manual%20and%20Artifacts/SMOKE.md)
<!-- /wiki:smoke -->
