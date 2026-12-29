CREATE TABLE IF NOT EXISTS gitlab_mirror__connections (
    tenant_id TEXT NOT NULL,
    id TEXT NOT NULL,
    name TEXT NOT NULL,
    server_url TEXT NOT NULL,
    credential_key TEXT NOT NULL,
    version INTEGER NOT NULL,
    state TEXT NOT NULL,
    PRIMARY KEY (tenant_id, id),
    CONSTRAINT uq_gitlab_mirror__connections__name UNIQUE (tenant_id, name)
);
