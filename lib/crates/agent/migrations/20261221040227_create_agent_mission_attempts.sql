-- 20261221040227_create_agent_mission_attempts.sql
--
-- One attempt at an agent mission. An attempt is the record of work
-- actually done: who did it, under which custom agent, and in which
-- conversation.
--
--   * `agent_mission_attempts`
--       - `id`                the attempt's id. A UUID, like every
--                            other table in this crate.
--       - `agent_mission_id`  the work being attempted. A foreign key
--                            into this crate's own table: deleting an
--                            agent mission deletes its attempts.
--       - `owner`             who owns the attempt — the code of the
--                            user who is doing the work, or the
--                            literal `system` when the work is the
--                            application's own. The literal is
--                            reserved: no user's code may be
--                            `system`.
--       - `custom_agent_code` the custom agent the work ran under. A
--                            foreign key into this crate's own table;
--                            a custom agent is keyed by its code.
--                            Deleting the custom agent deletes the
--                            attempts that ran under it — an attempt
--                            names the agent it ran under, and without
--                            the agent the attempt says nothing.
--       - `conversation_id`   the conversation the work happened in.
--                            A foreign key into this crate's own
--                            table. This is the link the mission
--                            crate could not have: the conversation
--                            belongs to another crate there, and here
--                            it does not. Deleting the conversation
--                            deletes the attempts made in it.
--
-- One owner holds one attempt on one agent mission: the pair is
-- unique. An owner that tries the same work again has to finish the
-- attempt it already holds, or remove it.

CREATE TABLE agent_mission_attempts (
    id                UUID PRIMARY KEY,
    -- The work being attempted. The attempt goes when the work goes.
    agent_mission_id  UUID NOT NULL REFERENCES agent_missions(id) ON DELETE CASCADE,
    -- Who owns the attempt: a user's code, or `system` for the work
    -- the application does on its own.
    owner             TEXT NOT NULL,
    -- The custom agent the work ran under.
    custom_agent_code TEXT NOT NULL REFERENCES agent_custom_agents(code) ON DELETE CASCADE,
    -- The conversation the work happened in.
    conversation_id   UUID NOT NULL REFERENCES agent_conversations(id) ON DELETE CASCADE,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at        TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT agent_mission_attempts_owner_nonempty
        CHECK (length(btrim(owner)) > 0),
    CONSTRAINT agent_mission_attempts_custom_agent_code_nonempty
        CHECK (length(btrim(custom_agent_code)) > 0),
    -- One owner, one attempt, one agent mission.
    CONSTRAINT agent_mission_attempts_owner_mission_unique
        UNIQUE (agent_mission_id, owner)
);

CREATE INDEX agent_mission_attempts_by_mission
    ON agent_mission_attempts (agent_mission_id);

CREATE OR REPLACE FUNCTION agent_mission_attempts_set_updated_at()
RETURNS TRIGGER AS $$
BEGIN
    NEW.updated_at = NOW();
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER agent_mission_attempts_set_updated_at
    BEFORE UPDATE ON agent_mission_attempts
    FOR EACH ROW
    EXECUTE FUNCTION agent_mission_attempts_set_updated_at();
