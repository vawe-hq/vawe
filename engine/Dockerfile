# CPU-only vawe-engine for Linux machines without a GPU. No wgpu, no vello GPU renderer.
# Build: docker build -t vawe-engine-cpu .
# Run:   docker run --rm -v "$PWD/out:/out" vawe-engine-cpu /out/test.png
FROM rust:1.99-slim-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates crates
ARG BUILD_ARGS="-p ve-comp --features cpu --example render_png"
RUN cargo build --release --locked -j 2 ${BUILD_ARGS}

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ffmpeg \
    && rm -rf /var/lib/apt/lists/*
COPY --from=build /src/target/release/examples/render_png /usr/local/bin/render_png
ENTRYPOINT ["render_png"]
CMD ["/out/test.png"]
