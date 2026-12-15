-- 20261214084750_create_registered_tools.sql
--
-- The tool register: the record of the tools the client apps offer.
-- Applied by the database migration toolchain (sqlx migrate run /
-- refinery / etc.) before the `agent` crate can be used against
-- PostgreSQL.
--
-- Layout:
--   * `agent_registered_tools` - one recorded tool: the code the model
--                                calls it by, the description the model
--                                reads, and the client app that owns it.

CREATE TABLE agent_registered_tools (
    -- The code the model calls the tool by. It is the registered tool's
    -- only identity: no other identifier names it, and it does not
    -- change.
    code        TEXT PRIMARY KEY,
    -- The description the model reads to decide whether to call the
    -- tool. The client app that owns the tool is its producer, so the
    -- register is where the description is kept: the client app that
    -- can change the tool is the one that writes it here.
    description TEXT NOT NULL,
    -- The client app that offers the tool. The application holds no
    -- catalogue of the client apps themselves: this is the name of one.
    client      TEXT NOT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Auto-update `updated_at` on every row modification. The trigger
-- fires for every UPDATE; it does NOT fire on plain INSERTs (the
-- column's DEFAULT handles that) and it does NOT block the calling
-- UPDATE because the `updated_at = NEW.updated_at` assignment is the
-- trigger's only side effect before the row is written.
CREATE OR REPLACE FUNCTION agent_registered_tools_set_updated_at()
RETURNS TRIGGER AS $$
BEGIN
    NEW.updated_at = NOW();
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER agent_registered_tools_set_updated_at
    BEFORE UPDATE ON agent_registered_tools
    FOR EACH ROW
    EXECUTE FUNCTION agent_registered_tools_set_updated_at();
