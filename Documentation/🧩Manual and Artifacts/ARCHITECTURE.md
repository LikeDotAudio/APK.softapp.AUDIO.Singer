# Architecture — AUDIO.Singer

```text
 the bus ─ RedFlag, status/state/presence, Read_Error, Log error, selftest, plugin state
    │                                  readings ─▶ Work::Measured ─▶ trend::Trends
    ▼                                                                    │ trends, values
 run_agent (MQTT thread) ─ events::Watcher ─▶ Work::Happened ─▶ Singer (render thread)
    ▲                                                                    │ waits for the Gap
 shell ─ op:"tell" (window, painted problems)                            ▼
 page  ─ op:"sing" / "day", command {"set":…}                  compose ─▶ render ─▶ WAV
                                                                         │
      …/singer/incoming/detail (retained: faders, engines, day)  ◀───────┤
      PUT http://Storage-Portal/api/files/singer/<id>.wav        ◀───────┤
      …/singer/incoming/result {url, lyric, score, …}            ◀───────┤
      …/chromecast/Media/Upload/<id>.wav, then Control/Cast      ◀───────┘ (a chosen speaker only)
```

## The two threads

The MQTT thread only classifies and queues; the broker's keep-alive waits for nobody. The render thread owns the faders, the waiting events, the day and the readings, and ticks once a second.

## Where the faders live

`outgoing/command` is a gesture and is never retained. The worker clamps it and republishes everything on the retained `incoming/detail`, and on start reads its own retained copy back (`Singer::restore`), waiting four seconds before standing the defaults. So positions survive a rebuild with no volume, and no contract leaf was added: `command` and `detail` were already in the closed set.

## The voice

A Rosenberg glottal pulse through five resonators in series; noise through one band for fricatives and stop bursts. A phoneme is a set of targets the resonators glide to. The vowel lands on the beat and the onset borrows from the time before it. It is a formant synthesizer, so it sounds like a machine singing. A sampled or neural voice would replace `render::sing` alone.

## The window

The shell (`OS/core/singer-notice`) looks at the front window every two seconds. When one has stayed in front six seconds it reads its title and any labelled numbers and sends a `tell`. A frame from another origin gives its title only.

## Known limits

- Letter-to-sound is rules plus an exception list (`phoneme.rs`), so an unusual word can be mispronounced. Add it to `exception`.
- A problem painted inside a softapp's own frame (`APKSoftapp.showProblem`) is not told; only the shell's `OS.showAppProblem` is.
- `value_leaves` in `config.ini` names the measurements. A new instrument family's leaf is added there.
