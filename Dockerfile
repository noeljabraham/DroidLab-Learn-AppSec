FROM rust:1.85-slim AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
RUN cargo build --release --bin droidlab-server

FROM debian:bookworm-slim
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/droidlab-server /usr/local/bin/droidlab-server
COPY apps/web/public/labs.json apps/web/public/labs.json
COPY apps/server/index.html apps/server/index.html
COPY labs ./labs
COPY challenges ./challenges
COPY curriculum ./curriculum
ENV DROIDLAB_ROOT=/app
ENV BIND_ADDR=0.0.0.0:8787
EXPOSE 8787
CMD ["droidlab-server"]
