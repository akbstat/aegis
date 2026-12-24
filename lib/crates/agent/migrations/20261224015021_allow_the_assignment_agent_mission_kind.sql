-- 20261224015021_allow_the_assignment_agent_mission_kind.sql
--
-- The assignment is the seventh kind of work an agent mission covers:
-- the work of changing who is on a mission. It joins the six families
-- of work in the same set, because it is the same kind of thing — the
-- work the agent is set to do — and it is stored, named and owned on
-- exactly the same terms.
--
-- The check constraint is written again here rather than edited into
-- the migration that created the table. The migration tool checksums
-- every applied migration and refuses one whose checksum has changed,
-- so a table that was created before this one has to be altered rather
-- than rewritten. The constraint the database enforces after this
-- migration is the one below; the rows already in the table carry kinds
-- it still allows, so re-adding it accepts all of them.

ALTER TABLE agent_missions
    DROP CONSTRAINT agent_missions_kind_check;

ALTER TABLE agent_missions
    ADD CONSTRAINT agent_missions_kind_check
    CHECK (mission_kind IN (
        'crf',
        'sdtm_spec',
        'sdtm_programming',
        'adam_spec',
        'adam_programming',
        'tfl',
        'assignment'
    ));
