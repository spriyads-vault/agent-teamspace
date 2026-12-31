# Integrations

Everything is connected in Settings. Keys are encrypted, and nobody can read one again after it is saved.

## AI models

Settings, **Agents**, **Add an agent**. An owner or admin does it once for the company. Only an owner can choose another address, because questions and email go there.

| For | Where to get a key | Model name |
|---|---|---|
| Claude | [platform.claude.com](https://platform.claude.com) | Filled in. Change it if you like |
| ChatGPT | [platform.openai.com](https://platform.openai.com/api-keys) | You choose |
| Grok | [console.x.ai](https://console.x.ai) | You choose |
| Your own | Any address that speaks the OpenAI format, such as `http://localhost:11434/v1` | You choose |

For a model on your own computer or network, start the server with `TEAMSPACE_ALLOW_PRIVATE_NETWORK=true`.

## Gmail

Each person connects their own. Nobody else sees it, not even an owner.

1. Turn on [2-Step Verification](https://myaccount.google.com/signinoptions/two-step-verification) for your Google account.
2. Make an [app password](https://myaccount.google.com/apppasswords). It has 16 letters.
3. In Teamspace: Settings, **Connected apps**, **Gmail**. Enter your address and the app password.

Then, every five minutes, Teamspace looks for new mail. It leaves mail unread, moves nothing and deletes nothing. Newsletters are left out. If a model is connected, it reads each one, keeps what needs you, says why, and prepares three replies. Without a model you see every email from a person. A reply is sent from your own address, only after you press **Send reply**.

Some Google Workspace accounts do not allow app passwords. Then ask your Google admin, or use **Other email** to send only.

## GitHub

1. Make a [fine-grained token](https://github.com/settings/personal-access-tokens/new) for the repositories you choose, with **Issues: read and write**.
2. Settings, **Connected apps**, **GitHub**. Enter the token.
3. Teamspace shows an address and a secret. In your repository: Settings, Webhooks, **Add webhook**. Paste both, choose **JSON**, then **Issues** and **Pull requests**.

News arrives by itself from then on. Older issues appear when they change. GitHub must be able to reach your server, so this needs a public address.

## GitLab

The same, with a [project access token](https://docs.gitlab.com/user/project/settings/project_access_tokens/) that has the `api` scope. In the project: Settings, Webhooks, then **Issues events** and **Merge request events**. For your own GitLab, enter its address too.

Disconnecting removes your saved password at once. The emails Teamspace already showed you stay until you leave the company.

## Other email

Any SMTP server, to send only. Choose **Other email** and enter the server, port, name and password.

## LinkedIn

There is no connection, on purpose: LinkedIn does not allow unapproved tools to act for you. Teamspace keeps count of whom you wrote to, and you press send yourself.

## Your own systems

[The API](api.md) lets a script add reviews, agreements, contacts and goal numbers, for example from your tests.

## What was tested

| With a stand-in that speaks the same language | With a real account |
|---|---|
| Claude, the OpenAI format, GitHub, GitLab, Gmail, SMTP | None yet |

The stand-ins check what Teamspace sends, wrong passwords, broken answers and slow servers. Before a release, someone with real accounts should walk through this page once.
