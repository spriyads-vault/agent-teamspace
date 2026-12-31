# E-signing

Send an agreement for signature and follow it.

## Where to start

- **Send for signature** in `web/src/features/agreements/page-view.tsx` only marks it as sent today.

## How

- Add an `ActionKind`, so that the approval covers the exact document.
- News from the service must be signed, like GitHub's.

## It is done when

- The signed copy is kept, and cannot be edited.
- A changed page needs a new yes.
- `./scripts/check` passes, and the button no longer says it is not ready.
