# The credential permission policy lives in the crate, not the transport

Who may write an LLM credential — admin or root, and nobody else — is enforced
in the `agent` crate's usecase, not in the HTTP handler.

Most of the server does the opposite. `require_admin_or_root` in
`transport::http::auth::middleware` is the only role check in the codebase, and
the project, terminology, domain-model and structures modules all call it from
their handlers. It is untested: there is no test around it anywhere.

We put the agent's rule in the crate for one reason — it is a domain fact, and
the crate has the harness to test it. The transport derives an `Actor` from the
JWT claims and hands it to the port; the usecase decides. The rule is then a
few lines in `credential_usecase.rs` with unit tests over them, rather than a
line in each of eight handlers with nothing.

The `mission` crate already sets this precedent: it checks leader-membership
inside its usecase, using a `ProjectLookup` port, and a refusal comes back as
`UsecaseError::Forbidden` → HTTP 403.

A caller may not name themselves. The `Actor`'s user code comes from the token's
subject and its role from the token's claim; neither is ever read from a URL or
a request body.
