# SynapseVPN

Self-hosted Rust workspace implementing an encrypted TCP/TLS relay (`vpn_tunnel`) with PostgreSQL-backed session validation, real-time traffic accounting, and node load tracking, alongside an authenticated Axum control plane (`vpn_api`) and a Teloxide bot (`vpn_bot`).

## Features

- **Encrypted Tunnel (`vpn_tunnel`)**: Framed `ChaCha20-Poly1305` AEAD relay with optional `rustls` TLS wrapping and a local SOCKS5 client.
- **Session & Quota Enforcement**: Validates user existence, active subscription status, expiration timestamp, and traffic limits against PostgreSQL before dialing upstream. Flushes traffic every 10 seconds and terminates sessions mid-stream once the quota is reached.
- **Authenticated Control Plane (`vpn_api`)**: Axum HTTP API protecting management routes (`/users`, `/nodes`) with `Bearer` token authentication (`API_KEY`), defaulting to `127.0.0.1:8080` with an open `/health` endpoint.
- **Secret Management**: All runtime credentials (`SYNAPSE_SECRET_KEY`, `API_KEY`, `DATABASE_URL`, `TELOXIDE_TOKEN`) are injected via environment variables.
- **Containerized Stack**: Multi-stage `Dockerfile` and `deploy/docker-compose.yml` running PostgreSQL (with health checks), `vpn_api`, and `vpn_tunnel`.

## Workspace Layout

| Crate | Role |
| --- | --- |
| `vpn_domain` | Domain types (`User`, `SubscriptionStatus`, `VpnNode`) |
| `vpn_infra` | `sqlx` PostgreSQL repositories |
| `vpn_config` | Configuration loading |
| `vpn_observability` | Structured JSON logging (`tracing`) |
| `vpn_api` | Axum HTTP control plane |
| `vpn_tunnel` | `ChaCha20-Poly1305` relay server & local SOCKS5 client (`rustls` optional) |
| `vpn_bot` | Telegram bot (`teloxide`) |

## Wire Format

The client opens a framed AEAD stream (optionally wrapped in TLS) and transmits a single header before proxying bytes:

    [user_id: 16 B UUID][target_len: 2 B BE][target_addr: UTF-8]

If `NODE_ID` is configured, `vpn_nodes.current_load` is incremented on accept and decremented on close.

## Quick Start (Docker Compose)

Copy `.env.example` to `.env` and fill in `SYNAPSE_SECRET_KEY` and `API_KEY`, then start the full stack:

    docker compose -f deploy/docker-compose.yml --env-file .env up -d --build

- `postgres` listens on `127.0.0.1:5433`
- `vpn_api` listens on `127.0.0.1:8080`
- `vpn_tunnel` listens on `0.0.0.0:9443`

## Local Development

Start PostgreSQL only:

    docker compose -f deploy/docker-compose.yml up -d postgres

Run `vpn_api`:

    DATABASE_URL=postgres://postgres:postgres@127.0.0.1:5433/synapse_vpn \
    API_KEY=<your-api-key> \
    cargo run -p vpn_api

Run `vpn_tunnel` server:

    DATABASE_URL=postgres://postgres:postgres@127.0.0.1:5433/synapse_vpn \
    SYNAPSE_SECRET_KEY=<your-shared-secret> \
    NODE_ID=<node-uuid> \
    cargo run -p vpn_tunnel -- server 127.0.0.1:9443

With PEM TLS:

    SYNAPSE_SECRET_KEY=<your-shared-secret> \
    DATABASE_URL=postgres://postgres:postgres@127.0.0.1:5433/synapse_vpn \
    cargo run -p vpn_tunnel -- server 0.0.0.0:9443 /path/to/fullchain.pem /path/to/privkey.pem

Run the SOCKS5 client:

    SYNAPSE_SECRET_KEY=<your-shared-secret> \
    SYNAPSE_USER_ID=<user-uuid> \
    cargo run -p vpn_tunnel -- client 127.0.0.1:1080 127.0.0.1:9443

With TLS SNI:

    SYNAPSE_SECRET_KEY=<your-shared-secret> \
    SYNAPSE_USER_ID=<user-uuid> \
    cargo run -p vpn_tunnel -- client 127.0.0.1:1080 <server-host>:9443 <sni-domain>

## Verification

Check API authentication:

    curl http://127.0.0.1:8080/health
    curl -H "Authorization: Bearer <your-api-key>" http://127.0.0.1:8080/nodes

Smoke test through the SOCKS5 proxy:

    curl --socks5-hostname 127.0.0.1:1080 https://ifconfig.me && echo ""

Inspect accounting in PostgreSQL:

    docker exec -i synapse-postgres psql -U postgres -d synapse_vpn -c \
      "SELECT id, traffic_used_bytes, subscription_status FROM users; SELECT name, current_load FROM vpn_nodes;"
