CREATE TABLE __diesel_schema_migrations (
    version VARCHAR(50) PRIMARY KEY NOT NULL,
    run_on TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP
);
INSERT INTO __diesel_schema_migrations (version) VALUES
    ('20210117064536'), ('20210618062942');

CREATE TABLE users (id INTEGER PRIMARY KEY NOT NULL, preferred_name TEXT NOT NULL);
CREATE TABLE github_user_records (
    id BIGINT PRIMARY KEY NOT NULL,
    user_id INTEGER NOT NULL,
    login TEXT NOT NULL,
    avatar_url TEXT NOT NULL,
    html_url TEXT NOT NULL
);
CREATE TABLE permissions (id INTEGER PRIMARY KEY NOT NULL, user_id INTEGER NOT NULL, name TEXT NOT NULL);
CREATE TABLE snippets (
    id INTEGER PRIMARY KEY NOT NULL,
    creator_id INTEGER NOT NULL,
    taxonomy TEXT NOT NULL,
    hidden BOOLEAN NOT NULL DEFAULT false,
    title TEXT NOT NULL,
    icon TEXT NOT NULL,
    shared_by TEXT NOT NULL,
    shared_on TIMESTAMP NOT NULL,
    summary TEXT NOT NULL,
    description TEXT NOT NULL,
    href TEXT NOT NULL,
    created_at TIMESTAMP NOT NULL,
    updated_at TIMESTAMP NOT NULL
);

INSERT INTO users VALUES (7, 'Legacy user');
INSERT INTO github_user_records VALUES (99, 7, 'legacy-login', 'avatar', 'profile');
INSERT INTO permissions VALUES (3, 7, 'admin');
INSERT INTO snippets (
    id, creator_id, taxonomy, hidden, title, icon, shared_by,
    shared_on, summary, description, href, created_at, updated_at
) VALUES (
    11, 7, 'articles', 0, 'First', 'icon', 'author',
    '2021-01-23 19:16:57.425853338',
    'summary', 'description', 'https://example.com/first',
    '2020-04-15 00:00:00', '2021-01-23 19:16:57.425853338'
);
INSERT INTO snippets (
    id, creator_id, taxonomy, hidden, title, icon, shared_by,
    shared_on, summary, description, href, created_at, updated_at
) VALUES (
    12, 7, 'articles', 1, 'Second', 'icon', 'author',
    '2021-01-23 20:16:57.425853338',
    'summary', 'description', 'https://example.com/second',
    '2021-01-23 19:16:57.425853338', '2021-01-23 20:16:57.425853338'
);
