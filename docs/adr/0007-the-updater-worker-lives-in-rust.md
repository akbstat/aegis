# The updater's polling worker lives in Rust

The auto-update check and download run in a Rust worker inside the Tauri
shell, not in the TypeScript frontend. The frontend subscribes to an
`aegis:update-status` event and invalidates its query when the worker
reports a change.

The reason is that `main.tsx` is the entry point for the main window *and*
for every `project:<code>` workspace window. A frontend-owned timer would
therefore check for an update and download once per open window, with each
window racing the others over the same cache and the same installer. Moving
the worker into Rust puts the timer in one process, where it runs once.

Two related choices follow from the same concern. The update policy holds
no `AppHandle`, so the whole state machine is unit-testable with no Tauri
runtime and no network — a fake source, release and notifier stand in.
And `requireSignedVersion` stays `false` for now, deliberately: the Tauri
CLI in this repository is 2.11.4, and the setting is left as it is until
the release pipeline is ready for it.
