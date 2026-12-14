-- 20261214063941_create_custom_agents.sql
--
-- The custom agent registry: the named, reusable configurations an
-- agent can be initialised from. Applied by the database migration
-- toolchain (sqlx migrate run / refinery / etc.) before the `agent`
-- crate can be used against PostgreSQL.
--
-- Layout:
--   * `agent_custom_agents` - one named configuration of the agent: a
--                              preamble, and the names of the tools it
--                              may call. The code is the primary key:
--                              the custom agent has no other identity,
--                              and it does not change.

CREATE TABLE agent_custom_agents (
    -- The code that names the custom agent. It is the custom agent's
    -- only identity: no other identifier names it.
    code        TEXT PRIMARY KEY,
    description TEXT NOT NULL,
    -- The instructions an agent is started from.
    preamble    TEXT NOT NULL,
    -- The names of the tools this custom agent may call. An empty
    -- list is a custom agent that names no tools, not a missing one.
    -- The names are names and nothing more: a tool's description and
    -- argument schema belong to the desktop, where the tool's body
    -- lives, and are not copied here.
    tools       TEXT[] NOT NULL DEFAULT '{}',
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Auto-update `updated_at` on every row modification. The trigger
-- fires for every UPDATE; it does NOT fire on plain INSERTs (the
-- column's DEFAULT handles that) and it does NOT block the calling
-- UPDATE because the `updated_at = NEW.updated_at` assignment is the
-- trigger's only side effect before the row is written.
CREATE OR REPLACE FUNCTION agent_custom_agents_set_updated_at()
RETURNS TRIGGER AS $$
BEGIN
    NEW.updated_at = NOW();
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER agent_custom_agents_set_updated_at
    BEFORE UPDATE ON agent_custom_agents
    FOR EACH ROW
    EXECUTE FUNCTION agent_custom_agents_set_updated_at();
