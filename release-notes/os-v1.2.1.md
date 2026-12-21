The Board and the Inbox come to the desktop: hand one task to several agents at once, and read and answer every chat in one place.

### Nebula

- **Board**, a new place in the top bar. Columns are Working, Needs you, Review and Done, and every chat is a card in
  the column its work has reached. Nothing moves to Done unless you move it.
- **New task:** write a brief and an optional *Done when…*, pick a folder and the agents to use (up to six chats, for
  example four Claude Code chats trying the same thing four ways). Each gets its own new chat, started with the brief,
  and in a git folder its own worktree. In Review, **Confirm** the chat whose result you're keeping.
- **Inbox** on Home: every chat's messages as mail, unread in bold, with archive, allow, decline and delete in bulk. Read a
  conversation in a reading pane and reply from it, copying other chats if you like. A message sent to several chats
  shows as one thread with each answer under it.
- Questions an agent asks in its own terminal (a permission prompt, a login) are still answered in that terminal: the
  card shows its last lines and opens the chat.
- Tasks for other people and public tasks stay on Nebula Cloud.

### Fixes

- A Claude Code chat started in the background now gets its brief or reply as soon as its prompt is ready (it could
  wait forever before).
- Confirm appears only once a chat has answered.
