Claude Code stays on its latest release, with its new models, and work in chats is safer.

### Claude Code and models

- **Always the newest Claude Code:** Nebula updates one installed by Anthropic's installer, and shows the command for one from a package manager. It's off with Nebula's update check or Claude Code's own setting.
- **Opus 5.6, Sonnet 5.6 and Fable 5.2** are known, each at its own price.

### Your work is kept

- Merging a chat's worktree no longer deletes a git repository inside it, or files that git ignores.
- A chats file that can't be read for a moment is never saved over as empty.
- The turn after a restore no longer undoes the restore.

### Fixed

- A Claude Code turn stopped with Esc no longer stays "working" (it clears after about a minute).
- Two Codex chats in one folder each continue their own conversation.
- Renaming a project's folder keeps its worktrees working.
- A paid subscription stays recognised while Nebula is left open.
- Agents behind a symlink start in the sandbox.

### Easier to start

- Setup skips the model step when Claude Code or Codex is already installed.
- On macOS and Linux, Claude Code installs in one click from a new chat.
