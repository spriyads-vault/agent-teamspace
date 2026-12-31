# Development

You need [Rust](https://rustup.rs) (stable), [Node.js](https://nodejs.org) 22 and PostgreSQL 16 or newer. The first build takes a few minutes.

## A database for tests

Teamspace refuses a superuser, so make a plain role:

```sh
docker run --detach --name teamspace-dev --publish 127.0.0.1:5433:5432 --env POSTGRES_PASSWORD=dev postgres:17-bookworm
docker exec --interactive teamspace-dev psql -U postgres <<'SQL'
create role teamspace login createdb password 'dev';
create database teamspace owner teamspace;
SQL
export TEST_DATABASE_URL=postgres://teamspace:dev@localhost:5433/teamspace
```

Each test makes its own database, named `teamspace_test_…`. Remove the container to clean up.

## Run it

```sh
npm ci --prefix web && npm run build --prefix web

export DATABASE_URL=$TEST_DATABASE_URL
export TEAMSPACE_URL=http://localhost:8080
export TEAMSPACE_SECRET_KEY=$(openssl rand -base64 32)
cargo run --package teamspace-server
```

To see the app with work in it, run `cargo run --package teamspace-server -- demo` once. It adds the sample company and prints how to log in.

For work on the web app, also run `npm run dev --prefix web` and open the address it shows. Changes appear at once.

## Check a change

```sh
./scripts/check
```

It checks format and rules, runs every test, makes sure the shared types are committed, and builds the web app. GitHub runs the same script.

Tests in a real browser need a running server with an empty database, `TEAMSPACE_ALLOW_PRIVATE_NETWORK=true` and `TEAMSPACE_OPEN_SIGNUP=true`:

```sh
cd web && npx playwright install chromium && npm run e2e
```

## Where the tests are

| File | What it proves |
|---|---|
| `crates/core/tests/rules.rs` | A yes covers one exact text. 20,000 random cases |
| `crates/agents/tests/loop.rs` | Limits, trust, stopping, a busy model |
| `crates/server/tests/privacy.rs` | Companies and people cannot reach each other's things |
| `crates/server/tests/accounts.rs` | Log in, links, guessing, floods |
| `crates/server/tests/work.rs` | From question to sent email, crashes, GitHub both ways |
| `crates/server/tests/company.rs` | Rooms, threads, notices, roles, Gmail, limits, the sample company, and every problem that a review found |
| `web/src/**/*.test.ts` | Names, dates, notices, and how new messages join old ones |
| `web/e2e/app.spec.ts` | The whole app in a browser |

No test needs an API key. Stand-ins for Claude, GitHub, Gmail and a mail server are in `crates/server/tests/common.rs`.

Do the tests catch mistakes? `cargo install cargo-mutants`, then `cargo mutants --package teamspace-core` breaks the rules on purpose and counts what the tests notice.

## Types for the web app

Rust types marked `#[ts(export)]` become TypeScript in `web/src/api` when `cargo test` runs. Commit them. Never edit them by hand.

## The web app

One folder for each feature in `web/src/features`, with the same name as its branch and its part of the server. Shared parts are in `web/src/ui`, and helpers in `web/src/lib`. Colours, sizes and dark mode are variables at the top of `web/src/styles.css`.

`AGENTS.md` has the rules in short, for people and for coding tools.
