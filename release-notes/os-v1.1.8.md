Stopping an agent now frees its place, so the 4th agent on Free can start.

### Fixes

- **Stop ends the agent.** The sidebar's Stop took a chat off the mesh but left its agent (Claude Code, Codex and the
  others) running in its terminal, where it kept counting toward Free's 3 agents. Stop now ends the agent and
  everything it started; its conversation is kept, and opening the chat continues it.
- **End one from the waiting screen.** When a 4th agent waits for a free slot, its screen lists the agents that are
  running, each with **End it and start**: one click frees the slot and starts the waiting chat. "Start it now" is
  now "Try again".
- **End an agent from Activity.** Each row has ✕ beside ■: ■ stops the current turn, ✕ ends the agent.
