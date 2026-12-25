# Contracts — AUDIO.Singer

## Bus topics (base `APK.audio/System/Protocols/singer/`)
| Topic | Worker | Retained | Payload |
|---|---|---|---|
| `outgoing/job` | subscribes | no (a retained job is ignored) | `sing`, `day` or `tell` job |
| `outgoing/command` | subscribes | no (a retained command is ignored) | `{"set": {key: value}}` |
| `incoming/result` | publishes | no | reply envelope |
| `incoming/detail` | publishes and reads back on start | yes | faders, engines, positions, day, recent, waiting |
| `incoming/state` | publishes `listening` | yes | plain text |

The loop is `SRC/src/lib.rs:505`. Jobs are parsed at `SRC/src/lib.rs:122`.

## Job
| Field | Rule |
|---|---|
| `job_id` | `A-Z a-z 0-9 - _`, at most 64 (`SRC/src/lib.rs:109`) |
| `op` | `sing`, `day` or `tell` |
| `text` | for `sing`, at most `max_text_chars` |
| `mood` | `info`, `good`, `warning`, `fault` |
| `notes` | optional `{midi 24-96, beats 0.0625-32}` |
| `about`, `line` | for `tell`: `connection`, `error`, `value`, `trend` or `window` |

Reply: `{ job_id, tool: "AUDIO.Singer", op, ok, result, error, elapsed_ms }`.

## What the worker listens to
The bounded families are in `SRC/src/events.rs:116`.
* `System/Captures/RedFlag/#`
* `System/Protocols/+/incoming/state` and `+/incoming/selftest_report`
* `System/Log/+/error` and `System/Problems/#`
* `System/Protocols/+/Device/+/+/+/Reading/#`, `.../status` and `.../presence`
* `.../Protocols/chromecast/Media/Stored/#`

A retained message is the baseline and never sings (`SRC/src/events.rs:12`).

## HTTP
The worker sends the WAV with `PUT http://Storage-Portal/api/files/singer/<job_id>.wav` (`SRC/src/store.rs:20`). The page plays only URLs under `/api/files/singer/` (`js/singer.js:101`).

## Cast
The worker publishes the file to `chromecast/Media/Upload/<file>`. Then it sends `Cast` to the chosen device with `apkmedia:<file>`.

## Configuration: `SRC/config.ini` `[singer]`
| Key | Default | Meaning |
|---|---|---|
| `raise`, `enabled` | `compose`, `true` | how it is raised |
| `file_store_origin`, `file_store_path` | `http://Storage-Portal`, `/api/files/singer/` | WAV destination |
| `put_timeout_s` | 30 | upload time limit |
| `max_job_bytes`, `max_text_chars`, `max_notes`, `max_song_s` | 262144, 400, 256, 45 | job limits |
| `lyric_words`, `max_sung_events` | 14, 2 | how much one song says |
| `state_leaves`, `connection_skip` | see file | what counts as a connection; neighbourhood protocols to skip |
| `value_leaves`, `error_leaves` | see file | measurement and error leaves |
| `trend_min_samples`, `trend_min_fit`, `settle_s` | 6, 0.6, 120 | trend detection |

A test fails if a key is read by nothing (`SRC/src/lib.rs:610`).

## Faders
There are 28 faders in `SRC/src/settings.rs:30`. The page knows none by name; it draws what `incoming/detail` declares. A change out of range is clamped. An unknown name is refused.
Further settings are `harmony_engine`, `speaker` (`<category>/<device>`), `desktop`, `enabled` and `karaoke`.

## Command line
`apk-singer-render <out.wav> "<words>" [mood] [engine] [key=value ...]` (`SRC/src/bin/apk-singer-render.rs:6`).

## Ports and telemetry
The container publishes no port. The runner telemetry is on loopback port 8242 (`SRC/agent.toml:14`) and serves `/status` and `/telemetry`. `APK_TELEMETRY_PORT` overrides it.

## Container and environment
`Docker/docker-compose.yml` names `Worker-SINGER`, project `workers`. It reads `APK_POD`, `MQTT_HOST`, `MQTT_PORT`, `APK_MQTT_USERNAME`, `APK_MQTT_PASSWORD`, `APK_NODE` and `APK_IMAGE_REV` (`Docker/docker-compose.yml:41`).

## Page
The page calls `describe()` with its inputs, outputs, controls and problems (`js/app.js:252`). It sends at most one change every 120 ms (`js/singer.js:19`) and waits 30 s for an answer (`js/singer.js:17`).

## Cast media topics (under `APK.audio/System/Protocols/chromecast`)
| Topic | Direction | Retained | Payload | Kept at |
|---|---|---|---|---|
| `Media/Upload/<job_id>.wav` | worker publishes | no | the WAV bytes | `SRC/src/lib.rs:313` |
| `Media/Stored/<name>` | worker subscribes (`Media/Stored/#`) | | the file is stored | `SRC/src/lib.rs:557`, `:572` |
| `Device/<speaker>/Control/Cast` | worker publishes | no | `apkmedia:<file>` | `SRC/src/lib.rs:319` |
| `Device/+/+/name` | page subscribes | | the speakers to offer | `js/app.js:242` |

## Result and detail documents
`result`: `filename`, `url`, `lyric`, `mood`, `source`, `seconds`, `sample_rate`, `engine`, `score`, `desktop`, `karaoke`, `speaker`, `render_ms`, `at` (`SRC/src/lib.rs:283-300`).

`score`: `key`, `tempo`, `beats`, `notes[{midi, start, beats, word, text, word_start}]`, `chords[{start, beats, degree}]` (`SRC/src/lib.rs:200`).

`incoming/detail`: `tool`, `faders`, `engines[{id, label, help}]`, `positions`, `day`, `recent`, `waiting` (`SRC/src/lib.rs:224`).

## Components that the OS shell loads by URL
The shell loads these plain scripts from `/APK:Softapps/AUDIO/AUDIO.Singer/js/` (`OS/core/singer-notice/singer-notice.js:28-31` in the OS repository).

| File | Global | Functions | Kept at |
|---|---|---|---|
| `js/karaoke.js` | `APKKaraoke` | `timeline`, `ballAt`, `mount(host, audio, score)` | `js/karaoke.js:136` |
| `js/overlay.js` | `APKSingerOverlay` | `mount(host, {audio, song, karaoke, onMute, onClose})`, `moreText`, `linesToShow` | `js/overlay.js:133` |

`js/singer.js` is an ES module: `topics`, `singJob`, `dayJob`, `parseTune`, `readResult`, `songUrl`, `speakerOf`, `rollOf`, `Sender`, `SingerClient` and others (`js/singer.js:16-155`).

## Manifest
`display.json`: `id` `Singer`, `kind` `web`, `entry` `index.html`, `requires` worker `singer` and service `broker`.

## Log lines and problem records (shared runner)
The worker also sends `APK.audio/System/Log/singer/{level}` and retained `APK.audio/System/Problems/singer/{key}` through `apk-plugin-runner`.

## Names in the source that are not contracts

The source holds these names. Each one is not a contract, for the reason given.

| Name | File and line | Why |
|---|---|---|
| `APK.audio/System/Captures/RedFlag/visa-DMM-34401A-DevttyUSB0` | `SRC/src/events.rs:586` | test value in unit test code: instance of pattern `APK.audio/System/Captures/RedFlag/<device>` |
| `APK.audio/System/Protocols/visa/Device/DMM/34401A/DevttyUSB0/Reading/Read_Error` | `SRC/src/events.rs:590` | test value in unit test code: instance of pattern `APK.audio/System/Protocols/visa/Device/…/Reading/<command>` |
| `APK.audio/System/Problems/visa/timeout-1a2b3c4d` | `SRC/src/events.rs:781` | test value in unit test code: instance of pattern `APK.audio/System/Problems/<source>/<key>` |
| `APK.audio/System/Problems/os-shell/fetch_failed` | `SRC/src/events.rs:786` | test value in unit test code: instance of pattern `APK.audio/System/Problems/<source>/<key>` |
| `APK.audio/System/Protocols/visa/Device/DMM/34401A/Dev0/Reading/MEASure_Voltage_DC` | `SRC/src/events.rs:843` | test value in unit test code: instance of pattern `APK.audio/System/Protocols/visa/Device/…/Reading/<command>` |
| `APK.audio/System/Protocols/visa/Device/DMM/34401A/Dev0/Reading/Get_Voltage_Range` | `SRC/src/events.rs:849` | test value: a `Get_` reading that the unit test expects the singer to ignore |
| `APK.audio/something/else` | `SRC/src/events.rs:864` | test value: a made-up topic that the unit test expects the singer to ignore |
