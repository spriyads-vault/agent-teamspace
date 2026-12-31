# Guests

People from outside who see only the rooms you pick.

## Where to start

- The role is in the invite window, and says it is not ready.
- `Role` in `crates/core/src/lib.rs`, and the row security in the migrations.

## How

- Let the database enforce it: every policy that says "the whole company" must leave guests out.
- Guests see only people who share a room with them.
- An agent in a room with a guest finds only what the guest may see.

## It is done when

- `crates/server/tests/privacy.rs` has a guest in every check that has a stranger today.
- `./scripts/check` passes, and the button no longer says it is not ready.
