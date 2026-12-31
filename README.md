# Teamspace

A workspace for small teams, where AI agents prepare the work and a person says yes before anything leaves.

Rooms and direct messages, agents, email, agreements, code, outreach and one shared goal, all in one window. It runs on your own computer or server, with your own keys for Claude, ChatGPT or Grok, or with your own model.

![Today in Teamspace](docs/images/today-light.png)

<details><summary>In the dark</summary>

![Today in Teamspace, dark](docs/images/today-dark.png)
</details>

## Start in 10 minutes

You need [Docker](https://docs.docker.com/get-docker) and 4 GB of free memory.

```sh
git clone https://github.com/spriyads-vault/agent-teamspace.git
cd agent-teamspace
./scripts/start --demo
```

Open <http://localhost:8080> and log in with the address and password that it prints. They are shown once, so keep them. You are now in a sample company. Its agents answer without a key, and nothing it does leaves your computer.

For your own company, log out and choose **Create an account**. Then:

| Step | Where | Time |
|---|---|---|
| Add a key for Claude, ChatGPT or Grok, or the address of your own model | Settings, Agents | 2 min |
| Connect Gmail, GitHub or GitLab | Settings, Connected apps | 3 min each |
| Set your goal | Goal | 1 min |
| Invite your team | Settings, People | 1 min |

Without a key, Teamspace still works as a team chat with search, pages, decisions and agreements.

`./scripts/start` makes every secret for you. To stop, run `docker compose down`. Your data stays.

## Put it online

One server with HTTPS and a backup every night, on the cloud you already use:

```sh
cd deploy/terraform/aws     # or azure, or google
terraform init
terraform apply
```

It prints the address. [Cloud setup](docs/cloud.md) has the few steps before it, the usual cost, and how to use your own domain. Any other server works too: [run it yourself](docs/self-hosting.md).

## What it promises

1. Nothing is sent without a person's yes for that exact text.
2. One company never sees another's data. PostgreSQL checks every row a second time.
3. Your email, private rooms and drafts are yours alone. Owners cannot read them.
4. Text from strangers cannot give an agent new powers.
5. You see what agents cost, and can set a limit for each.

How each promise is kept: [Architecture](docs/architecture.md) and [Security](SECURITY.md).

## Documentation

| To | Read |
|---|---|
| Put it on AWS, Azure or Google Cloud | [Cloud setup](docs/cloud.md) |
| Run, update and back it up | [Self-hosting](docs/self-hosting.md) |
| Connect models, Gmail, GitHub and GitLab | [Integrations](docs/integrations.md) |
| Spend less on AI | [Token cost](docs/token-cost.md) |
| Understand the code | [Architecture](docs/architecture.md), [Messaging](docs/messaging.md), [API](docs/api.md) |
| Change the code | [Contributing](CONTRIBUTING.md), [Development](docs/development.md), [Branches](docs/branches.md) |
| Judge it | [Audit](docs/audit.md), [Speed](docs/performance.md), [How it compares](docs/comparison.md) |

## What is not ready

Google and GitHub log in, passkeys, two-step log in, guests, calendar, e-signing, notices by phone and email, photos and files. The buttons are there and say so. Each has [a branch with a guide](docs/branches.md#features-to-build), so it is a good place to help.

## Licence

[MIT](LICENSE). Made by [Sathiska Priyad](https://github.com/spriyads-vault), Sash for short.
