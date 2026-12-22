# lurk — design

Read and search Reddit from the terminal, for a person and for their agent,
through a real browser logged in with the person's own (burner) account.

## Why a browser

Measured on 2026-12-05 from a home connection:

| Route | Result |
|---|---|
| `curl` / plain HTTP to `*.json` | 403 |
| Headless Chromium, logged in | 403, empty page |
| Headed Chromium, not logged in | "Prove your humanity" challenge |
| Headed Chromium, logged in, page `https://www.reddit.com/` loaded first | thread and subreddit `.json`: **200**; `search.json`: 403 |
| Same, search page `https://www.reddit.com/search/?q=…&type=posts` | **renders results** |
| Same, but only `robots.txt` loaded first | `.json`: 403 |
| Same profile, several subreddit listing `.json` in a row | first 200, then 403 with HTML; minutes later every listing `.json` 403 while pages still render |

So lurk drives a **headed** Chromium on a persistent profile that the person
logged into by hand. Threads come from Reddit's own `.json` view fetched from
inside the page, falling back to the post page when that view answers 403.
Subreddit listings and search come from the pages themselves (subreddit
listing `.json` is throttled and unreliable): lurk reads the `shreddit-post`
elements and the search results from the rendered page.

## Goals

- `lurk search`, `lurk read`, `lurk sub`: compact plain text by default,
  `--json` for structured output. Built for an agent's context: short, no
  markup noise, predictable layout.
- One persistent profile, logged in once with `lurk login`.
- A config setting chooses whether the browser window is visible.
- Fail loudly and specifically when Reddit challenges or blocks.

## Non-goals

- **Never bypasses Reddit's protections.** No captcha solving, no stealth
  patches, no fingerprint spoofing, no proxies. When Reddit challenges, lurk
  stops and tells the person to run `lurk login` and solve it themselves.
- **No volume.** A human pace: requests are spaced (see Pace), commands fetch
  a few documents each, no crawling, no pagination loops.
- No writing: no posting, voting or commenting.
- No headless mode: it doesn't work (table above).

## Commands

```
lurk search <query> [--sub <name>] [--sort relevance|top|new|comments] [--time hour|day|week|month|year|all] [--limit N] [--json]
lurk read <target> [--top N] [--depth N] [--max-chars N] [--json]
lurk sub <name> [--sort hot|new|top|rising] [--time …] [--limit N] [--json]
lurk login
lurk self-upgrade
```

Defaults: search `--sort relevance --time all --limit 10`; sub `--sort hot
--time week --limit 10`; read `--top 20 --depth 3 --max-chars 1500`.
`--limit` is 1–100. Search and sub pages render only a few posts until
scrolled, so lurk scrolls like a person: one screen at a time, a second apart,
until it has `--limit` posts, two screens in a row add none, or five screens are
done. They may still show fewer than `--limit`. A page that shows its
no-results message is read once and not scrolled.

`<target>` for `read` is any of: a full post URL (`www.`, `old.`, `new.`,
`np.`, or no subdomain; with or without trailing slash, query string or
fragment), a path `/r/<sub>/comments/<id>/…`, or a bare post id (`1sly75z`,
optionally `t3_` prefixed). Anything else is an error that says what lurk
accepts. lurk fetches `/comments/<id>.json`; if Reddit answers 403, it loads
`https://www.reddit.com/comments/<id>/` and reads the post and its
`shreddit-comment` elements instead. `sub` loads `/r/<name>/<sort>/` (with
`?t=<time>` for top).

### Output

`search` and `sub`, one post per line, then its link on the next:

```
    1↑    10💬  r/ClaudeCode  7mo  Firecrawl Reviews?
       https://www.reddit.com/r/ClaudeCode/comments/1sly75z/
```

Unknown numbers print as `?`. Ages: `<60s` → `now`, then `Nm`, `Nh`, `Nd`
(< 30 days), `Nmo` (< 365 days, at most `11mo`), `Ny`.

`read`:

```
r/ClaudeCode · u/5pmnyc · 8mo · 3↑ · 2 comments
Firecrawl Reviews?
https://www.reddit.com/r/ClaudeCode/comments/1sly75z/firecrawl_reviews/

<selftext, or the link URL for a link post>

── comments (top 2 of 2, by Reddit's order)
[5↑] u/Terrible-Lie-8263 · 8mo
  I used Firecrawl for a while and ended up switching to Riveter…
  [2↑] u/someone · 8mo
    reply text, indented two spaces per level
  … 4 more replies
```

The header's total is the larger of the comments shown plus Reddit's `more`
count and the post's own comment count (a post page read as the fallback has
no `more` count).

Body text is trimmed of trailing whitespace, blank-line runs collapse to one,
and any body longer than `--max-chars` is cut at a char boundary with ` […]`.
Deleted or removed authors print `u/[deleted]`; removed bodies print as
Reddit sends them (`[removed]`, `[deleted]`). Replies below `--depth` and
Reddit's `more` stubs print as one `… N more replies` line.

`--json` prints the same data as the normalized structs (not Reddit's raw
JSON), pretty-printed.

## Config

`~/.config/lurk/config.toml`, optional; every key has a default:

```toml
window = "background"   # "background" (default) or "visible"
chrome = "/path/to/chrome"   # default: discovered, see below
profile = "~/.local/share/lurk/profile"
pace_seconds = 3        # minimum gap between two Reddit requests
```

Unknown keys and bad values are errors that name the file and key.
`--config <path>` overrides the location.

- **visible**: a normal window.
- **background**: still headed (headless is blocked), but kept out of the
  way: the browser runs with `--class=lurk --window-position=-32000,-32000
  --window-size=1280,900` and lurk does not minimize it (a minimized window is a hidden page, and Reddit
  stops loading more posts on scroll; measured). On
  compositors that ignore both (Hyprland), the README gives a window rule
  that sends class `lurk` to a silent special workspace. On macOS the position is pulled
  back onto the screen and Chrome takes the focus when it opens its first
  window (measured on 27.3), so there it starts with `--no-startup-window` and
  the tab is created with `newWindow`, `background` and the off-screen
  position: behind the other windows, focus untouched, a 40-point strip left
  on screen. A `hidden` target would leave no strip, but its page is hidden
  and stops loading. `lurk login` is
  always visible, whatever the setting.

`lurk login` starts Chrome itself rather than through `chromiumoxide`, so it
passes `--password-store=basic --use-mock-keychain --no-first-run`: the
cookie-storage and first-run flags `chromiumoxide` passes by default (lurk
passes the same list on its own runs too). Without them Chrome would encrypt
the login cookies with the OS keyring and later runs couldn't read them.

Chrome discovery when `chrome` is unset, first hit wins: the newest
`~/.cache/ms-playwright/chromium-*/chrome-linux*/chrome`, then `chromium`,
`chromium-browser`, `google-chrome-stable`, `google-chrome` on `PATH`, then
on macOS `/Applications/Google Chrome.app/Contents/MacOS/Google Chrome` and
`/Applications/Chromium.app/Contents/MacOS/Chromium`. None found: an error
that says to install Chromium or set `chrome`.

## Pace

Before opening the browser (and after finding Chrome), every command that
talks to Reddit reads
`~/.local/state/lurk/last-request` (a Unix timestamp in milliseconds), sleeps
until `pace_seconds` have passed since it, then writes the new time. A
missing or garbled file, or a time in the future, means "no wait". Within
one command the requests are not spaced: the home page, then the document
(for `read`, the thread `.json` and, if that is refused, the post page; for
`search` and `sub`, the page plus whatever its scrolling loads).
Concurrent lurk runs are not coordinated beyond the profile lock, which is
checked after the wait, right before launching.

## Failures

Exit codes: `0` ok, `1` any error, `3` Reddit is challenging or blocking.

- **Challenge or block** (exit 3): a loaded page's title contains
  `Prove your humanity`, or its body text contains `blocked by network
  security`. A `.json` 403 on its own is not a challenge (see the table
  above). Message:
  `lurk: reddit wants to check you're human. run \`lurk login\`, solve it in the window, then close the window.`
- **Profile in use**: Chromium's `SingletonLock` in the profile points at a
  live process (`/proc/<pid>` on Linux, `kill -0 <pid>` elsewhere): `lurk: the profile is open in another browser (pid N). close it and try again.`
- **No profile yet**: the profile folder doesn't exist:
  `lurk: you're not logged in yet. run \`lurk login\` first.`
- **Not found**: thread `.json` or post page 404 → `lurk: reddit has no post <id>.`;
  subreddit page 404, or one that says `community not found` (Reddit
  answers 200) → `lurk: there's no r/<name>.`
- **Timeouts**: page load 30 s, each fetch 20 s, whole command 90 s;
  message names the step that timed out.
- Error voice everywhere: lowercase, first person ("i couldn't …").

## login

Launches Chrome visible on the profile (creating it if missing) at
`https://www.reddit.com/login/`, prints
`log in to reddit in the window (solve any check), then close the window.`,
and waits for the browser process to exit. Then it opens the profile again in
the configured window mode, loads `https://www.reddit.com/` and fetches
`/api/me.json` (measured: 200, the name under `data.name`), closes the browser
and reports: a name → `logged in as u/<name>.`; an answer without a name →
`lurk: i don't think you're logged in: reddit didn't say who you are. run \`lurk login\` again and log in in the window.`
(exit 1); a challenge → the challenge error; any other failure (a timeout, an
unexpected status) → that error, after `lurk: i couldn't tell who's logged in: `.

## Agents

A Claude plugin ships a `lurk` skill (provider-agnostic, Agent Skills spec)
saying: for anything on Reddit use `lurk`, never web search or fetch; how to
read the output; exit code 3 means ask the person to run `lurk login`; keep
to a few commands per question, one at a time (they share one profile); ask
the person before installing lurk.

## Distribution

Same as tally: GitHub releases built on tag push, `install.sh` and
`lurk self-upgrade` through `https://get.mengarelli.eu/lurk`.
