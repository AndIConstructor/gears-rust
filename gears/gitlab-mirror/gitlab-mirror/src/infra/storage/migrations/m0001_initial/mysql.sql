CREATE TABLE IF NOT EXISTS gitlab_mirror__connections (
    tenant_id BINARY(16) NOT NULL,
    id BINARY(16) NOT NULL,
    name VARCHAR(255) CHARACTER SET utf8mb4 COLLATE utf8mb4_bin NOT NULL,
    server_url VARCHAR(2048) NOT NULL,
    credential_key VARCHAR(255) NOT NULL,
    version BIGINT NOT NULL,
    state VARCHAR(32) NOT NULL,
    PRIMARY KEY (tenant_id, id),
    CONSTRAINT uq_gitlab_mirror__connections__name UNIQUE (tenant_id, name)
);
