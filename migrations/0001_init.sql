CREATE TABLE IF NOT EXISTS users (
    id UUID PRIMARY KEY,
    telegram_id BIGINT NOT NULL UNIQUE,
    subscription_status TEXT NOT NULL CHECK (subscription_status IN ('active', 'expired', 'banned')),
    expires_at TIMESTAMPTZ NOT NULL,
    traffic_limit_bytes BIGINT NOT NULL CHECK (traffic_limit_bytes >= 0),
    traffic_used_bytes BIGINT NOT NULL DEFAULT 0 CHECK (traffic_used_bytes >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_users_telegram_id ON users (telegram_id);

CREATE TABLE IF NOT EXISTS vpn_nodes (
    id UUID PRIMARY KEY,
    name TEXT NOT NULL,
    country_code TEXT NOT NULL,
    ip_address TEXT NOT NULL,
    port INTEGER NOT NULL CHECK (port > 0 AND port <= 65535),
    capacity INTEGER NOT NULL CHECK (capacity > 0),
    current_load INTEGER NOT NULL DEFAULT 0 CHECK (current_load >= 0),
    status TEXT NOT NULL CHECK (status IN ('online', 'offline', 'maintenance'))
);

CREATE INDEX IF NOT EXISTS idx_vpn_nodes_status ON vpn_nodes (status);
