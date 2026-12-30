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

CREATE TABLE IF NOT EXISTS gitlab_mirror__projects (
    tenant_id TEXT NOT NULL,
    connection_id TEXT NOT NULL,
    project_id INTEGER NOT NULL,
    path_with_namespace TEXT,
    path_lower TEXT,
    state TEXT NOT NULL,
    gone_at TEXT,
    visibility TEXT NOT NULL,
    default_branch TEXT,
    data_json TEXT NOT NULL,
    extracted_at TEXT NOT NULL,
    PRIMARY KEY (tenant_id, connection_id, project_id),
    CONSTRAINT uq_gitlab_mirror__projects__path UNIQUE (tenant_id, connection_id, path_lower)
);

CREATE TABLE IF NOT EXISTS gitlab_mirror__issues (
    tenant_id TEXT NOT NULL,
    connection_id TEXT NOT NULL,
    project_id INTEGER NOT NULL,
    iid INTEGER NOT NULL,
    id INTEGER NOT NULL,
    state TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    closed_at TEXT,
    data_json TEXT NOT NULL,
    extracted_at TEXT NOT NULL,
    PRIMARY KEY (tenant_id, connection_id, project_id, iid),
    CONSTRAINT uq_gitlab_mirror__issues__id UNIQUE (tenant_id, connection_id, id)
);

CREATE TABLE IF NOT EXISTS gitlab_mirror__merge_requests (
    tenant_id TEXT NOT NULL,
    connection_id TEXT NOT NULL,
    project_id INTEGER NOT NULL,
    iid INTEGER NOT NULL,
    id INTEGER NOT NULL,
    state TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    closed_at TEXT,
    data_json TEXT NOT NULL,
    details_json TEXT,
    detailed_merge_status TEXT,
    extracted_at TEXT NOT NULL,
    PRIMARY KEY (tenant_id, connection_id, project_id, iid),
    CONSTRAINT uq_gitlab_mirror__merge_requests__id UNIQUE (tenant_id, connection_id, id)
);

CREATE TABLE IF NOT EXISTS gitlab_mirror__notes (
    tenant_id TEXT NOT NULL,
    connection_id TEXT NOT NULL,
    id INTEGER NOT NULL,
    project_id INTEGER NOT NULL,
    item_type TEXT NOT NULL,
    item_iid INTEGER NOT NULL,
    discussion_id TEXT NOT NULL,
    note_type TEXT,
    system BOOLEAN NOT NULL,
    author_id INTEGER,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    data_json TEXT NOT NULL,
    extracted_at TEXT NOT NULL,
    PRIMARY KEY (tenant_id, connection_id, id)
);

CREATE INDEX IF NOT EXISTS idx_gitlab_mirror__notes__item
    ON gitlab_mirror__notes (tenant_id, connection_id, project_id, item_type, item_iid);
