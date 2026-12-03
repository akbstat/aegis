# The two halves share no types

The desktop's TypeScript types and the server's Rust DTOs are written by
hand, one for one, and no code generates either from the other. The same
rule holds inside the Rust workspace: `lib/crates/apis` declares the
outbound ports and depends on no other workspace crate, so each domain area
re-declares the value objects it needs rather than importing them. The
sharpest case is the SDTM model and a project's SDTM overlay, which carry
four copies of `DomainCategory`, `SdtmVariableType`, `SdtmVariableCore` and
`SdtmRole` among the library crates — two inside `apis` alone, and two more
in the business crates — with each transport layer adding one of its own.

The reason for the copies inside the Rust workspace is stated in
`lib/crates/apis/src/sdtm_project.rs`: the CDISC standard and a project's
overlay are allowed to drift independently, and a shared type would
silently couple them. The reason for hand-mirroring across the language
boundary is narrower and was decided the other way round. A JSON contract
file once listed the Tauri invoke keys for one feature; it was removed in
PR #113 because it read as app-wide machinery while guarding a single
namespace. What went with it was the guarantee it carried — with one list
the Rust keys and the TypeScript keys were equal by transitivity, and with
two a rename that updated only the Rust list would pass both test suites
and break at runtime with "missing required key body". That guarantee was
given up on purpose. The cost is still visible: PR #115 records that
`ProjectView` had to stay unchanged so the desktop's hand-written mirror
would remain valid, and the desktop's Rust layer carries a third copy of
every DTO because it does not depend on `apis` either.

No rationale for preferring hand-mirroring over generating the types was
ever written down. The archived design specs assert it — "hand-written, no
codegen", "as the repo requires" — and stop there, so the reason this
trade-off was taken is the one part of it a reader cannot reconstruct.
