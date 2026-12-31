# Contributing

Thank you for helping. A clear bug report is worth as much as code.

## Report or suggest

Search [the issues](https://github.com/spriyads-vault/agent-teamspace/issues) first. Then open one with the form. For a security problem, follow [SECURITY.md](SECURITY.md) instead.

## Change something

1. **Talk first** about anything larger than a fix. Open an issue with the problem, not only the solution.
2. **Fork, then branch.** Start from `main`, or from the branch of the feature you want to work on. [Branches](docs/branches.md) lists them.

   ```sh
   git clone https://github.com/<you>/agent-teamspace.git && cd agent-teamspace
   git switch -c feature/<short-name> origin/main
   ```
3. **Set up** as [Development](docs/development.md) shows. It takes about ten minutes.
4. **Start with a test.** For a fix, one that fails. For a feature, one that shows what it should do.
5. **One purpose for each pull request**, under 400 changed lines if you can.
6. Run `./scripts/check`. The same steps run on GitHub.
7. Say how you know it works, and how risky it is. Sign-in, permissions, sending, saved keys and the database are always high risk, and get a second reviewer.

## How code should look

- **Files:** `snake_case.rs` in Rust and `kebab-case.tsx` in the web app. One feature, one folder.
- **Comments:** every file opens with what it is for. Public functions say what they do and how they fail. Comments inside say *why*, never repeat the code, and are not used to switch code off.
- **Commits:** `feat(emails): sort new mail`. Use `feat`, `fix`, `docs`, `test`, `refactor` or `chore`, then the part, then what changed, in the present tense.
- **Words on screen:** plain English in short sentences. Many people here use English as a second language.
- **Libraries:** a new one needs a reason in the pull request, and a licence that `deny.toml` allows.

AI tools are welcome. You are still the author: read every line, be able to explain it, and do not send code you have not run.

## People

Everyone here follows the [code of conduct](CODE_OF_CONDUCT.md). Your contribution is under the [MIT licence](LICENSE).
