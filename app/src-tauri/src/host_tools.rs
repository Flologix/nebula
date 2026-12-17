//! The tools the app gives its chats' agents, so whatever the person can do in Nebula an agent can do for them when
//! asked (`docs/AGENT_TOOLS.md`). Marv gets them as tools of its session; Claude Code and the other agents on the
//! chat's mesh MCP socket.

/// Every tool here, by name. `docs/AGENT_TOOLS.md` names each one as built, and Claude Code's `--allowedTools` is
/// built from it (`tests/guards/tests/agent_tools.rs`). None yet: the doc lists the planned ones.
pub const ALL: [&str; 0] = [];
