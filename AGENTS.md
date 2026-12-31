# Teamspace

A team workspace where agents prepare work and a person approves what leaves.
Rust server, PostgreSQL, React. Read `docs/architecture.md` before a first change. This file is for people and for coding tools.

## Commands
- Everything a change must pass: `./scripts/check` (needs `TEST_DATABASE_URL`, see `docs/development.md`)
- One server test: `cargo test -p teamspace-server --test work github_works_both_ways`
- Types for the web app: `cargo test` writes `web/src/api`. Never edit that folder by hand.

## Rules
- Crates depend one way only: core, store, connectors, agents, server.
- Read company data only through `Scope`. Only `store/src/accounts.rs` may use the pool directly for sign-in tables.
- A new table needs row security in its migration, and a line in `tests/privacy.rs` if it has none on purpose.
- Never edit a migration that has been released. Add a new one.
- Nothing is sent except through `worker::deliver`, which checks the approval again.
- Text a stranger could have written must lower trust (`Trust::Outside`) before a model reads it.
- Every queue, list and loop has a limit.
- A fix starts with a test that fails.
- No new package without a reason in the pull request.
- A web feature lives in its own folder under `web/src/features`. Shared parts live in `web/src/ui`.
- Every file opens with a comment that says what it is for. Comments inside say why, not what.
- The screens follow an approved design. Change `web/src/styles.css` tokens, not single colours.
- `demo` data never reaches a real company. Look for `workspace.demo` before you add a shortcut.

## Traps
- `insert ... returning` on `rooms` fails for a private room: row security hides it until its first member is added.
- An agent in a shared room must not find private things. Pass `shown_in`.
- The live stream must stay uncompressed, or words arrive in lumps.

## Words on screen
Plain English, short sentences, no jargon. Say what happened and what to do next.
