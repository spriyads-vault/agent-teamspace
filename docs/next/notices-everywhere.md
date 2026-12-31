# Notices by phone and email, and the morning brief

Reach people who are not looking at Teamspace.

## Where to start

- `crates/store/src/notices.rs` already holds one row for each notice.
- The choices are in `web/src/features/settings/notifications.tsx`.

## How

- Send from a job, so a slow mail server never slows a message.
- Wait a few minutes before an email. If the person read it meanwhile, send nothing.
- Join several notices into one email.
- Use Web Push for phones. Respect quiet hours in the person's own time zone.
- Never put message text into a push. Say who and where.

## It is done when

- One notice, at most one email.
- Every email can turn emails off with one press.
- `./scripts/check` passes, and the button no longer says it is not ready.
