[![Licence: MIT](https://img.shields.io/badge/licence-MIT-blue.svg)](LICENSE)
[![Status: early version](https://img.shields.io/badge/status-early_version-orange.svg)](#project-status)
[![Rust](https://img.shields.io/badge/server-Rust-b7410e.svg)](docs/architecture.md)
[![TypeScript](https://img.shields.io/badge/web-TypeScript-3178c6.svg)](docs/development.md)
[![PostgreSQL 16+](https://img.shields.io/badge/database-PostgreSQL_16%2B-336791.svg)](docs/self-hosting.md)
[![Contributions welcome](https://img.shields.io/badge/contributions-welcome-brightgreen.svg)](CONTRIBUTING.md)

# Teamspace

**[Quick start](#quick-start)** | [Documentation](#documentation) | [Changelog](CHANGELOG.md) | [Contributing](CONTRIBUTING.md) | [Security](SECURITY.md)

Teamspace is an open source workspace for solo founders and small teams. AI agents read, sort and write drafts, and a person says yes before anything leaves the company.

It brings team chat, email, agreements, code and outreach into one window. You run it on your own computer or server, with your own keys for Claude, ChatGPT or Grok, or with your own model.

<div align="center">
  <picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/today-dark.png"><img src="docs/images/today-light.png" alt="The Today page: what needs you, the goal, and an agent’s answer" width="100%"></picture>
  <p><i>Today in the sample company: what needs you, and an agent’s answer beside it</i></p>
</div>

## Quick start

You need [Docker](https://docs.docker.com/get-docker) and 4 GB of free memory.

```sh
git clone https://github.com/spriyads-vault/agent-teamspace.git
cd agent-teamspace
./scripts/start --demo
```

The first start builds the app, which can take ten minutes or more. Then open <http://localhost:8080> and log in with the address and password that it prints. They are shown once, so keep them.

You are now in a sample company. Its people and numbers are made up, its agents give prepared answers, and nothing leaves your computer. It needs no AI key.

### Your own company

Log out and choose **Create an account**. Then:

| Step | Where |
|---|---|
| Add a key for Claude, ChatGPT or Grok, or the address of your own model | Settings, Agents |
| Connect Gmail, GitHub or GitLab | Settings, Connected apps |
| Set your goal | Goal |
| Invite your team | Settings, People |

[Integrations](docs/integrations.md) explains each one, step by step.

## What needs an AI key

Only the agents. Everything else works without one.

| | Without a key | With a key |
|---|---|---|
| **Rooms, direct messages, threads** | Everything | Ask `@claude` in a room, and it answers there |
| **Gmail** | Shows email from people, without newsletters. You write the reply | Picks what needs you, says why, and prepares three replies |
| **GitHub and GitLab** | Shows issues and pull requests | Answers questions about them, and drafts issues and comments |
| **Pages, decisions, agreements, goal** | You fill them in | Agents search them and write drafts |

## A look around

<table>
  <tr>
    <td width="50%" align="center"><a href="docs/integrations.md#gmail"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/tour/emails-dark.png"><img src="docs/images/tour/emails-light.png" alt="Emails page" width="100%"></picture></a><br><b>Emails</b><br>New mail with a reply ready to read</td>
    <td width="50%" align="center"><a href="docs/branches.md#features-that-work"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/tour/agreements-dark.png"><img src="docs/images/tour/agreements-light.png" alt="Agreements page" width="100%"></picture></a><br><b>Agreements</b><br>An NDA, redrafted from a colleague’s notes</td>
  </tr>
  <tr>
    <td width="50%" align="center"><a href="docs/integrations.md#github"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/tour/code-dark.png"><img src="docs/images/tour/code-light.png" alt="Code page" width="100%"></picture></a><br><b>Code</b><br>Issues and pull requests from GitHub and GitLab</td>
    <td width="50%" align="center"><a href="docs/branches.md#features-that-work"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/tour/outreach-dark.png"><img src="docs/images/tour/outreach-light.png" alt="Outreach page" width="100%"></picture></a><br><b>Outreach</b><br>Who you wrote to, and who said yes</td>
  </tr>
  <tr>
    <td width="50%" align="center"><a href="docs/architecture.md#agents"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/tour/agents-dark.png"><img src="docs/images/tour/agents-light.png" alt="Agents page" width="100%"></picture></a><br><b>Agents</b><br>What each agent does, and a way to pause it</td>
    <td width="50%" align="center"><a href="docs/api.md#work-from-your-own-scripts"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/tour/review-dark.png"><img src="docs/images/tour/review-light.png" alt="Review page" width="100%"></picture></a><br><b>Review</b><br>Each claim beside the test that checked it</td>
  </tr>
  <tr>
    <td width="50%" align="center"><a href="docs/branches.md#features-that-work"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/tour/decisions-dark.png"><img src="docs/images/tour/decisions-light.png" alt="Decisions page" width="100%"></picture></a><br><b>Decisions</b><br>What you decided and why, for people and agents</td>
    <td width="50%" align="center"><a href="docs/token-cost.md"><picture><source media="(prefers-color-scheme: dark)" srcset="docs/images/tour/usage-dark.png"><img src="docs/images/tour/usage-light.png" alt="Usage page" width="100%"></picture></a><br><b>Usage</b><br>What agents cost, with a limit for each</td>
  </tr>
</table>

## Installing

Teamspace runs in Docker on macOS and Linux. On Windows, use [WSL](https://learn.microsoft.com/windows/wsl/install).

| Where | How | Guide |
|---|---|---|
| Your computer | `./scripts/start` | [Quick start](#quick-start) |
| Your own server, with HTTPS | `./start.sh team.example.com` | [Self-hosting](docs/self-hosting.md) |
| AWS, Azure or Google Cloud | `terraform apply` | [Cloud setup](docs/cloud.md) |
| From the source code | `cargo run --package teamspace-server` | [Development](docs/development.md) |

`./scripts/start` makes every secret for you. `docker compose down` stops it and keeps your data.

## How it keeps you safe

- **A person says yes.** Nothing is sent without approval of that exact text. You can ask for a second yes from an admin.
- **Companies stay apart.** PostgreSQL checks every row a second time.
- **Private stays private.** Owners cannot read your email, private rooms or drafts, and agents never read direct messages. An admin reads a draft only while you ask for their yes.
- **You set the rules, and see what happened.** Choose what each agent may read, write and send. The log shows what agents did and what was blocked.
- **Strangers get no power.** Text from outside cannot give an agent new rights.
- **Costs have a limit.** Enter a model's price, and you see what each agent costs. It stops at the limit you set.

[Architecture](docs/architecture.md) explains how, and the [audit report](docs/audit.md) lists what reviewers found.

## Project status

This is an early version. Please do not put sensitive data in it yet.

| Works, with tests | Not tried with the real service yet | Not built yet |
|---|---|---|
| Chat, search, pages, decisions, agreements, goal, outreach, roles, usage | Claude, ChatGPT, Grok, Gmail, GitHub and GitLab were tested with stand-ins. The cloud setup has not been run | Google and GitHub log in, passkeys, two-step log in, guests, calendar, e-signing, files, notices by phone and email |

Every feature that is not built has [a branch with a guide](docs/branches.md#features-to-build). They are a good place to start helping.

## Documentation

| To | Read |
|---|---|
| Connect AI models, Gmail, GitHub and GitLab | [Integrations](docs/integrations.md) |
| Run, update and back it up | [Self-hosting](docs/self-hosting.md), [Cloud setup](docs/cloud.md) |
| Spend less on AI | [Token cost](docs/token-cost.md) |
| Understand the code | [Architecture](docs/architecture.md), [Messaging](docs/messaging.md), [API](docs/api.md) |
| Change the code | [Development](docs/development.md), [Branches](docs/branches.md) |
| Judge it | [Audit](docs/audit.md), [Speed](docs/performance.md), [Comparison](docs/comparison.md), [Privacy](docs/privacy.md) |

## Support

Found a bug, or have an idea? [Open an issue](https://github.com/spriyads-vault/agent-teamspace/issues/new/choose). For a security problem, follow [SECURITY.md](SECURITY.md) and do not open a public issue.

## Contributing

Bug reports, ideas and pull requests are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) shows how to start, and everyone follows the [code of conduct](CODE_OF_CONDUCT.md).

## Licence

Teamspace is under the [MIT licence](LICENSE). Made by [Sathiska Priyad](https://github.com/spriyads-vault), Sash for short.
