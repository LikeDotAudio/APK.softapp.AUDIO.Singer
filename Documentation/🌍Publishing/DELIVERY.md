# Delivery — AUDIO.Singer

Two deliveries:

| What | Where it lands | After an edit |
|---|---|---|
| The worker | image `worker-singer:local`, container `Worker-SINGER`, project `workers` | `docker compose -f PODS/POD.workers/Docker/docker-compose.yml up -d --build singer` |
| The page | inside `WEB.Frontend-Assets` with every softapp | `PODS/POD.manager/MANAGER.Docktor/K8/up-stack.sh WEB.Frontend-Assets` |

The shell's end (`OS/core/singer-notice`) is in the OS: `up-stack.sh WEB.OsApi`, then `WEB.Frontend-Assets`. Storage-Portal's allow-list (`DATABASE.server.SQL` `nginx.conf`) and the sweep (`50-apk-file-retention.sh`) name the `singer` prefix.

Tests: `cargo test --manifest-path SRC/Cargo.toml`, `npm test`, and in the shell `node --test OS/core/singer-notice/singer-notice.test.js`.
