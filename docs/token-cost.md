# Token cost

You pay the AI company directly. This is what Teamspace does so that you pay less, and what you can do.

## What Teamspace does by itself

| How | Effect |
|---|---|
| **No model for simple things.** Search, unread counts, today's list, charts and reminders are plain code | Zero tokens |
| **A small fixed part.** The rules and all eight tools are about 1,000 tokens. A test fails if they grow | Small on every request |
| **Search first.** An agent gets up to 12 short excerpts, not whole pages. It opens one page only if it needs to | A question about 500 pages costs about the same as one about 5 |
| **Short memory.** Only the last 20 messages go along, each cut to 1,500 letters. In a thread, only that thread | Long rooms do not cost more |
| **Prompt cache.** The fixed part comes first and never changes during a run | See below |
| **Newsletters never reach a model.** Code removes them first. Every other email is read once, in one short request | No tokens for noise |
| **Limits.** A run ends after a set number of steps and tokens. The company and each agent have a monthly limit, checked before every run | No surprises |

## The cache

A model provider can remember the start of a request. Reading it again is cheaper.

| Provider | What Teamspace sends | What you save |
|---|---|---|
| Claude | A mark after the rules, and an automatic one on the last turn | Remembered tokens cost [a tenth](https://platform.claude.com/docs/en/build-with-claude/prompt-caching) of the normal price |
| ChatGPT | The same `prompt_cache_key` for a company, so its requests reach the same cache | [Depends on the model](https://developers.openai.com/api/docs/guides/prompt-caching) |
| Grok, your own model | The same start every time | Depends on the provider |

It helps most in runs with many steps, because each step sends the earlier ones again. A single short question can be under the smallest size that a provider remembers, and then nothing is saved.

Teamspace reads from each answer how many tokens came from the cache, and stores it (`cached` in `/api/usage`). Costs count Claude's remembered tokens at a tenth, and others at half, because that differs by model.

## What you can do

1. **Tell Teamspace both prices**, for tokens in and out. Settings, Agents, Replace key. Then usage shows pounds, and the monthly limit works for each agent.
2. **Pick a smaller model** for daily questions. The model name is in the same place.
3. **Use your own model** for private or simple work. Ollama and any server that speaks the OpenAI format work, and cost no tokens.
4. **Ask in a thread.** The agent then reads only that thread.
5. **Save decisions.** One line replaces a long search through old messages.

One choice costs tokens on purpose: each email gets its own request. Together they would be a little cheaper, but then a stranger's words in one email could change what happens to another.

## Graphify

[Graphify](https://github.com/Graphify-Labs/graphify) turns a folder into a map that a coding assistant can ask, instead of reading many files. It is a tool for the assistant on your own computer, so it does not run inside Teamspace. Teamspace's own search does the same job for messages, pages, decisions and issues: short excerpts from an index, not whole texts.

It can help you when you change Teamspace's code with an assistant. Two things to know first:

- Its authors report large savings on big, mixed folders, and about none on a small one. They compare with reading every file, which assistants rarely do.
- We did not test it here, and did not find a licence in its readme. Read its code before you install it.

If you use it, keep its output out of your commits.
