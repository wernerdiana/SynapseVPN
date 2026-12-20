# SynapseVPN

Self-hosted Rust workspace implementing an encrypted TCP/TLS relay (`vpn_tunnel`) with PostgreSQL-backed session validation, traffic accounting, and node load tracking, plus an Axum control plane (`vpn_api`) and a Teloxide bot (`vpn_bot`).

Local SOCKS5 client on desktop/server only; no mobile app or WireGuard/VLESS compatibility.

## Workspace layout

| Crate | Role |
| --- | --- |
| `vpn_domain` | Domain types (`User`, `SubscriptionStatus`, `VpnNode`) |
| `vpn_infra` | `sqlx` PostgreSQL repositories |
| `vpn_config` | Config loading |
| `vpn_observability` | Structured JSON logging (`tracing`) |
| `vpn_api` | Axum HTTP API (`127.0.0.1:8080`) |
| `vpn_tunnel` | `ChaCha20-Poly1305` relay server & local SOCKS5 client (`rustls` optional) |
| `vpn_bot` | Telegram bot (`teloxide`) |

## Wire format

The client opens a framed AEAD stream (optionally inside TLS) and transmits a single header before proxying bytes:

    [user_id: 16 B UUID][target_len: 2 B BE][target_addr: UTF-8]

Before dialing the upstream socket, the server verifies in PostgreSQL that:

- `user_id` exists in `users`
- `subscription_status = Active`
- `now < expires_at`
- `traffic_used_bytes < traffic_limit_bytes`

If `NODE_ID` is set, `vpn_nodes.current_load` is incremented on accept and decremented on close. Once `copy_bidirectional` exits, `up + down` bytes are added to `users.traffic_used_bytes`.

## Running locally

Start PostgreSQL (listens on `127.0.0.1:5433`, db `synapse_vpn`):

    docker compose -f deploy/docker-compose.yml up -d

Copy `.env.example` to `.env` as needed.

Start the API:

    DATABASE_URL=postgres://postgres:postgres@127.0.0.1:5433/synapse_vpn \
    cargo run -p vpn_api

Start the tunnel server:

    DATABASE_URL=postgres://postgres:postgres@127.0.0.1:5433/synapse_vpn \
    NODE_ID=<node-uuid> \
    cargo run -p vpn_tunnel -- server 127.0.0.1:9443

With PEM TLS:

    cargo run -p vpn_tunnel -- server 0.0.0.0:9443 /path/to/fullchain.pem /path/to/privkey.pem

Start the SOCKS5 client:

    SYNAPSE_USER_ID=<user-uuid> \
    cargo run -p vpn_tunnel -- client 127.0.0.1:1080 127.0.0.1:9443

With TLS SNI:

    cargo run -p vpn_tunnel -- client 127.0.0.1:1080 <server-host>:9443 <sni-domain>

Smoke test and accounting check:

    curl --socks5-hostname 127.0.0.1:1080 https://ifconfig.me && echo ""

    docker exec -i synapse-postgres psql -U postgres -d synapse_vpn -c \
      "SELECT id, traffic_used_bytes, subscription_status FROM users; SELECT name, current_load FROM vpn_nodes;"

## Current constraints

- `secret_key` in `crates/vpn_tunnel/src/main.rs` is a static local-dev placeholder; move to env/per-node key management before any public deployment.
- `vpn_api` has no auth middleware enforced yet — keep it bound to `127.0.0.1`.
- Traffic counters flush on session close, not periodically mid-stream.
- `deploy/docker-compose.yml` only defines PostgreSQL; Rust services are not containerized yet.
- `transport/websocket.rs` is a standalone stub, not wired into the relay loop.
