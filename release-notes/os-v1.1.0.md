Marv OS is now **Nebula**, FlologixAI's flagship desktop for coding agents, with a new look to match and a chart of the work in each of your projects.

### New

- **Nebula**: a new name, a new icon (a ringed core in a cloud) and a new home at
  [Flologix/nebula](https://github.com/Flologix/nebula). Marv is still the name of the coding agent inside it and of
  the `marv` command. Your chats, folders, settings and sign-ins carry over as they are.
- **The Nebula theme**: deep space with violet, blue and magenta, for the whole window and the terminals. Pick it under
  Settings › Appearance; Flexoki light and dark stay as they were.
- **Work by project** in Activity: one line a project for your prompts, the agents' replies, active time or lines
  added, over 7, 14 or 30 days. Show the top 3, 5 or 8, or tick the projects to compare. The table under it lists every
  project with the quiet ones last, and a button to start a chat in one. It's read from Claude Code's, Codex's and
  OpenCode's own history on this computer and from git; nothing leaves your machine. Marv's own chats aren't counted
  yet.

### Fixed

- **Hard-to-reach folder actions in the sidebar**: a nested folder's row cut off its name and buttons. Each folder now
  has one ⋯ button with New folder inside, Rename and Move to trash.

### Moving from Marv OS

- **Linux:** swap the AppImage as you did before; the `.deb` upgrades Marv OS in place (its package is still `marv-os`).
- **macOS:** the app is now Nebula.app. Drag it to Applications, then delete the old Marv.app.
- **Windows:** Nebula may install beside Marv OS. If both show in Settings › Apps, uninstall Marv OS once Nebula opens.

### Known issues

- **macOS and Windows builds aren't signed yet**, so each asks once before the first open.
- The download files keep their old names (`Marv_1.1.0_…`) for this release.

### Feedback

Please report anything that breaks, feels slow or confuses you in the
[issues](https://github.com/Flologix/nebula/issues).
