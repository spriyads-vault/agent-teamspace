# Architecture

One Rust program and one PostgreSQL database. Run one copy or many: they find each other through the database.

```mermaid
flowchart LR
  B[Web app<br>React] -- "requests" --> S
  S -- "live updates" --> B
  subgraph S [Teamspace server, one or more copies]
    A[API] --- L[Live hub]
    W[Workers<br>agents, checks, sending]
  end
  S <--> P[(PostgreSQL<br>data, job queue, notifications)]
  W --> M[Claude, ChatGPT, Grok<br>or your own model]
  W -- "only after a yes" --> O[Email, GitHub, GitLab]
  W -- "reads, every 5 minutes" --> G[Each person's Gmail]
  O -- "signed news" --> A
```

## The parts

| Crate | Job | May use |
|---|---|---|
| `core` | The rules: approval and trust. No database, no network | nothing |
| `store` | PostgreSQL. Every query about a company goes through `Scope` | `core` |
| `connectors` | GitHub, GitLab, Gmail, email, safe web requests, encryption | `core` |
| `agents` | One loop for every agent, and the models | `core` |
| `server` | Web requests, live updates, workers | all of them |
| `load` | A tool that measures a test server | none of them |
| `web` | The React app. Its types are generated from the server | |

## Who may see what

Two locks, so that one mistake is not enough.

1. A request starts a `Scope` for one person in one company. All queries go through it.
2. PostgreSQL [row security](https://www.postgresql.org/docs/current/ddl-rowsecurity.html) checks every row again. Teamspace signs in as a role that cannot switch it off, and refuses to start with one that can.

| Thing | Who sees it |
|---|---|
| Open rooms, shared pages, saved decisions, code items | Everyone in the company |
| Private rooms and direct messages | People who are in them |
| Ask Teamspace, drafts, Gmail, notices, private pages, suggestions | One person |
| A draft whose writer asks for a second yes | Also owners and admins, until one answers |
| Invites, connections, the activity log | Owners and admins. Never someone's Gmail |

Five tables have no row security. Four are needed before the company is known: `logins`, `sessions`, `links` and `jobs`. The fifth, `message_words`, lets search use an index. Queries take only ids from it. A test fails if a sixth appears.

## From a question to an email

```mermaid
sequenceDiagram
  actor You
  participant S as Server
  participant W as Worker
  participant M as Model
  You->>S: "Email Elena the NDA"
  S->>S: save the message, the run and a job together
  W->>M: question, saved decisions, tools
  M->>W: use "search", then "draft_email"
  W->>S: save the draft. Nothing is sent
  W-->>You: steps and words, as they arrive
  You->>S: approve, with the text on your screen
  S->>S: does it match the saved text? keep its fingerprint
  W->>W: check owner, fingerprint and time again
  W->>You: sent
```

- **The yes covers one text.** The approval holds a SHA-256 fingerprint of the owner, kind, address, subject and body. It lasts 15 minutes. Sending needs a `ReadyToSend` value, and only `Draft::authorise` can make one.
- **Some texts need two yeses.** If the company asks for it, an owner or admin reads the same words and says yes too. `Draft::authorise_with` checks that both saw this exact text, and that they are two people. Changing a word takes both back.
- **Nothing goes twice in silence.** Before sending, the draft is marked as sending. If a server stops there, or a service fails without a clear answer, the draft becomes "Please check".
- **Nothing is lost.** A job is saved with the thing it is about. A worker holds it for two minutes at a time. If the worker stops, another takes over. One worker does only sending, so slow agents cannot delay an approved message. One person can have three jobs running, and where strangers can sign up, one company only half of all workers.

## Agents

One loop runs them all: ask the model, run the tools it asks for, repeat. A run ends after 12 rounds, 400,000 tokens, 20 minutes, the monthly limit, or when you press Stop.

**Trust only goes down.** Text that a stranger could have written, such as a GitHub issue, lowers the trust of a run. After that it can still draft, but it can no longer change existing pages. The mark follows the text: into drafts, pages, suggested decisions and later runs, until a person has checked it.

**A private talk stays private.** In a shared room, agents find only what everyone in that room may see. In a private talk, they cannot write on pages the whole company reads. Direct messages are left out of their search everywhere.

An agent acts as the person who asked, so it never sees more than they do. No tool sends anything.

**The company can be stricter.** In Settings, Agents, an owner or admin chooses what agents may read, write and prepare to send: for every agent, for one agent, and for members or admins. The strictest choice wins. A tool that is not allowed is not offered to the model, is refused if the model asks for it anyway, and a draft is checked again right before it leaves. What a person writes without an agent is theirs to send.

**Everything is written down.** The activity log has one line for each tool an agent used, for whom, and if it was done, blocked or failed. It never holds what was searched, found or written. PostgreSQL lets the app add lines and read them, but not change them, and it can remove them only after a year. Whoever runs the database can still change anything in it.

**Email from strangers** is read one at a time by a request that has one tool, which can only say what the email needs. So one letter cannot change what happens to another, and none can start any work.

## Live updates

A change sends a small PostgreSQL notification when it commits. Every server passes it to its open screens over [server-sent events](https://developer.mozilla.org/en-US/docs/Web/API/Server-sent_events), after checking who may hear it. Screens then load what changed. Only the words of an answer travel in the notification itself.

A stream ends after about three minutes and the browser returns, because many proxies cut long requests. Return times are random, so everyone does not come back together. If a screen misses something, it loads everything again.

## Why these choices

| Choice | Why | What it costs |
|---|---|---|
| Rust | No pauses, little memory, and the compiler stops whole kinds of mistakes | Slower builds, fewer people know it |
| Only PostgreSQL | One thing to run, back up and understand. Queue, search and notifications are built in | Notifications pass through one database, which sets the upper limit |
| Server-sent events | Plain HTTP, works through proxies, reconnects by itself | One direction only. Sending uses normal requests |
| One agent loop | One place for limits, trust and tests | Special agents must fit it |

## Growing past one database

Not built yet. The data is ready for it: every row carries its company, and every link between tables includes it. The steps would be read copies, then splitting companies over several databases, then a message bus such as NATS in place of notifications.
