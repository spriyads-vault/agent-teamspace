# Google Calendar

Show meetings on Today, and give agents the times.

## Where to start

- `crates/connectors/src/gmail.rs` shows how one person connects their own account.

## How

- Read only. Ask for the smallest right there is.
- Event text comes from strangers, so it lowers trust.

## It is done when

- Another person's calendar never shows, not even as busy.
- `./scripts/check` passes, and the button no longer says it is not ready.
