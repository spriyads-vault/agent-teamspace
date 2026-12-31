# Teamspace for your own assistant

Let Claude, ChatGPT or another app use Teamspace through MCP.

## Where to start

- The address in `web/src/features/settings/agents.tsx`.
- `AgentDesk` in `crates/server/src/desk.rs` already has every tool.

## How

- Follow the [MCP specification](https://modelcontextprotocol.io) for logging in.
- Reuse `AgentDesk`, so the same rules hold. A tool prepares, a person approves.
- Give each token a name, an end date and a way to stop it.

## It is done when

- No tool can send. A test proves it.
- `./scripts/check` passes, and the button no longer says it is not ready.
