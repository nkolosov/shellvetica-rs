# Build the native CLI and browser WebAssembly package from the same source revision.
FROM rust:1-bookworm AS build
WORKDIR /src

RUN rustup target add wasm32-unknown-unknown \
    && cargo install wasm-pack --locked

COPY . .
RUN cargo build --release --bin shellvetica
RUN wasm-pack build --target web --out-dir web/pkg -- --features wasm

# Optional test image. Mount the original font at /fonts/Shellvetica.ttf.
FROM build AS test
RUN apt-get update \
    && apt-get install -y --no-install-recommends libharfbuzz-bin \
    && rm -rf /var/lib/apt/lists/*
ENV SHELLVETICA_FONT=/fonts/Shellvetica.ttf
CMD ["cargo", "test", "--all-targets"]

# Small runtime image: CLI + generated browser/WASM application.
FROM python:3.12-slim-bookworm AS runtime
WORKDIR /app

COPY --from=build /src/target/release/shellvetica /usr/local/bin/shellvetica
COPY --from=build /src/web /app/web

EXPOSE 8000
ENTRYPOINT ["/usr/local/bin/shellvetica"]
CMD ["--help"]
