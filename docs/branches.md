# Branches

`main` always works. Everything else is a branch from it, with one purpose.

```mermaid
gitGraph
  commit id: "main"
  branch feature/calendar
  commit id: "guide"
  commit id: "your work"
  checkout main
  merge feature/calendar id: "pull request"
```

## Start from a feature

Every feature has its own branch, its own folder and its own part of the design. Take the one you care about:

```sh
git clone --branch feature/emails https://github.com/spriyads-vault/agent-teamspace.git
```

You get the whole app, ready to run, on the branch where work on that feature is collected.

### Features that work

| Branch | Screens | Web folder | Server |
|---|---|---|---|
| `feature/design-system` | Colours, icons, robots, charts | `web/src/ui`, `web/src/styles.css` | |
| `feature/accounts` | Log in, sign up, invites, reset | `features/auth` | `auth.rs`, `store/accounts.rs` |
| `feature/messaging` | Rooms, direct messages, threads, notices | `features/chat`, `rooms`, `shell` | `store/rooms.rs`, `notices.rs` |
| `feature/today` | Today | `features/today` | |
| `feature/emails` | Emails, prepared replies | `features/emails` | `mail.rs`, `connectors/gmail.rs` |
| `feature/agreements` | Agreements, pages, versions | `features/agreements` | `store/knowledge.rs` |
| `feature/code` | Code | `features/code` | `hooks.rs`, `connectors/github.rs`, `gitlab.rs` |
| `feature/outreach` | Outreach | `features/outreach` | `store/work.rs` |
| `feature/agents` | Agents, cards, steps | `features/agents` | `crates/agents`, `desk.rs`, `worker.rs` |
| `feature/agent-rules` | Rules for agents, the second yes, the activity log | `features/settings`, `emails` | `rules.rs`, `desk.rs`, `store/actions.rs` |
| `feature/goal` | Goal | `features/goal` | `store/work.rs` |
| `feature/review` | Review | `features/review` | `store/work.rs` |
| `feature/decisions` | Decisions | `features/decisions` | `store/knowledge.rs` |
| `feature/search` | Search | `features/search` | `store/knowledge.rs` |
| `feature/settings` | All settings pages | `features/settings` | `company.rs`, `store/settings.rs` |
| `feature/cloud-setup` | | | `deploy`, `scripts` |

### Features to build

The screen or button exists, and says it is not ready. Each branch has a guide in `docs/next` with the goal, where to start and when it is done.

| Branch | What is missing |
|---|---|
| `feature/two-step-login` | Codes from an app, and recovery codes |
| `feature/passkeys` | Log in without a password |
| `feature/social-login` | Continue with Google or GitHub |
| `feature/guests` | People who see only the rooms you pick |
| `feature/files-and-photos` | Attach a file, use a photo |
| `feature/notices-everywhere` | Notices by phone and email, and the morning brief |
| `feature/calendar` | Google Calendar, read only |
| `feature/e-signing` | Send an agreement and follow the signature |
| `feature/mcp-server` | Use Teamspace from your own assistant |

## Rules

1. **Name** a branch `feature/`, `fix/` or `docs/`, then two or three short words with hyphens.
2. **Small pull requests go to `main`.** Work that takes many steps first goes to its feature branch, and that branch goes to `main` when it is whole.
3. **Before you ask for a review**, bring your branch up to date: `git fetch origin && git rebase origin/main`.
4. **Nobody pushes to `main`.** A pull request needs green checks and one yes. High-risk parts need two.
5. Pull requests are squashed, so `main` has one clear line for each change.
6. **After every release**, feature branches that work move forward to `main`. Your own branch is deleted when it is merged.
7. A release is a tag such as `v0.2.0` on `main`. There is no second long-lived branch to keep in step.

## Where these rules come from

- [claude-code-action](https://github.com/anthropics/claude-code-action/blob/main/CONTRIBUTING.md) asks for `feature/your-feature-name`, made from `main`.
- [anthropic-sdk-typescript](https://github.com/anthropics/anthropic-sdk-typescript/blob/main/CLAUDE.md) gives an unreleased feature its own branch, sends pull requests to `main`, and asks you to rebase before a review.
- [openai-agents-python](https://github.com/openai/openai-agents-python/blob/main/AGENTS.md) asks for focused commits with short messages in the imperative.
- [GitHub flow](https://docs.github.com/en/get-started/using-github/github-flow) is the pattern under all of them.

OpenAI's [codex](https://github.com/openai/codex/blob/main/docs/contributing.md) takes no code from outside, so it has no branch rules for contributors.
