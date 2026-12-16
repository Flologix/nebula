Marv chats run Marv 0.20: planning mode, rewind and fork, background subagents, hooks, web search and more since 1.1.9.

### Marv

- **Marv 0.20.0** (from 0.16): planning mode, `/rewind` and `/fork`, background subagents and follow-ups, hooks,
  `/context`, web search, and reading Word, Excel and PowerPoint files.
- **Thinks at medium effort by default**, fitted to the nearest level the model takes.
- **Keeps going:** no step limit, and a long conversation is summarised only near the end of the model's context
  window (it was at 100k tokens).
- **Yolo asks only about what's critical:** starting a process with network, using secrets, and changing dotfiles or
  git hooks still ask. Home chats keep yolo off, and full access for Claude Code and the other agents stays refused
  in the home folder.
- **A Marv upgraded while a chat runs keeps working** in that chat.

### Nebula

- Nebula Cloud runs the same Marv.
