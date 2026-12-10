See what your agents' work comes to, mark a chat done when it reaches a result, and choose from four new themes.

### New

- **Output, on the Activity page.** What your agents' work came to, against your own past rather than a guess at how
  long it would have taken by hand:
  - **your time per change**: your prompts, and the wait before each (up to 10 minutes), per commit that stayed on
    the main branch;
  - **lead time**: from asking for something to its commit;
  - **reworked**: the share of commits reverted, or fixed within a day;
  - **cost per change**, at list prices;
  - **chats done** (below).

  Each one sits beside the days before with a small trend, then by project or by agent. A commit belongs to the chat
  that was working in its project just before it, and a fork's upstream commits don't count. Everything is read on
  your computer from the agents' histories and git.
- **Mark a chat done.** Right-click a chat and choose Mark done when it reached a result, commit or not: research,
  mail, a design. It's archived with its one-line summary, and Output counts it, Home chats too.
- **Four more themes**: Amber (a warm amber glow on near-black), Honey (warm yellow paper), Forest (deep green) and
  Ocean (deep navy). Pick one under Settings › Appearance › Theme, which now shows a swatch for each. A dark theme's
  terminals take its colors.

### Fixed

These were found in a full user test before this release went out.

- **Auto-archive no longer hides chats you're using after an upgrade.** A chat with no "last used" time yet (one last
  used in 1.0.4 or earlier) starts its idle days from now instead of being archived on the first launch.
- **A worktree chat in a folder on a detached HEAD** says how many commits it has, and why Merge is off: the folder
  needs a branch checked out. Discard's question now says what it would throw away.
- **Output counts every project with commits**, including ones you worked on by hand or only in Terminal or Marv chats.
  Its "no comparison" note goes by how far back your agents' histories really reach, and gives the right date.
- **Output is easier to read:**
  - a day with a value between gaps shows as a dot;
  - switching between 7, 30 and 90 days shows "Reading…" instead of the old numbers;
  - rows with few changes are grey instead of nearly invisible;
  - a narrow window wraps the heading and scrolls the table.
- **Ctrl+K brings back an archived chat** even when it's the one already open, and Esc puts the cursor back in the
  terminal you came from. Home chats show "Home" as their folder.
- **"Not done" brings the chat back** out of Archived, and done chats show a ✓ in the list.
- **A chat deleted outside this window** (by Marv or a team) leaves the list within 30 seconds.

### Known issues

- **Output can't compare with the days before yet** if the agents' histories don't go back that far. Claude Code
  deletes chats after 30 days unless `cleanupPeriodDays` is set higher in its settings. Output says so instead of
  showing a misleading comparison.
- Marv's own chats aren't counted in Output's time and changes yet, only in chats done.
- **macOS and Windows builds aren't signed yet**, so each asks once before the first open.
- The download files keep their old names (`Marv_1.1.3_…`) for this release.
- Light themes keep a dark terminal. The duplicate row for a Marv chat in its folder is still there.

### Feedback

Please report anything that breaks, feels slow or confuses you in the
[issues](https://github.com/Flologix/nebula/issues).
