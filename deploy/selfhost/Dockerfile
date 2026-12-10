# Build locally: docker compose -f deploy/selfhost/compose.yaml build
FROM rust:1.93-slim-bookworm AS builder
ARG TARGETARCH
ARG CARGO_BUILD_JOBS=2
ENV CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS}
RUN apt-get update && apt-get install -y --no-install-recommends python3 python3-venv ca-certificates \
    && rm -rf /var/lib/apt/lists/*
RUN python3 -m venv /opt/buildenv
ENV PATH="/opt/buildenv/bin:${PATH}"
RUN pip install --no-cache-dir hatchling==1.27.0 \
    && rustup target add wasm32-unknown-unknown \
    && case "$TARGETARCH" in \
         arm64) machine=aarch64; digest=6fd2743df4dab8e8f13467d0b9d41d0403f440060eafed6c150a096f199a2e95 ;; \
         amd64) machine=x86_64; digest=3f3e7ae0c0a7448fcb00e9fc284477e0315ac0f1ff8328f32f6bf9ac7fe4b02c ;; \
         *) exit 1 ;; esac \
    && tool="wasm-bindgen-0.2.106-${machine}-unknown-linux-musl" \
    && python -c "import urllib.request; urllib.request.urlretrieve('https://github.com/wasm-bindgen/wasm-bindgen/releases/download/0.2.106/${tool}.tar.gz', '/tmp/tool.tgz')" \
    && echo "$digest  /tmp/tool.tgz" | sha256sum -c - \
    && tar -xzf /tmp/tool.tgz -C /usr/local/bin --strip-components=1 "$tool/wasm-bindgen"
WORKDIR /source
COPY LICENSE-MIT LICENSE-APACHE NOTICE Cargo.toml Cargo.lock pyproject.toml hatch_build.py ./
COPY docs/deploy/selfhost-sources.tsv docs/deploy/licenses.md docs/deploy/THIRD-PARTY-NOTICES.txt docs/deploy/
COPY deploy/selfhost/requirements.lock deploy/selfhost/requirements.lock
COPY examples/longtail-559-406-frame.json examples/longtail-559-406-study.json examples/
COPY crates/ crates/
COPY vendor/cadrum/ vendor/cadrum/
COPY src/bikecraft/ src/bikecraft/
COPY scripts/build_wasm.py scripts/build_macos_wheel.py scripts/build_linux_arm64_wheel.py scripts/build_selfhost_wheel.py scripts/
RUN --mount=type=cache,id=bikecraft-cargo-${TARGETARCH},target=/cache,sharing=locked \
    python scripts/build_selfhost_wheel.py --target-dir /cache --out-dir /wheels \
    && wheel=$(ls /wheels/bikecraft-*.whl) \
    && pip download --only-binary=:all: -c deploy/selfhost/requirements.lock --dest /dependencies "${wheel}[step-ocp]" \
    && cp "$wheel" /dependencies/

FROM builder AS archive-builder
COPY scripts/package_selfhost.py scripts/install_local_wheel.py scripts/
COPY docs/deploy/self-hosting.md docs/deploy/archive-quick-start.md docs/deploy/selfhost-runtime-inputs.json docs/deploy/
COPY deploy/selfhost/start.py deploy/selfhost/start.sh deploy/selfhost/
RUN python scripts/package_selfhost.py --wheel /wheels/bikecraft-*.whl --wheelhouse /dependencies --out-dir /archives

FROM scratch AS archive
COPY --from=archive-builder /archives/ /

FROM python:3.11-slim-bookworm@sha256:ef56ae98435cc40d8a27020b0b32a9941515acd5840f0fba34858bb34dd362d1 AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends libgl1 libglu1-mesa libgomp1 \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --gid 10001 bikecraft && useradd --uid 10001 --gid bikecraft --create-home bikecraft \
    && mkdir /data && chown bikecraft:bikecraft /data
COPY LICENSE-MIT LICENSE-APACHE NOTICE docs/deploy/selfhost-sources.tsv docs/deploy/licenses.md docs/deploy/THIRD-PARTY-NOTICES.txt /usr/share/doc/bikecraft/
RUN --mount=from=builder,source=/dependencies,target=/dependencies \
    wheel=$(ls /dependencies/bikecraft-*.whl) \
    && pip install --no-cache-dir --no-index --find-links=/dependencies "${wheel}[step-ocp]" \
    && python -c "from bikecraft import native_runtime; import OCP; assert native_runtime.run('project.new', {})['document']"
USER bikecraft
WORKDIR /data
ENV PYTHONUNBUFFERED=1 BIKECRAFT_OUTPUT_DIR=/data BIKECRAFT_PASSWORD_FILE=/data/studio.password
EXPOSE 8769
HEALTHCHECK --interval=30s --timeout=15s --start-period=20s --retries=3 \
    CMD ["python", "-m", "bikecraft.selfhost", "--healthcheck"]
CMD ["python", "-m", "bikecraft.selfhost"]
