# How it compares

We compared this project with two official projects from Anthropic and two from OpenAI, all as they were on 30 December 2026: [anthropic-sdk-typescript](https://github.com/anthropics/anthropic-sdk-typescript), [claude-code-action](https://github.com/anthropics/claude-code-action), [codex](https://github.com/openai/codex) and [openai-agents-python](https://github.com/openai/openai-agents-python).

It compares how the projects are run, not what they do. Two points means fully there, one means partly, none means missing. The project scored itself, so use the reasons more than the total.

| | SDK | Action | Codex | Agents | Teamspace | Why Teamspace got this |
|---|:-:|:-:|:-:|:-:|:-:|---|
| Readme, licence, security, changes, contributing | 2 | 1 | 2 | 2 | **2** | All there |
| Code of conduct, forms, owners, pull request text | 1 | 1 | 1 | 1 | **2** | All four. The others miss one to three |
| File and folder names | 2 | 2 | 2 | 2 | **2** | `kebab-case` as in the SDK and the Action, `snake_case` in Rust as in Codex |
| Files that open with what they are for | 0 | 1 | 1 | 0 | **2** | Every file. The others: 11%, 31%, 56% and 26% |
| Checks on every change | 2 | 2 | 2 | 2 | **2** | Format, strict types, rules, tests, browser |
| Tests | 2 | 2 | 2 | 2 | **1** | 181 server tests and 6 browser journeys, on Linux only |
| Safe supply chain | 2 | 1 | 2 | 2 | **2** | Fixed versions, exact commits, licence and advisory checks |
| Releases that build themselves | 2 | 2 | 2 | 2 | **1** | Written, and never run yet |
| Guides | 2 | 2 | 1 | 2 | **2** | One for each task, with a test for the API guide |
| Examples | 2 | 2 | 2 | 2 | **1** | A sample company, and one script example |
| First start | 2 | 2 | 2 | 2 | **1** | One command. Not timed on somebody else's computer yet |
| Used for real | 2 | 2 | 2 | 2 | **0** | Nobody yet |
| Reviewed by more people | 2 | 2 | 2 | 2 | **0** | One maintainer. Reviews were done by AI tools |
| **Total of 26** | **23** | **22** | **23** | **23** | **18** | |

## What we changed because of it

- Every step of the automatic checks is fixed to an exact commit. All four do this, and Teamspace did not.
- Bugs and ideas have forms, and changes have owners.
- Files are grouped by feature and named the same way everywhere.
- The folder for one AI tool is gone. `AGENTS.md`, which openai-agents-python also uses, has the rules for all of them.

## What would raise the score

1. Run the checks and one release on GitHub.
2. Ask three people to follow the readme with a clock.
3. Ask someone who did not build it to review sign-in, sending and the database rules.
4. Use it in one real company for a month.
