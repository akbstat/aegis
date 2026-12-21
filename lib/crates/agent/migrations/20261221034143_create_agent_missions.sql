-- 20261221034143_create_agent_missions.sql
--
-- The work the agent is set to do. One row is one agent mission: the
-- thing in a project that the agent has been asked to do.
--
--   * `agent_missions`
--       - `id`              the agent mission's id. A UUID, like every
--                          other table in this crate: the id is minted
--                          in the usecase, not by the database.
--       - `project_code`    the project the work belongs to. A bare
--                          value with no foreign key: the projects
--                          live in another crate, and every foreign
--                          key in this codebase points inside its own
--                          crate.
--       - `mission_kind`    the kind of work. Finer than the mission
--                          crate's kinds: writing a specification and
--                          writing the programs are two kinds of work,
--                          and the agent does one of them.
--       - `mission_code`    the agent mission's own code — the third of
--                          the three things that name it.
--       - `mission_summary` the agent's own account of what it did.
--                          NULL until the work is done and written
--                          down; the work has not happened yet while it
--                          is NULL.
--
-- The three columns that name the work — project, kind and code — are
-- unique together. An agent mission is identified by them, the way a
-- mission is.

CREATE TABLE agent_missions (
    id              UUID PRIMARY KEY,
    -- The project the work belongs to. No foreign key: the projects
    -- are another crate's tables, and the code is what the work is
    -- addressed by.
    project_code    TEXT NOT NULL,
    -- The kind of work. The check is belt-and-braces against an
    -- out-of-band insert; the Rust enum is the source of truth.
    mission_kind    TEXT NOT NULL,
    -- The agent mission's own code.
    mission_code    TEXT NOT NULL,
    -- The agent's own account of what it did. NULL while the work is
    -- still to be done; an empty summary is not a summary.
    mission_summary TEXT,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT agent_missions_project_code_nonempty
        CHECK (length(btrim(project_code)) > 0),
    CONSTRAINT agent_missions_mission_code_nonempty
        CHECK (length(btrim(mission_code)) > 0),
    CONSTRAINT agent_missions_kind_check
        CHECK (mission_kind IN (
            'crf',
            'sdtm_spec',
            'sdtm_programming',
            'adam_spec',
            'adam_programming',
            'tfl'
        )),
    CONSTRAINT agent_missions_summary_check
        CHECK (mission_summary IS NULL OR length(btrim(mission_summary)) > 0),
    -- The three things that name the work, and they name it together.
    CONSTRAINT agent_missions_natural_key
        UNIQUE (project_code, mission_kind, mission_code)
);

CREATE OR REPLACE FUNCTION agent_missions_set_updated_at()
RETURNS TRIGGER AS $$
BEGIN
    NEW.updated_at = NOW();
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER agent_missions_set_updated_at
    BEFORE UPDATE ON agent_missions
    FOR EACH ROW
    EXECUTE FUNCTION agent_missions_set_updated_at();
