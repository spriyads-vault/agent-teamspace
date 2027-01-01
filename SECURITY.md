# Security

## Report a problem

Please do not open a public issue. Use **Security → Report a vulnerability** on GitHub. Say what you did, what happened, and which version. We aim to answer within three days.

## What Teamspace promises

1. One company never sees another's data.
2. Private rooms, drafts and pages are seen only by the people they belong to. The one exception is a draft whose writer asks an owner or admin for a second yes.
3. Nothing is sent without its owner's yes for that exact text. Where the company asks for a second yes, both people must have seen the same words.
4. Text from strangers cannot give an agent new powers.
5. Your email and direct messages are yours. Admins cannot read them, and agents never read direct messages.
6. Saved keys are encrypted, never shown again, and never sent to an address the owner did not choose.

A way to break one of these is a vulnerability. How each is kept is in [Architecture](docs/architecture.md), and what reviewers found is in the [audit report](docs/audit.md).

## What it does not promise

- **An agent can be wrong or be fooled.** Text from a stranger can still influence what an agent writes. That is why a person reads it before it leaves, and why drafts carry a warning.
- **Model providers see what agents read**, and new email if you connect Gmail. An owner chooses the provider, or your own model.
- **The person who runs the server** can read the database. Messages are not end-to-end encrypted.
- **Large floods** must be stopped in front of Teamspace. Its own limits count for each copy.
- There is no two-step log in yet.

## Versions

Only the newest release gets fixes.
