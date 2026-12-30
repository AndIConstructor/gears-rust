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

CREATE TABLE IF NOT EXISTS gitlab_mirror__projects (
    tenant_id BINARY(16) NOT NULL,
    connection_id BINARY(16) NOT NULL,
    project_id BIGINT NOT NULL,
    path_with_namespace VARCHAR(1024),
    path_lower VARCHAR(1024) CHARACTER SET ascii COLLATE ascii_bin,
    state VARCHAR(32) NOT NULL,
    gone_at DATETIME(6),
    visibility VARCHAR(32) NOT NULL,
    default_branch TEXT,
    data_json LONGTEXT NOT NULL,
    extracted_at DATETIME(6) NOT NULL,
    PRIMARY KEY (tenant_id, connection_id, project_id),
    CONSTRAINT uq_gitlab_mirror__projects__path UNIQUE (tenant_id, connection_id, path_lower)
);

CREATE TABLE IF NOT EXISTS gitlab_mirror__issues (
    tenant_id BINARY(16) NOT NULL,
    connection_id BINARY(16) NOT NULL,
    project_id BIGINT NOT NULL,
    iid BIGINT NOT NULL,
    id BIGINT NOT NULL,
    state VARCHAR(32) NOT NULL,
    created_at DATETIME(6) NOT NULL,
    updated_at DATETIME(6) NOT NULL,
    closed_at DATETIME(6),
    data_json LONGTEXT NOT NULL,
    extracted_at DATETIME(6) NOT NULL,
    PRIMARY KEY (tenant_id, connection_id, project_id, iid),
    CONSTRAINT uq_gitlab_mirror__issues__id UNIQUE (tenant_id, connection_id, id)
);

CREATE TABLE IF NOT EXISTS gitlab_mirror__merge_requests (
    tenant_id BINARY(16) NOT NULL,
    connection_id BINARY(16) NOT NULL,
    project_id BIGINT NOT NULL,
    iid BIGINT NOT NULL,
    id BIGINT NOT NULL,
    state VARCHAR(32) NOT NULL,
    created_at DATETIME(6) NOT NULL,
    updated_at DATETIME(6) NOT NULL,
    closed_at DATETIME(6),
    data_json LONGTEXT NOT NULL,
    details_json LONGTEXT,
    detailed_merge_status VARCHAR(64),
    extracted_at DATETIME(6) NOT NULL,
    PRIMARY KEY (tenant_id, connection_id, project_id, iid),
    CONSTRAINT uq_gitlab_mirror__merge_requests__id UNIQUE (tenant_id, connection_id, id)
);

CREATE TABLE IF NOT EXISTS gitlab_mirror__notes (
    tenant_id BINARY(16) NOT NULL,
    connection_id BINARY(16) NOT NULL,
    id BIGINT NOT NULL,
    project_id BIGINT NOT NULL,
    item_type VARCHAR(32) NOT NULL,
    item_iid BIGINT NOT NULL,
    discussion_id VARCHAR(64) NOT NULL,
    note_type VARCHAR(32),
    `system` BOOLEAN NOT NULL,
    author_id BIGINT,
    created_at DATETIME(6) NOT NULL,
    updated_at DATETIME(6) NOT NULL,
    data_json LONGTEXT NOT NULL,
    extracted_at DATETIME(6) NOT NULL,
    PRIMARY KEY (tenant_id, connection_id, id),
    KEY idx_gitlab_mirror__notes__item (tenant_id, connection_id, project_id, item_type, item_iid)
);
