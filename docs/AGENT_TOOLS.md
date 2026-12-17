# What agents can do in Nebula

Whatever a person can do in Nebula, any agent in a chat (Marv, Claude Code, Codex, OpenCode, Gemini…) can do for them
when asked, so nobody has to learn the app. Every feature ships with its agent tool, or with a line here saying why it
stays the person's. The app grows and the agents grow with it.

## The rule

**An agent can do anything the person can, except handle credentials, spend money, give consent, or change its own
permissions.**

- **Reading is free.** A tool that only reads shows no card.
- **Changing or losing work shows an approval card.** Deletes ask every time, with no "don't ask again". A batch
  action (several chats at once) asks once, for the whole list, and the card names every item.
- **Other people's words taint.** Text from other chats or from GitHub comes back as `Provenance::Web`: once a chat
  holds it, anything that sends something out asks first (`docs/SECURITY.md`, "Provenance and taint").
- **The person's own, with no tool:** sign-ins and keys, GitHub connect, apps and MCP servers (they carry secrets), the
  plan and billing, budgets and spend caps, notification and telemetry consent, the mesh's rules and grants, and a
  chat's own settings (its model, agent, devices and permission mode). For these an agent points the person to the
  place in the app where they do it.

## The tools

The tools live in `app/src-tauri/src/host_tools.rs`; its `ALL` names every one, and each is in the table below. Marv
gets them as tools of its session; Claude Code and the other agents get them on the chat's mesh MCP socket
(`marv_web::harness_mesh`), and Claude Code's `--allowedTools` is built from `ALL`, so a tool that asks shows its own
card and is never asked twice.

None are built yet. These are planned, in this order (a row's "planned" goes when its tool lands):

| Tool | Chats | Card |
|---|---|---|
| `rename_chat` | every chat (itself); a Home chat, any chat by id | none |
| `new_project` | every chat | every time (a clone or an empty folder in the space) |
| `delete_project` | every chat (never its own folder) | every time, counting uncommitted changes, unpushed commits and chats |
| `list_github_repos` | every chat | none; taints (exact names, so a dictated repo name resolves) |
| `push_branch` | every chat | every time; warns on the default branch |
| `pull_branch` | every chat | none (fast-forward only) |
| `list_workspace` | Home chats | none: projects and chats with id, state, idle time and the first line of the last reply |
| `start_chats` | Home chats, a team's lead | once for the list (up to 10, each with agent, name and an optional first task) |
| `archive_chats` | Home chats | once for the list, with a note |
| `reopen_chats` | Home chats | none |
| `delete_chats` | Home chats | every time |
| `search_chats` | Home chats | none; taints |
| `usage_report` | Home chats | none |

## Every command the app serves

Each Tauri command the page calls (`generate_handler!` in `app/src-tauri/src/lib.rs`) has a row. The last column is
one of:

- **tool: `name`**: an agent does this with that tool (**tool (planned)** until it's built);
- **own tools**: the agent already does this with its own tools (files, `git`, `mesh_send`, the board), in its sandbox;
- **person's**: it stays the person's, and why;
- **page**: the app's own plumbing (a view, a terminal, the clipboard), not a feature to ask for;
- **open**: no tool yet, and no reason it should stay the person's. A candidate for the next tool.

`tests/guards/tests/agent_tools.rs` fails when a command the app serves has no row, a row names a command the app
doesn't serve, or a tool in `ALL` isn't named here as built.

| Command | What it does | Agent |
|---|---|---|
| `app_info` | the app's version and platform | page |
| `set_root` | picks the top folder the tree shows | page: the person's view of their folders |
| `set_root_new` | makes `~/Nebula` the first space's folder at setup | page: setup |
| `root_up` | the tree's ↑ | page: the person's view |
| `enter_folder` | a folder becomes the top of the tree | page: the person's view |
| `github_status` | who's connected to GitHub | person's: GitHub connect |
| `github_connect_start` | GitHub's device sign-in | person's: a credential |
| `github_connect_wait` | waits for the device code | person's: a credential |
| `github_connect_cancel` | stops the device sign-in | person's: a credential |
| `github_use_gh` | connects with the GitHub CLI's token | person's: a credential |
| `github_disconnect` | forgets the GitHub token | person's: a credential |
| `github_repos` | the account's repositories | tool (planned): `list_github_repos` |
| `github_clone` | clones a repository as a new project | tool (planned): `new_project` |
| `create_space` | a new space on a folder | open |
| `switch_space` | switches the active space | page: the person's view |
| `rename_space` | renames a space | open |
| `remove_space` | removes a space (its files stay) | open |
| `set_apps_off` | the apps switched off in a space | person's: apps carry secrets |
| `chat_devices` | a chat's devices | person's: a chat's own settings |
| `set_chat_devices` | switches a chat's devices off or on | person's: a chat's own settings |
| `set_provider` | the provider Marv thinks with | person's: keys and the plan |
| `local_models` | the models in the local Ollama | open |
| `pull_model` | `ollama pull` | open |
| `mcp_servers` | the MCP servers a folder's chats get | person's: apps carry secrets |
| `list_roles` | the roles a chat may start as | tool (planned): `start_chats` |
| `list_teams` | the teams offered and started in a folder | open |
| `start_team` | starts a team (rules, roles, chats) | person's: it makes mesh rules |
| `end_team` | ends a team (its rules revoked) | person's: it changes mesh rules |
| `save_team_file` | saves `.marv/team.md` and role files | open |
| `team_reports` | the team's latest reports, for the Team view | person's: for the person's eyes; a lead gets its reports on the mesh |
| `mcp_lookup` | finds an MCP server to add | person's: apps carry secrets |
| `mcp_install` | adds an MCP server with its credentials | person's: apps carry secrets |
| `mcp_remove` | removes an MCP server | person's: apps carry secrets |
| `dictate` | starts or stops dictation | page |
| `open_url` | opens a link in the person's browser | page |
| `apps_status` | the apps and whether each is signed in | person's: apps carry secrets |
| `app_connect` | adds an app that signs in | person's: apps carry secrets |
| `app_sign_in` | signs in to an app | person's: a credential |
| `app_cancel_sign_in` | stops an app's sign-in | person's: a credential |
| `app_sign_out` | signs out of an app | person's: a credential |
| `take_launch` | the folder the app was launched on | page |
| `set_api_key` | saves the OpenRouter key | person's: a credential |
| `set_zai_key` | saves the Z.ai key | person's: a credential |
| `set_kimi_key` | saves the Kimi key | person's: a credential |
| `chatgpt_sign_in` | signs in with ChatGPT | person's: a credential |
| `chatgpt_cancel_sign_in` | stops the ChatGPT sign-in | person's: a credential |
| `chatgpt_sign_out` | signs out of ChatGPT | person's: a credential |
| `plan_models` | the models of the plans set up here | person's: the plan |
| `plan_login_start` | emails an account sign-in code | person's: a credential |
| `plan_login_verify` | signs in with the emailed code | person's: a credential |
| `plan_login_with` | signs in with Google or GitHub | person's: a credential |
| `plan_login_cancel` | stops the account sign-in | person's: a credential |
| `plan_set_marketing` | product emails on or off | person's: consent |
| `account_step_done` | skips setup's sign-in step | page: setup |
| `plan_status` | the account's plan | person's: the plan and billing |
| `plan_logout` | signs this computer out | person's: a credential |
| `plan_manage` | the billing page | person's: billing |
| `plan_use_key` | uses the plan's key instead of the person's | person's: keys and the plan |
| `list_dir` | a folder's entries, for the tree | own tools: `glob`, `read_file` |
| `create_folder` | a new folder | own tools: the agent's file tools in its project |
| `rename_entry` | renames a file or folder | own tools: the agent's file tools in its project |
| `trash_entry` | moves a file or folder to the trash | tool (planned): `delete_project` for a project; own tools for a file |
| `list_chats` | the chats, newest first | tool (planned): `list_workspace` |
| `rename_chat` | renames a chat | tool (planned): `rename_chat` |
| `set_chat_private` | other chats can't read this one | person's: who may read a chat is a permission |
| `set_chat_pinned` | pins or unpins a chat | open |
| `archive_chat` | archives a chat or brings it back | tool (planned): `archive_chats`, `reopen_chats` |
| `mark_chat_done` | marks a chat done | open |
| `set_chat_permissions` | a chat's permission mode | person's: permissions |
| `set_default_permissions` | the permission mode for new chats | person's: permissions |
| `set_default_model` | the model new chats start on | person's: settings |
| `default_permissions` | the permission mode for new chats | person's: permissions |
| `delete_chat` | deletes a chat | tool (planned): `delete_chats` |
| `create_chat` | a new chat | tool (planned): `start_chats` |
| `claude_code_available` | whether Claude Code is installed | tool (planned): `start_chats` |
| `folder_in_git` | whether a folder is in git, for the worktree option | page |
| `harnesses` | the installed agents, their version and sign-in | tool (planned): `start_chats` |
| `set_harness_sandbox` | the outer sandbox for agent chats | person's: permissions |
| `open_chat` | attaches the page to a chat | page |
| `chat_message` | the person's message to a Marv chat | own tools: `mesh_send` |
| `close_chat` | the page stops showing a chat | page |
| `stop_chat` | ends a running chat | open |
| `running_agent_chats` | the chats Free's agent limit counts | tool (planned): `list_workspace` |
| `live_chats` | the running chats, for the sidebar | tool (planned): `list_workspace` |
| `write_overlaps` | chats that wrote the same files | open |
| `chat_files` | the dock's files | own tools: `glob`, `read_file` |
| `chat_writes` | the files a chat wrote lately | own tools: `git` in `bash` |
| `chat_changes` | the dock's git diff | own tools: `git` in `bash` |
| `git_terminal_open` | the Git tab's lazygit | page |
| `git_terminal_write` | what the person types into a terminal | page |
| `clipboard_write` | a terminal's copy | page |
| `log_page` | the page's line for the app's log | page |
| `logs_open` | the log's folder | page |
| `logs_recent` | the log's recent lines | open |
| `start_triage` | "Report a problem" | open |
| `switch_agent` | another agent takes over a chat | person's: a chat's own settings |
| `chat_turns` | a chat's kept turns | open |
| `chat_turn_diff` | one turn's diff | open |
| `chat_turn_restore` | files back to before a turn | open |
| `chat_deliver_mail` | delivers a terminal chat's waiting mail | page |
| `chat_provider_changed` | whether a chat runs on an older provider | page |
| `chat_permissions_changed` | whether a chat's permissions changed since it started | page |
| `clipboard_read` | the clipboard, for a terminal's paste | page |
| `clipboard_has_image` | whether the clipboard holds a picture | page |
| `git_terminal_resize` | the Git tab's size | page |
| `git_terminal_detach` | the Git tab stops showing | page |
| `git_terminal_close` | a fresh lazygit | page |
| `git_terminal_pop_out` | lazygit in the person's own terminal | page |
| `git_repo_here` | whether the Git tab's folder is a repository | page |
| `git_init_here` | `git init` in the Git tab's folder | own tools: `git` in `bash` |
| `chat_terminal_open` | a chat's terminal | page |
| `chat_terminal_type` | a message typed into a chat's terminal | own tools: `mesh_send` |
| `terminal_agents` | every agent a chat can run | tool (planned): `start_chats` |
| `own_agents` | the agents the person added | person's: they run commands the person chose |
| `add_own_agent` | adds an agent | person's: it runs a command outside the sandbox |
| `remove_own_agent` | removes an added agent | person's: they run commands the person chose |
| `git_missing` | whether git is missing | page |
| `install_package` | installs an agent or Git with winget | person's: an installer runs with the person's rights |
| `chat_terminal_close` | a chat's terminal closes | page |
| `chat_terminal_running` | whether a chat's terminal is open | page |
| `chat_processes` | a chat's background processes | own tools: `process` |
| `chat_process_logs` | a process's output | own tools: `process` |
| `stop_chat_process` | stops a chat's process | own tools: `process` |
| `marv_config` | Marv's mesh, wake and card settings | person's: permissions |
| `set_marv_config` | saves Marv's settings | person's: permissions |
| `move_chat_to_folder` | a worktree chat works in its folder again | person's: a chat's own settings |
| `chat_worktree` | a chat's worktree | open |
| `worktree_status` | what a worktree's branch has | open |
| `worktree_merge` | merges a worktree chat's work | open |
| `worktree_discard` | discards a worktree chat's work | open |
| `activity` | every agent on this machine | tool (planned): `list_workspace` |
| `timeline` | the kernel's log | open |
| `away_leave` | the window lost the person | page |
| `away_back` | "while you were away" | page |
| `notifications` | the notifications shown | page |
| `permissions` | what each chat may do | open |
| `about_marv` | Marv's version, limits and stores | open |
| `mesh_rules` | the mesh's rules | open |
| `allow_folder` | a rule: a folder's chats message each other | person's: only the person makes a rule (`docs/SECURITY.md`) |
| `allow_chat_pair` | a rule between two chats | person's: only the person makes a rule |
| `revoke_rule` | revokes a rule | person's: the mesh's rules |
| `board` | the team boards | own tools: `board_read` |
| `board_post` | the person's post to the boards | own tools: `board_post` |
| `board_clear` | clears a board | person's: the boards are the person's record |
| `chat_grants` | the grants | person's: permissions |
| `revoke_grant` | revokes a grant | person's: permissions |
| `set_grant_cap` | a grant's spend cap | person's: money |
| `usage_view` | spend today and this week | tool (planned): `usage_report` |
| `agent_usage` | what the coding agents spent | tool (planned): `usage_report` |
| `project_work` | work by project | open |
| `project_output` | output by project and agent | open |
| `account_output` | what the account keeps | person's: the account |
| `account_output_forget` | forgets what the account keeps | person's: the account |
| `account_settings` | settings sync | person's: the account |
| `set_budget` | a budget in dollars a day | person's: money |
| `chat_signal` | stop, pause, resume or close a chat | person's: nothing on the mesh can signal a chat (`docs/SECURITY.md`) |
| `stop_team` | pauses a team | person's: nothing on the mesh can signal a chat |
| `resume_team` | resumes a team | person's: nothing on the mesh can signal a chat |
| `add_timer` | a timer for a granted chat | person's: a timer runs under a grant |
| `remove_timer` | removes a timer | person's: a timer runs under a grant |
| `watchdog_notice` | what the watchdog did at start | page |
| `update_available` | a newer release | page |
| `update_check_on` | whether Nebula checks for updates | person's: consent |
| `set_update_check` | update checks on or off | person's: consent |
| `usage_ping` | the daily check-in's answer | person's: telemetry consent |
| `set_usage_ping` | the daily check-in on or off | person's: telemetry consent |
| `cloud_sync_view` | the repositories that may sync to Nebula Cloud, and how the last look went | page: Settings › Account |
| `set_cloud_sync_repo` | a repository's chats sync to Nebula Cloud, or stop | person's: consent to send conversations |
| `set_cloud_sync_name` | this computer's name on Nebula Cloud | person's: part of the sync's consent |
| `hang_reports` | the hang reports | page |
| `open_hang_reports` | the hang reports' folder | page |
