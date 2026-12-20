FROM rust:1-bookworm AS builder
WORKDIR /app
COPY . .
RUN cargo build --release -p vpn_api -p vpn_tunnel

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
COPY --from=builder /app/target/release/vpn_api /usr/local/bin/vpn_api
COPY --from=builder /app/target/release/vpn_tunnel /usr/local/bin/vpn_tunnel
