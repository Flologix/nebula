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

### Known issues

- **Output can't compare with the days before yet** if the agents' histories don't go back that far. Claude Code
  deletes chats after 30 days unless `cleanupPeriodDays` is set higher in its settings. Output says so instead of
  showing a misleading comparison.
- Marv's own chats aren't counted in Output's time and changes yet, only in chats done.
- **macOS and Windows builds aren't signed yet**, so each asks once before the first open.
- The download files keep their old names (`Marv_1.1.2_…`) for this release.

### Feedback

Please report anything that breaks, feels slow or confuses you in the
[issues](https://github.com/Flologix/nebula/issues).
