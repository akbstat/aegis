-- 20261201052142_create_agent_schema.sql
--
-- Initial schema for the agent context: the conversation tree and the
-- application's LLM credentials. Applied by the database migration
-- toolchain (sqlx migrate run / refinery / etc.) before the `agent`
-- crate can be used against PostgreSQL.
--
-- Layout:
--   * `agent_credentials`   - the LLM services the application can call. One
--                              credential serves exactly one model, and at
--                              most one credential is active at a time.
--   * `agent_conversations` - one owned thread of turns. `owner_code` is the
--                              owner's user code; there is deliberately no
--                              foreign key to `users`, because that table is
--                              owned by another crate.
--   * `agent_turns`         - the nodes of the conversation tree. A turn's
--                              `parent_turn_id` is its parent in the tree;
--                              only the system turn has none.
--   * `agent_parts`         - the ordered components of a turn.
--   * `agent_summaries`     - the agent's account of the turns below a
--                              point on a branch, keyed by the turn it covers
--                              through.
--
-- Ids are UUIDs rather than the surrogate integers the other crates
-- use: the client owns the id of the message it renders optimistically
-- and passes it down, so the rendered message and the persisted turn
-- are one row.

CREATE TABLE agent_credentials (
    id              UUID PRIMARY KEY,
    name            TEXT NOT NULL,
    base_url        TEXT NOT NULL,
    -- The API key, stored as plain text on purpose. The repository has
    -- no key-management story yet, so encrypting it would mean
    -- inventing one; see the ADR on LLM credential storage.
    api_key         TEXT NOT NULL,
    model_id        TEXT NOT NULL,
    -- Tokens the model holds at once. NULL when the window has not
    -- been measured; the application then assumes a conservative one
    -- rather than none.
    context_window  INT,
    -- Whether the application is using this credential. The partial
    -- unique index below makes "at most one active" a fact of the
    -- data rather than a hope.
    is_active       BOOLEAN NOT NULL DEFAULT FALSE,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT agent_credentials_name_unique UNIQUE (name)
);

-- At most one credential can be active. The predicate makes the
-- uniqueness apply only to the active rows, so the table as a whole
-- holds many credentials but only one of them at a time.
CREATE UNIQUE INDEX agent_credentials_one_active_idx
    ON agent_credentials ((TRUE))
    WHERE is_active;

CREATE TABLE agent_conversations (
    id                   UUID PRIMARY KEY,
    -- The code of the user who owns the conversation. No foreign key:
    -- the `users` table belongs to another crate, and the owner always
    -- comes from the authenticated principal rather than a request.
    owner_code           TEXT NOT NULL,
    title                TEXT NOT NULL DEFAULT 'New conversation',
    -- The leaf of the active branch. Added as a foreign key after
    -- `agent_turns` exists, because it points into it.
    current_leaf_turn_id UUID,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at           TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE agent_turns (
    id              UUID PRIMARY KEY,
    conversation_id UUID NOT NULL REFERENCES agent_conversations(id) ON DELETE CASCADE,
    -- The parent turn in the tree. Only the system turn has none.
    -- Deliberately without ON DELETE CASCADE: deleting a turn that has
    -- children is refused rather than silently orphaning the branch.
    parent_turn_id  UUID REFERENCES agent_turns(id),
    role            TEXT NOT NULL CHECK (role IN ('user', 'agent', 'system')),
    -- A snapshot of the model that produced this turn, taken when the
    -- turn was made. NULL when no credential was active at that
    -- moment.
    model_id        TEXT,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE agent_parts (
    id        UUID PRIMARY KEY,
    turn_id   UUID NOT NULL REFERENCES agent_turns(id) ON DELETE CASCADE,
    ordinal   INT  NOT NULL,
    kind      TEXT NOT NULL CHECK (kind IN ('text','reasoning','tool_call','tool_result','error')),
    -- Prose kinds carry text; structured kinds carry data. The check
    -- makes "exactly one of the two" a fact of the data.
    text      TEXT,
    data      JSONB,
    CONSTRAINT agent_parts_turn_ordinal_unique UNIQUE (turn_id, ordinal),
    CONSTRAINT agent_parts_text_or_data_check CHECK (
        (kind IN ('text', 'reasoning') AND text IS NOT NULL AND data IS NULL)
        OR
        (kind IN ('tool_call', 'tool_result', 'error') AND data IS NOT NULL AND text IS NULL)
    )
);

CREATE TABLE agent_summaries (
    id              UUID PRIMARY KEY,
    conversation_id UUID NOT NULL REFERENCES agent_conversations(id) ON DELETE CASCADE,
    -- The turn the summary covers through. A summary covers a prefix
    -- of a branch, and a prefix is named by its last turn.
    upto_turn_id    UUID NOT NULL REFERENCES agent_turns(id) ON DELETE CASCADE,
    text            TEXT NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT agent_summaries_conversation_cut_unique UNIQUE (conversation_id, upto_turn_id)
);

ALTER TABLE agent_conversations
    ADD CONSTRAINT agent_conversations_current_leaf_fk
    FOREIGN KEY (current_leaf_turn_id) REFERENCES agent_turns(id);

CREATE INDEX agent_conversations_owner_idx    ON agent_conversations (owner_code, updated_at DESC);
CREATE INDEX agent_turns_conversation_idx     ON agent_turns (conversation_id);
CREATE INDEX agent_turns_parent_idx           ON agent_turns (parent_turn_id);
CREATE INDEX agent_parts_turn_idx             ON agent_parts (turn_id, ordinal);
CREATE INDEX agent_summaries_conversation_idx ON agent_summaries (conversation_id);

-- Auto-update `updated_at` on every row modification. The trigger
-- fires for every UPDATE; it does NOT fire on plain INSERTs (the
-- column's DEFAULT handles that) and it does NOT block the calling
-- UPDATE because the `updated_at = NEW.updated_at` assignment is the
-- trigger's only side effect before the row is written.
CREATE OR REPLACE FUNCTION agent_credentials_set_updated_at()
RETURNS TRIGGER AS $$
BEGIN
    NEW.updated_at = NOW();
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER agent_credentials_set_updated_at
    BEFORE UPDATE ON agent_credentials
    FOR EACH ROW
    EXECUTE FUNCTION agent_credentials_set_updated_at();

CREATE OR REPLACE FUNCTION agent_conversations_set_updated_at()
RETURNS TRIGGER AS $$
BEGIN
    NEW.updated_at = NOW();
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

CREATE TRIGGER agent_conversations_set_updated_at
    BEFORE UPDATE ON agent_conversations
    FOR EACH ROW
    EXECUTE FUNCTION agent_conversations_set_updated_at();
