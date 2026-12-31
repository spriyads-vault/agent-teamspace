# Two-step log in

After the password, ask for six digits from an authenticator app when the device is new.

## Where to start

- The switch and **Recovery codes** in `web/src/features/settings/security.tsx` show a message for now.
- `log_in` in `crates/server/src/auth.rs` starts the session. The second step goes between the password check and that.

## How

- Use TOTP ([RFC 6238](https://www.rfc-editor.org/rfc/rfc6238)). Keep the secret in the vault, like API keys.
- Accept a code once, and allow for 30 seconds of clock difference.
- Ten recovery codes, stored as hashes, each works once.
- Count wrong tries by caller, never by account alone. `slow_guessing` shows how.

## It is done when

- A stolen password alone does not open an account.
- A used code or recovery code does not work twice.
- Changing the setting asks for the password again.
- `./scripts/check` passes, and the button no longer says it is not ready.
