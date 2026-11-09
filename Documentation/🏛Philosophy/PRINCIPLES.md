# Principles — AUDIO.Singer

- **The worker is the instrument; the page is a remote control.** It watches and sings with no page open (`SRC/src/lib.rs` `run_agent`). Closing the page changes nothing.
- **Rendered, then played.** The owner's choice: nothing runs in real time. A song is composed and rendered to a WAV on its own thread, so the bus loop never waits for it (`Singer::run`).
- **The engine declares the controls.** `SRC/src/settings.rs` `FADERS` and `harmony.rs` `Engine::ALL` go out on the retained `incoming/detail`, and the page knows no fader by name (`js/singer.js`). A fader added in Rust appears on the page.
- **Every control is a fader, and level 0 is off.** The owner asked for faders throughout; the harmony, the chords and the background are options by being faders. The harmony engine is the one selector.
- **A retained copy is the past.** It sets the baseline and never sings; only a change does (`events.rs`). A restart does not sing the week back.
- **A notification may not become a racket.** The Gap fader holds everything that happens meanwhile, and a batch names the worst and counts the rest (`batch_lyric`). Neighbourhood protocols stay quiet (`connection_skip` in `config.ini`).
- **The same words sing the same tune.** Everything is seeded from the words (`compose.rs`), so a recurring event becomes a melody you recognise.
- **A value's melody is its own history.** A value or a trend hands the composer its series as the contour (`compose_shaped`).
- **It asks no instrument anything.** It only listens to what the bench already publishes, keeping the GPIB golden rule by having no part in it.
- **A speaker is chosen, never assumed.** Casting interrupts whatever a speaker is playing, so it is off until someone picks one.
- **The audio is the ball's clock.** `js/karaoke.js` places the ball from `audio.currentTime` on every frame, so a stall or a seek cannot separate it from the voice.
