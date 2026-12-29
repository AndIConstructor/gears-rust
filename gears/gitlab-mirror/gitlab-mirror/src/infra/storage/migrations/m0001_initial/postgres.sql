CREATE TABLE IF NOT EXISTS gitlab_mirror__connections (
    tenant_id UUID NOT NULL,
    id UUID NOT NULL,
    name VARCHAR(255) NOT NULL,
    server_url VARCHAR(2048) NOT NULL,
    credential_key VARCHAR(255) NOT NULL,
    version BIGINT NOT NULL,
    state VARCHAR(32) NOT NULL,
    PRIMARY KEY (tenant_id, id),
    CONSTRAINT uq_gitlab_mirror__connections__name UNIQUE (tenant_id, name)
);
