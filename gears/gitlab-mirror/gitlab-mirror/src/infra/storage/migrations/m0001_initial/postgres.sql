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

CREATE TABLE IF NOT EXISTS gitlab_mirror__projects (
    tenant_id UUID NOT NULL,
    connection_id UUID NOT NULL,
    project_id BIGINT NOT NULL,
    path_with_namespace VARCHAR(1024),
    path_lower VARCHAR(1024),
    state VARCHAR(32) NOT NULL,
    gone_at TIMESTAMPTZ,
    visibility VARCHAR(32) NOT NULL,
    default_branch TEXT,
    data_json TEXT NOT NULL,
    extracted_at TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (tenant_id, connection_id, project_id),
    CONSTRAINT uq_gitlab_mirror__projects__path UNIQUE (tenant_id, connection_id, path_lower)
);

CREATE TABLE IF NOT EXISTS gitlab_mirror__issues (
    tenant_id UUID NOT NULL,
    connection_id UUID NOT NULL,
    project_id BIGINT NOT NULL,
    iid BIGINT NOT NULL,
    id BIGINT NOT NULL,
    state VARCHAR(32) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL,
    closed_at TIMESTAMPTZ,
    data_json TEXT NOT NULL,
    extracted_at TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (tenant_id, connection_id, project_id, iid),
    CONSTRAINT uq_gitlab_mirror__issues__id UNIQUE (tenant_id, connection_id, id)
);

CREATE TABLE IF NOT EXISTS gitlab_mirror__merge_requests (
    tenant_id UUID NOT NULL,
    connection_id UUID NOT NULL,
    project_id BIGINT NOT NULL,
    iid BIGINT NOT NULL,
    id BIGINT NOT NULL,
    state VARCHAR(32) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL,
    closed_at TIMESTAMPTZ,
    data_json TEXT NOT NULL,
    details_json TEXT,
    detailed_merge_status VARCHAR(64),
    extracted_at TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (tenant_id, connection_id, project_id, iid),
    CONSTRAINT uq_gitlab_mirror__merge_requests__id UNIQUE (tenant_id, connection_id, id)
);

CREATE TABLE IF NOT EXISTS gitlab_mirror__notes (
    tenant_id UUID NOT NULL,
    connection_id UUID NOT NULL,
    id BIGINT NOT NULL,
    project_id BIGINT NOT NULL,
    item_type VARCHAR(32) NOT NULL,
    item_iid BIGINT NOT NULL,
    discussion_id VARCHAR(64) NOT NULL,
    note_type VARCHAR(32),
    system BOOLEAN NOT NULL,
    author_id BIGINT,
    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL,
    data_json TEXT NOT NULL,
    extracted_at TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (tenant_id, connection_id, id)
);

CREATE INDEX IF NOT EXISTS idx_gitlab_mirror__notes__item
    ON gitlab_mirror__notes (tenant_id, connection_id, project_id, item_type, item_iid);
