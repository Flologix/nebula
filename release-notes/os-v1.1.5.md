Fixes from a first-run walkthrough on a Mac: setup asks you to sign in once, Marv is there from the start, and a Home
chat no longer spends a minute copying your home folder.

### Mac

- **Signed and notarized by Apple.** The Mac app and its disk image carry FlologixAI's Developer ID and Apple's
  notarization, so a downloaded copy opens like any other app: no "damaged" message, no trip to Privacy & Security.

### Setup

- **Sign in once.** The first step asks for a free account. Skip it, and the later steps say what needs one (a paid Marv
  subscription, Apps) instead of showing the sign-in form again.
- **Back, Skip and Continue in the same place on every step**, kept in view at the bottom. The step dots take you back
  to a step you've passed, and every step is the same width.
- **An honest label.** The Marv subscription says it's paid. Signed out, it comes after the ways that need no account
  (OpenRouter, Ollama).
- **Get Ollama.** When Ollama isn't running, the Ollama card links to its download and says how to start it.
- **Create ~/Marv for me**, beside Choose folder… The folder step also says that other agents, like Claude Code, follow
  their own settings.

### Marv

- **Marv is there on a fresh install.** Nebula ships its own Marv, but the new chat screen offered it only once
  another Marv was installed. Settings › Agents lists it too.
- **No more "Marv 0.18.0 is out".** The Marv inside Nebula updates with Nebula. Its own notice was comparing it with the
  separate Marv's releases.
- **No splash screen** ("press any key to continue") at the start of each Marv chat.
- **Your model choice reaches Marv.** A model you pick in setup or Settings › Model is the one the next Marv chat
  starts on, even when Marv was set up on its own before. The "stays on OpenRouter" notice no longer shows over a
  chat whose Marv switched itself with /setup.
- **Undo in a Home chat.** Marv no longer tries to snapshot your whole home folder before each turn (over a minute,
  hundreds of MB, and "Operation not permitted" warnings for macOS's private folders). Undo works in project folders,
  as before.
- **/model takes model names only.** Text that can't be a model name (such as "/help") is no longer saved as your
  model.

### Nebula

- **Ask from Home.** "Ask Marv anything" is a real text box: your question starts a Marv chat and is sent once Marv is
  ready.
- **The sidebar holds still under your pointer.** Chats reorder by activity only while you aren't pointing at the
  list, so a click opens the chat you aimed at.
- **The new chat screen keeps its order.** Your last agent is marked instead of moved to the front. On a Mac it says
  plainly that Claude Code and other agents run without Nebula's sandbox.
- **Roles are the chat's.** A Marv chat started with a role is titled by it ("Marv · coordinator"), and the next new
  chat starts without one.
- **Terminals on a Mac draw new output at once.** A finished answer or an approval no longer waits for you to scroll.
- **Settings › Model** scrolls to its section when you click it.
- **See plans** opens Nebula's page.
- **Count this install as in use, if you want.** Setup's last step asks (unticked), and so does Settings › About. Yes
  sends a daily check-in with the update check: a random id made on your computer, Nebula's version and your system,
  nothing else. Until you say yes, nothing is sent.
- **Signing in names the terms.** The sign-in form says that signing in agrees to the Terms of Service and Privacy
  Policy, with links, and your account records which version.
