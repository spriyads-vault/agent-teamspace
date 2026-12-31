# Passkeys

Log in with a fingerprint, a face or a security key.

## Where to start

- **Use a passkey** in `web/src/features/auth/log-in.tsx`, and the row in `security.tsx`.

## How

- Use WebAuthn through a well-known Rust library, not your own cryptography.
- The address in `TEAMSPACE_URL` is the relying party. Say so in the self-hosting guide.

## It is done when

- A person can add, name and remove passkeys.
- The last way to log in cannot be removed.
- `./scripts/check` passes, and the button no longer says it is not ready.
