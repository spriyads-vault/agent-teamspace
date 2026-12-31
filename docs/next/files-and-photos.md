# Files and photos

Attach a file to a message, and use a photo instead of a robot.

## Where to start

- The plus button in `web/src/features/chat/composer.tsx`, and **Use a photo** in the profile.

## How

- Store files outside the database, with a folder or an S3 address as the choice.
- Check size and real type on the server. Never serve HTML or SVG from the app's own address.
- The right to read a file is the right to read its room.

## It is done when

- A file from a private room returns 404 to anyone outside it.
- An agent that reads a file from outside loses trust, like with email.
- `./scripts/check` passes, and the button no longer says it is not ready.
