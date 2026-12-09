CREATE INDEX IF NOT EXISTS index_github_user_records_by_user_id ON github_user_records (user_id)
-- #[toasty::breakpoint]
CREATE INDEX IF NOT EXISTS index_github_user_records_by_login ON github_user_records (login)
-- #[toasty::breakpoint]
CREATE UNIQUE INDEX IF NOT EXISTS index_permissions_by_user_id_and_name ON permissions (user_id, name)
-- #[toasty::breakpoint]
CREATE INDEX IF NOT EXISTS index_permissions_by_user_id ON permissions (user_id)
-- #[toasty::breakpoint]
CREATE INDEX IF NOT EXISTS index_permissions_by_name ON permissions (name)
-- #[toasty::breakpoint]
CREATE INDEX IF NOT EXISTS index_snippets_by_taxonomy_and_shared_on ON snippets (taxonomy, shared_on)
