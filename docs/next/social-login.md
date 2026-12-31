# Continue with Google or GitHub

One press instead of a password.

## Where to start

- The two buttons in `web/src/features/auth/parts.tsx`.
- `auth.rs` for sessions.

## How

- Use OpenID Connect or OAuth with PKCE and a `state` value.
- Trust an email address only if the provider says it is verified.
- Never join an existing account by email alone. Ask for its password once.
- Show a button only when the server has keys for it.

## It is done when

- An invite still decides who may join a private server.
- A test uses a stand-in provider, as `crates/server/tests/common.rs` does for GitHub.
- `./scripts/check` passes, and the button no longer says it is not ready.
