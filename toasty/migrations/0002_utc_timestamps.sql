-- The migration command performs and verifies the checked UTC conversion
-- before applying this tracking entry. Creating the driver's tracking table
-- here is a no-op because migration application initializes it first.
CREATE TABLE IF NOT EXISTS __toasty_migrations (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    applied_at TEXT NOT NULL
)
