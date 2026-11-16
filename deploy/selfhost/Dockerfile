# Build locally: docker compose -f deploy/selfhost/compose.yaml build
FROM rust:1.93-slim-bookworm AS builder
ARG CARGO_BUILD_JOBS=2
ENV CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS}
RUN apt-get update && apt-get install -y --no-install-recommends python3 python3-venv ca-certificates \
    && rm -rf /var/lib/apt/lists/*
RUN python3 -m venv /opt/buildenv
ENV PATH="/opt/buildenv/bin:${PATH}"
RUN pip install --no-cache-dir hatchling==1.27.0 \
    && rustup target add wasm32-unknown-unknown \
    && cargo install wasm-bindgen-cli --version 0.2.106 --locked
WORKDIR /source
COPY Cargo.toml Cargo.lock pyproject.toml hatch_build.py ./
COPY crates/ crates/
COPY src/bikecraft/ src/bikecraft/
COPY scripts/build_wasm.py scripts/build_macos_wheel.py scripts/build_linux_arm64_wheel.py scripts/build_selfhost_wheel.py scripts/
RUN python scripts/build_selfhost_wheel.py --out-dir /wheels \
    && pip download --only-binary=:all: --dest /dependencies /wheels/bikecraft-*.whl 'cadquery-ocp-novtk==8.0.1.1.0'

FROM python:3.11-slim-bookworm AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends libgl1 libglu1-mesa libgomp1 \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --gid 10001 bikecraft && useradd --uid 10001 --gid bikecraft --create-home bikecraft \
    && mkdir /data && chown bikecraft:bikecraft /data
COPY --from=builder /wheels /wheels
COPY --from=builder /dependencies /dependencies
RUN pip install --no-cache-dir --no-index --find-links=/dependencies /wheels/bikecraft-*.whl 'cadquery-ocp-novtk==8.0.1.1.0' \
    && rm -rf /wheels /dependencies \
    && python -c "from bikecraft import native_runtime; import OCP; assert native_runtime.run('project.new', {})['document']"
USER bikecraft
WORKDIR /data
ENV PYTHONUNBUFFERED=1 BIKECRAFT_OUTPUT_DIR=/data BIKECRAFT_PASSWORD_FILE=/data/studio.password
EXPOSE 8769
HEALTHCHECK --interval=30s --timeout=15s --start-period=20s --retries=3 \
    CMD ["python", "-m", "bikecraft.selfhost", "--healthcheck"]
CMD ["python", "-m", "bikecraft.selfhost"]
