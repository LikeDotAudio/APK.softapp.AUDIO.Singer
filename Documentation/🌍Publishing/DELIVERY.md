# Delivery — AUDIO.Singer

Two deliveries:

| What | Where it lands | After an edit |
|---|---|---|
| The worker | image `worker-singer:local`, container `Worker-SINGER`, project `workers` | `docker compose -f PODS/POD.workers/Docker/docker-compose.yml up -d --build singer` |
| The page | inside `WEB.Frontend-Assets` with every softapp | `PODS/POD.manager/MANAGER.Docktor/K8/up-stack.sh WEB.Frontend-Assets` |

The shell's end (`OS/core/singer-notice`) is in the OS: `up-stack.sh WEB.OsApi`, then `WEB.Frontend-Assets`. Storage-Portal's allow-list (`DATABASE.server.SQL` `nginx.conf`) and the sweep (`50-apk-file-retention.sh`) name the `singer` prefix.

Tests: `cargo test --manifest-path SRC/Cargo.toml`, `npm test`, and in the shell `node --test OS/core/singer-notice/singer-notice.test.js`.

## Delivered 2026-11-11 – 2026-11-12

From this repository's own commits (the commit message is the record):

- Singer overlay is the softapp's own component (js/overlay.js): 🔇 Mute always, the ball, and every failed line behind 'N more'; the worker sends result.lines (distinct, worst first, ≤50) (`2b18edc`)
- vendor: apk-contracts web bundle refreshed (report.ts: LogLine + ProblemRecord, System/Problems family) (`b839e44`)
- vendor/apk-softapp: re-vendored — every problem card is reported through the SDK (ROAD-3695 step 2) (`093f323`)
- vendor: apk-contracts web bundle refreshed from contracts/generated/web (five report codes, ROAD-3695; unit-gate, ROAD-3684) (`8362228`)
- ROAD-3700: the overlay card stays where the shell puts it — its position rule is :where(), so .singer-notice-ball keeps position: fixed (`b50bd3c`)
- Worker-SINGER hears System/Problems/# — every problem anyone raised, sung once in the catalogue's words (ROAD-3695 step 9) (`0c199bd`)
- ROAD-3715: Singer lyrics read as sentences — red-flag why gets its clause, quoted SCPI dropped, every model's error leaf heard (`d5d9b39`)
- re-vendor apk-contracts web bundle: contracts 2.4.0 retires APK.audio/Tests/{suite} (ROAD-3729) (`3f3c2ca`)
- pin sdk-v2.4 (ROAD-3731: contracts 2.4.0 published) (`1812fa1`)
- wiki: lanes, README and smoke result refreshed (wiki.py + smoke.py) (`981e1ae`)
- vendor: apk-contracts re-vendored (contracts gained the youtube_audio problem codes, root f013ba68a) (`05e3963`)
- vendor/apk-contracts: refresh to contracts/generated/web after ROAD-3759 (contracts split; CHAT_TOPIC origin note) (`3e9912e`)
- vendor: apk-softapp / apk-table re-joined from their parts (one GENERATED banner line; ROAD-3762) (`085c8df`)
