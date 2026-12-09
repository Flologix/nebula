A long list of chats stays easy to find your way around: pin the ones you live in, archive the rest (or let Nebula do it
when they've sat idle), and jump to any chat with ctrl+K.

### New

- **Go to any chat with ctrl+K** (⌘K on a Mac, or the search button at the top of the sidebar): type a few words of a
  chat's name, its folder, its agent or what it did, in any folder or space, archived chats too. ↑↓ to pick, Enter to
  open. In a terminal plain Ctrl+K stays the shell's (cut to the end of the line), so there it's ctrl+shift+K.
- **Pin a chat**: right-click it and choose Pin to the top. A pinned chat is first in its folder and is never archived
  by itself.
- **Archive a chat**: right-click it and choose Archive. It folds into an Archived row at the bottom of its folder;
  opening it brings it back. Nothing stops and nothing is deleted.
- **Idle chats archive themselves** after 7 days unused. Change it to 3 or 30 days, or never, under Settings ›
  Appearance › Archive idle chats. Pinned chats, running chats, team chats and the open chat stay. The first time it
  runs it may fold away a good number of old chats at once: they're all under Archived, and ctrl+K finds them.
- **A line on what each archived chat did**: what you first asked, and the first sentence of the agent's last reply.
  It shows under archived chats in ctrl+K and when you hover a chat. It's taken from the conversation itself, with no
  model call, for chats run by Marv, Claude Code, Codex and OpenCode.

### Changed

- **Each folder lists the chats that matter first**: pinned ones, then the ones needing you, then working, then idle,
  then the rest by when you last used them. Before, the newest chat was first, so a chat in use slid down under new
  ones nobody had touched.

### Known issues

- **macOS and Windows builds aren't signed yet**, so each asks once before the first open.
- The download files keep their old names (`Marv_1.1.1_…`) for this release.

### Feedback

Please report anything that breaks, feels slow or confuses you in the
[issues](https://github.com/Flologix/nebula/issues).
