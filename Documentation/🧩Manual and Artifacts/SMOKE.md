# Smoke test — AUDIO.Singer

Is `AUDIO.Singer` deployed? Written by `.apk.scripts/smoke.py` from the module's own shape; what each check means is in that script's header.

← [Wiki home](../README.md)

**✅ PASS** — 4/4 checks, since 2026-11-12 00:15 EST

| Check | Target | Result | Detail |
|---|---|---|---|
| pushed | [APK.softapp.AUDIO.Singer](https://github.com/LikeDotAudio/APK.softapp.AUDIO.Singer.git) | ✅ | HEAD is on origin |
| container | `Worker-SINGER` | ✅ | running, healthy |
| web | [index.html](https://apk.audio/APK%3ASoftapps/AUDIO/AUDIO.Singer/index.html) | ✅ | HTTP 200 |
| app | `OS/Singer` → `PODS/POD.THIN/Softapps/AUDIO/AUDIO.Singer/index.html` | ✅ | present |

Re-run: `python3 .apk.scripts/smoke.py PODS/POD.THIN/Softapps/AUDIO/AUDIO.Singer`

<!-- smoke:sig 89a0b3b7d521 since 2026-11-12 00:15 EST -->
