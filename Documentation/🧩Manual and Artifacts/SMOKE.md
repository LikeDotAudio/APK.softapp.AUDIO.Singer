# Smoke test — AUDIO.Singer

Is `AUDIO.Singer` deployed? Written by `.apk.scripts/smoke.py` from the module's own shape; what each check means is in that script's header.

← [Wiki home](../README.md)

**❌ FAIL** — 2/3 checks, since 2026-11-09 00:46 EST

| Check | Target | Result | Detail |
|---|---|---|---|
| pushed | [APK.softapp.AUDIO.Singer](https://github.com/LikeDotAudio/APK.softapp.AUDIO.Singer.git) | ✅ | HEAD is on origin |
| container | `Worker-SINGER` | ✅ | running, healthy |
| web | [index.html](https://apk.audio/APK%3ASoftapps/AUDIO/AUDIO.Singer/index.html) | ❌ | HTTPError: HTTP Error 404: Not Found |

Re-run: `python3 .apk.scripts/smoke.py PODS/POD.THIN/Softapps/AUDIO/AUDIO.Singer`

<!-- smoke:sig 8de53183f78e since 2026-11-09 00:46 EST -->
