# Live-DB tests read a separate database URL

Every live-database test in this repository reads `AEGIS_TEST_DATABASE_URL`
and never `AEGIS_DATABASE_URL`, which is the variable the server binds at
runtime. Each test applies its crate's migrations and then drops the live
table and the `_sqlx_migrations` bookkeeping table before it runs, so each
run starts clean. The URL must point at a disposable database, and the
tests are destructive against whatever they are pointed at.

That separation exists because of an accident. PR #117 records that the
server's own `integration_auth.rs` read `AEGIS_DATABASE_URL` — the same
variable the server binds at runtime — and then dropped the `auth` and
`user` tables plus `_sqlx_migrations` before it ran. A live test run
against a shared or staging environment could therefore wipe the
production database's schema. PR #117 split the variables and commit
`e743a2d4` unified every crate's live tests on the same one.

The destructive behaviour was kept deliberately, and it is easy to mistake
for an oversight: the drop is not a cleanup step that would be safe to
remove, it is what makes a run independent of the last one. A reader who
sees a test dropping tables has to know that the database it points at is
disposable, and that knowledge is not in the test files.
