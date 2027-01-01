# API

The web app uses this API, and nothing else. It may change until version 1.0.

- Requests and answers are JSON. The exact fields are the TypeScript types in [`web/src/api`](../web/src/api), generated from the server.
- Log in with `POST /api/login` and keep the cookie.
- Every request except `GET` needs the header `x-teamspace: 1`. Without it other websites could act for you.
- An error has a status and `{"message": "…"}` in words you can show to a person. `401`: log in. `403`: only for owners and admins. `404`: it does not exist or you cannot see it. `409`: it changed since you read it. `422`: something is wrong with what you sent. `429`: too many tries. `503`: busy, try again.

```sh
curl -c jar -H 'x-teamspace: 1' -H 'content-type: application/json' \
  -d '{"email":"you@example.com","password":"…"}' http://localhost:8080/api/login
curl -b jar http://localhost:8080/api/rooms
```

The web app keeps a list of what each screen shows, and loads it again when [the live stream](#the-live-stream) says it changed.

| | Address | Who | What it does |
|---|---|---|---|
| `GET` | `/api/setup` | nobody | Is there a company yet, and can this server send email? |
| `POST` | `/api/signup/code` | nobody | Emails a six-digit code, on servers that can send |
| `POST` | `/api/signup/check` | nobody | Is this code right? |
| `POST` | `/api/signup` | nobody | Creates a company and its owner. Sets the session cookie |
| `POST` | `/api/login` | nobody | Sets the session cookie |
| `POST` | `/api/logout` | person | Ends this session |
| `POST` | `/api/forgot` | nobody | Emails a password link. The answer is always the same |
| `POST` | `/api/reset` | nobody | Sets a password with a link, and ends every session |
| `POST` | `/api/invite/look` | nobody | Shows the company and email of an invite |
| `POST` | `/api/invite/accept` | nobody | Joins a company |
| `POST` | `/api/requests` | nobody | Asks to join. The answer is always the same |
| `GET` | `/api/requests` | admin | People who asked to join |
| `POST` | `/api/requests/{id}/approve` | admin | Makes an invite for one |
| `DELETE` | `/api/requests/{id}` | admin | Declines one |
| `GET` | `/api/invites` | admin | Invites that nobody has used |
| `POST` | `/api/invites` | admin | Creates an invite |
| `POST` | `/api/invites/cancel` | admin | Ends an invite |
| `GET` | `/api/me` | person | You, your company, and what is connected |
| `PUT` | `/api/me` | person | Changes your profile |
| `PUT` | `/api/me/prefs` | person | Changes only the choices you send, such as notices |
| `GET` | `/api/devices` | person | Where you are logged in |
| `DELETE` | `/api/devices/{id}` | person | Logs one device out |
| `DELETE` | `/api/devices/others` | person | Logs all your other devices out |
| `POST` | `/api/me/password` | person | Changes your password |
| `GET` | `/api/people` | person | Everyone in the company |
| `DELETE` | `/api/people/{id}` | admin | Removes a person at once, with their mailbox |
| `PUT` | `/api/people/{id}/role` | admin | `owner`, `admin` or `member`. Only owners change owners |
| `POST` | `/api/people/{id}/room` | person | Opens your direct room with someone |
| `GET` | `/api/rooms` | person | Rooms you can see, with unread counts |
| `POST` | `/api/rooms` | person | Creates a room |
| `PUT` | `/api/rooms/{id}` | manager | Name, agents, and who is in a private room |
| `PUT` | `/api/rooms/{id}/notify` | person | `all`, `mentions` or `mute` |
| `GET` | `/api/rooms/{id}/members` | person | Who is in the room |
| `POST` | `/api/rooms/{id}/members` | person | Adds a person |
| `DELETE` | `/api/rooms/{id}/members/{person}` | person | Leaves. A manager can remove others |
| `GET` | `/api/rooms/{id}/messages` | person | 60 messages, with how many answers each has. `?before=<seq>` for older ones |
| `GET` | `/api/messages/{id}/thread` | person | A message and the answers to it |
| `PUT` | `/api/messages/{id}` | person | Changes your own words |
| `DELETE` | `/api/messages/{id}` | person | Deletes your own words. Answers stay |
| `POST` | `/api/rooms/{id}/messages` | person | Posts, and starts an agent if one is named. `parent` answers in a thread. The same `id` posts once |
| `POST` | `/api/rooms/{id}/read` | person | Marks as read up to a message |
| `GET` | `/api/notices` | person | Your newest 50 notices |
| `POST` | `/api/notices/read` | person | Marks those with this `link` as read. Empty means all |
| `GET` | `/api/runs` | person | The newest 50 pieces of agent work. `?room=<id>` |
| `GET` | `/api/runs/{id}` | person | One piece of work, with its steps |
| `POST` | `/api/runs/{id}/stop` | person | Stops it. Only the person who asked |
| `POST` | `/api/runs/{id}/pause` | person | Pauses it. Also admins |
| `POST` | `/api/runs/{id}/resume` | person | Starts it again, as the person who asked |
| `GET` | `/api/actions` | person | Your drafts. For admins, also drafts that ask for a second yes |
| `POST` | `/api/actions` | person | Creates a draft |
| `PUT` | `/api/actions/{id}` | person | Changes it, and removes any yes |
| `POST` | `/api/actions/{id}/approve` | person | Approves. Send the exact text you show, or it answers 409. The status is then `approved`, or `asked` if an admin must say yes too. Admins use the same address for the second yes |
| `POST` | `/api/actions/{id}/reject` | person | Rejects, or takes a yes back before it leaves. An admin's no gives the draft back to its writer |
| `POST` | `/api/actions/{id}/check` | person | Asks a second agent to read it |
| `GET` | `/api/docs` | person | Pages you can see |
| `POST` | `/api/docs` | person | Creates a private page |
| `GET` | `/api/docs/{id}` | person | One page |
| `PUT` | `/api/docs/{id}` | person | Saves. Needs the `version` you read, or it answers 409 |
| `GET` | `/api/docs/{id}/versions/{version}` | person | An earlier version, but none from before it was shared |
| `POST` | `/api/docs/{id}/share` | person | Shows it to the company |
| `GET` | `/api/decisions` | person | Saved and suggested decisions |
| `POST` | `/api/decisions` | person | Saves a decision |
| `POST` | `/api/decisions/{id}/save` | person | Accepts a suggestion |
| `DELETE` | `/api/decisions/{id}` | person | Deletes it |
| `GET` | `/api/work` | person | Emails, agreements, contacts, goal numbers, moves and reviews |
| `POST` | `/api/work` | person | Adds one. See [below](#work-from-your-own-scripts) |
| `PUT` | `/api/work/{id}` | person | Saves one. With `?seen=<updated_at>` it answers 409 if someone changed it since |
| `DELETE` | `/api/work/{id}` | person | Deletes one |
| `POST` | `/api/work/{id}/send` | person | Answers an email. Sending it is your yes |
| `PUT` | `/api/mailbox` | person | Connects your Gmail |
| `DELETE` | `/api/mailbox` | person | Disconnects it |
| `GET` | `/api/items` | person | GitHub and GitLab issues and changes |
| `GET` | `/api/search` | person | `?q=` words. Quotes, `or` and `-` work |
| `PUT` | `/api/workspace` | admin | Name, goal, token limit and favourite agent |
| `PUT` | `/api/workspace/prefs` | admin | Changes only the choices you send, such as limits. `rules` holds stricter choices, such as `{"role:member":{"send":"admin"}}` |
| `GET` | `/api/connections` | admin | What is connected. Never the keys |
| `PUT` | `/api/connections/{kind}` | admin | Connects: `anthropic`, `openai`, `xai`, `custom`, `github`, `gitlab`, `email` |
| `DELETE` | `/api/connections/{kind}` | admin | Disconnects |
| `GET` | `/api/usage` | person | Tokens and cost, by day. Members see only their own part by person |
| `GET` | `/api/export` | admin | Everything you can see, in one file |
| `GET` | `/api/activity` | admin | What people and agents did, 100 lines at a time. `?before=` an id, `?kind=` and `?outcome=` |
| `GET` | `/api/activity/export` | admin | The newest 50,000 lines, for a spreadsheet |
| `GET` | `/api/live` | person | The live stream |

## Work from your own scripts

`/api/work` holds what is not a message, a page or a decision. The kinds and their fields are in [`Work.ts`](../web/src/api/Work.ts). For example, your tests can put a finished change on the Review page:

```sh
curl -b jar -H 'x-teamspace: 1' -H 'content-type: application/json' http://localhost:8080/api/work -d '{
  "kind": "review", "title": "Late reminders", "by": "claude", "state": "open",
  "about": "People get one reminder instead of two.",
  "touches": ["Reminders"], "leaves_alone": ["Payments"],
  "claims": [{"claim": "Nobody gets two", "test": "Ran 500 made-up bookings", "proven": true}],
  "checks": [{"title": "Can be undone", "detail": "One switch"}]
}'
```

Owners and admins get a notice. Teamspace records what your test says. It does not run the test.

## The live stream

`GET /api/live` is a stream of [server-sent events](https://developer.mozilla.org/en-US/docs/Web/API/Server-sent_events). Each one is an [`Event`](../web/src/api/Event.ts), or `{"type":"hello"}` at the start, or `{"type":"reload"}` when some were missed. An event says what changed, not the new content. It ends after about three minutes: connect again and load what you show.

## Webhooks

| | Address | Checked with |
|---|---|---|
| `POST` | `/hooks/github/{company}` | `X-Hub-Signature-256` |
| `POST` | `/hooks/gitlab/{company}` | `X-Gitlab-Token` |

## Health

`GET /healthz` and `GET /readyz` answer `ok`.
