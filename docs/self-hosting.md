# Run it yourself

For AWS, Azure or Google Cloud, [Cloud setup](cloud.md) is quicker. This page is for any other server, and for looking after one.

## With HTTPS on your own server

You need Docker, ports 80 and 443, and a name that points at the server.

```sh
git clone https://github.com/spriyads-vault/agent-teamspace.git
cd agent-teamspace/deploy/cloud
./start.sh team.example.com
```

It makes the secrets, gets a certificate, and prints a link that works once. Open it to create your company. Run `./start.sh` again to update.

## Behind a proxy you already have

Start it with `./scripts/start`. It listens only on `127.0.0.1:8080`, so nobody can go around the proxy. Then:

1. Let your proxy send everything to port 8080, and pass on data as it arrives. In Caddy that is `flush_interval -1`, in nginx `proxy_buffering off`.
2. Set these in `.env`, and run `./scripts/start` again:

   ```
   TEAMSPACE_URL=https://team.example.com
   TEAMSPACE_TRUST_PROXY=true
   ```

## With plain Docker

If you have PostgreSQL 16 or newer already, one container is enough. The database role must be a plain one, not a superuser.

```sh
docker run --detach --name teamspace --publish 127.0.0.1:8080:8080 \
  --env DATABASE_URL=postgres://teamspace:PASSWORD@HOST:5432/teamspace \
  --env TEAMSPACE_URL=http://localhost:8080 \
  --env TEAMSPACE_SECRET_KEY="$(openssl rand -base64 32)" \
  ghcr.io/spriyads-vault/agent-teamspace:latest
```

Write the key down first. A new container needs the same one.

| To | Run |
|---|---|
| Build the image yourself | `docker build --tag teamspace .` |
| See the log | `docker compose logs --follow teamspace` |
| Stop, and keep the data | `docker compose down` |
| Stop, and delete all data | `docker compose down --volumes` |

## Settings

| Name | Default | Meaning |
|---|---|---|
| `DATABASE_URL` | | PostgreSQL 16 or newer. Docker Compose sets it |
| `TEAMSPACE_URL` | | The address people type |
| `TEAMSPACE_SECRET_KEY` | | Encrypts saved keys. 32 random bytes in base64 |
| `TEAMSPACE_SETUP_CODE` | | If set, the first sign-up needs `/#/signup/<code>`. `start.sh` sets it |
| `PORT` | 8080 | |
| `TEAMSPACE_OPEN_SIGNUP` | false | Lets strangers create their own company. Otherwise only the first person can, and owners invite the rest |
| `TEAMSPACE_ALLOW_PRIVATE_NETWORK` | false | Lets owners connect to private addresses, such as Ollama. Keep it off when strangers can sign up |
| `TEAMSPACE_TRUST_PROXY` | false | Reads the caller's address from `X-Forwarded-For`. Turn it on only behind a proxy that always sets it. Behind a proxy it should be on, or all people share one limit for log-in tries |
| `SMTP_HOST`, `SMTP_PORT`, `SMTP_USER`, `SMTP_PASSWORD`, `SMTP_FROM` | | Sends invites and password links |
| `TEAMSPACE_MAX_SCREENS` | 20000 | Open screens for one copy. More are asked to try again |
| `TEAMSPACE_WORKERS` | 8 | Agents that work at once, for one copy. One person never uses more than three |
| `TEAMSPACE_DB_CONNECTIONS` | 20 | For requests. Workers use `TEAMSPACE_WORKERS` + 2 more |
| `RUST_LOG` | info | |

## A model on your own computer

Set `TEAMSPACE_ALLOW_PRIVATE_NETWORK=true` and start again. In Settings, Agents, choose **Your own model**. On Mac and Windows, the address for [Ollama](https://ollama.com/) is `http://host.docker.internal:11434/v1`. On Linux, use the address of the computer. Choose a model that can use tools.

## Commands

Run them as `docker compose exec teamspace /usr/local/bin/teamspace <command>`.

| Command | What it does |
|---|---|
| `reset-link you@company.com` | Makes a link for a new password. It works once, for 30 minutes |
| `demo` | Adds the sample company, and prints how to log in |
| `delete-company "Company name"` | Deletes that company with everything in it, at once. Back up first |

## Back up

Save two things, in two different places:

```sh
docker compose exec -T database pg_dump -U postgres --format=custom teamspace > teamspace.dump
```

and `TEAMSPACE_SECRET_KEY` from `.env`. The database without that key still has everything except the saved keys and mailbox passwords.

Restore into an empty database, and try it before you need it:

```sh
docker compose exec -T database pg_restore -U postgres --dbname=teamspace --clean --if-exists < teamspace.dump
```

## Update

Back up, then `git pull && ./scripts/start`. New tables are added when the server starts.

## Watch it

`/healthz` answers when the program runs. `/readyz` answers when it also reaches the database. Logs are JSON, one event on each line. They never hold message text or keys.
