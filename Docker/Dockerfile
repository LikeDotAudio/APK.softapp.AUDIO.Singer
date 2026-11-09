# Part of the APK.audio project — http://APK.audio — made by Anthony Kuzub
# MIT Licence. Free, for everyone, for ever. Full text in LICENSE at the root.
#
# Worker-SINGER — the bench sings what happens to it. Rust, no audio libraries:
# the synth is its own code and the image plays nothing.
#   docker compose -f 'PODS/POD.workers/Docker/docker-compose.yml' up -d --build singer
#
# THE BUILD CONTEXT IS THE REPO ROOT (the rule every image that links the SDK
# follows, .apk.scripts/plugin_standalone.py): the crate names apk-plugin-runner
# and apkaudio-contracts by tag, so a clone builds on its own; THE IMAGE builds
# the checkout's runner and contracts instead, patched in with --config.

# ---------- build ----------
FROM rust:1.94-bookworm AS build
WORKDIR /src
ENV CARGO_TARGET_DIR=/src/target
COPY rust-toolchain.toml ./

# THE DESTINATION MIRRORS THE CHECKOUT. NODE.BareMetal/SRC/contracts is a
# SYMLINK to <repo>/contracts in a checkout; the real directories land there.
COPY ["contracts/rust",   "./PODS/POD.THICK/NODE.BareMetal/SRC/contracts/rust"]
COPY ["contracts/tokens", "./PODS/POD.THICK/NODE.BareMetal/SRC/contracts/tokens"]
# problems.rs include_str!s ../../problems/problems.json — the errors-and-fixes catalogue.
COPY ["contracts/problems", "./PODS/POD.THICK/NODE.BareMetal/SRC/contracts/problems"]
# contracts 2.2.0+ (capture_rule, unit gate) include_str!s these too: the topic grammar the
# Python package ships, the rig schema and the vectors — the same three DISCOVERY.Engine's
# image copies (ROAD-3565 there, ROAD-3602 here).
COPY ["contracts/python/apkaudio_contracts/topic_grammar.json", "./PODS/POD.THICK/NODE.BareMetal/SRC/contracts/python/apkaudio_contracts/topic_grammar.json"]
COPY ["contracts/proto", "./PODS/POD.THICK/NODE.BareMetal/SRC/contracts/proto"]
COPY ["contracts/vectors", "./PODS/POD.THICK/NODE.BareMetal/SRC/contracts/vectors"]
COPY ["PODS/POD.THICK/DISCOVERY.Engine/SRC/Cargo.toml", "./PODS/POD.THICK/DISCOVERY.Engine/SRC/Cargo.toml"]
COPY ["PODS/POD.THICK/DISCOVERY.Engine/SRC/RUNNER",     "./PODS/POD.THICK/DISCOVERY.Engine/SRC/RUNNER"]
ARG TOOL=PODS/POD.THIN/Softapps/AUDIO/AUDIO.Singer
COPY ["PODS/POD.THIN/Softapps/AUDIO/AUDIO.Singer/SRC/Cargo.toml", "./PODS/POD.THIN/Softapps/AUDIO/AUDIO.Singer/SRC/Cargo.toml"]
COPY ["PODS/POD.THIN/Softapps/AUDIO/AUDIO.Singer/SRC/Cargo.lock", "./PODS/POD.THIN/Softapps/AUDIO/AUDIO.Singer/SRC/Cargo.lock"]
COPY ["PODS/POD.THIN/Softapps/AUDIO/AUDIO.Singer/SRC/config.ini", "./PODS/POD.THIN/Softapps/AUDIO/AUDIO.Singer/SRC/config.ini"]
COPY ["PODS/POD.THIN/Softapps/AUDIO/AUDIO.Singer/SRC/agent.toml", "./PODS/POD.THIN/Softapps/AUDIO/AUDIO.Singer/SRC/agent.toml"]
COPY ["PODS/POD.THIN/Softapps/AUDIO/AUDIO.Singer/SRC/src", "./PODS/POD.THIN/Softapps/AUDIO/AUDIO.Singer/SRC/src"]

# NOT --locked: patching the SDK to the copied paths rewrites those lock entries
# in this build stage only; every other crate keeps its committed pin.
ARG SDK=https://github.com/LikeDotAudio/APK.plugin.SDK
RUN set -e; \
    P1="patch.\"$SDK\".apk-plugin-runner.path=\"PODS/POD.THICK/DISCOVERY.Engine/SRC/RUNNER\""; \
    P2="patch.\"$SDK\".apkaudio-contracts.path=\"PODS/POD.THICK/NODE.BareMetal/SRC/contracts/rust\""; \
    cargo build --release --config "$P1" --config "$P2" \
        --manifest-path "$TOOL/SRC/Cargo.toml" --bin apk-worker-singer; \
    cargo build --release --config "$P1" --config "$P2" \
        --manifest-path "$TOOL/SRC/Cargo.toml" -p apk-plugin-runner --bin apk-plugin-health; \
    mkdir -p /out \
 && cp target/release/apk-worker-singer target/release/apk-plugin-health /out/

# ---------- runtime ----------
FROM debian:bookworm-slim
# Not root: the worker opens no port and touches no device.
RUN useradd --uid 10001 --no-create-home --shell /usr/sbin/nologin worker
COPY --from=build /out/ /usr/local/bin/
USER worker
ENTRYPOINT ["apk-worker-singer"]
