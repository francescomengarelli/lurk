![GitHub Release](https://img.shields.io/github/v/release/francescomengarelli/lurk?display_name=release&style=flat-square&color=blue)
![CI](https://img.shields.io/github/actions/workflow/status/francescomengarelli/lurk/ci.yml?style=flat-square)

# lurk

read and search reddit from the terminal, for you and for your agent.

lurk drives a real Chromium window logged in with your own (burner) reddit
account and prints what it finds as compact plain text, or as JSON. It reads
only: it never posts, votes or comments.

## Installation

```sh
curl -fsSL https://get.mengarelli.eu/lurk | sh
```

Or build from source:

```sh
git clone https://github.com/francescomengarelli/lurk.git
cd lurk
cargo install --root ~/.local --path .
```

Update later with `lurk self-upgrade`.

lurk needs Chromium or Chrome on the machine. It looks for a Playwright
Chromium, then `chromium`, `chromium-browser`, `google-chrome-stable` and
`google-chrome` on your `PATH` (and the usual app folders on macOS). Set
`chrome` in the config to use another one.

## Log in first

```sh
lurk login
```

A window opens on reddit's login page. Log in (solve any check reddit shows),
then close the window. lurk checks the login and prints `logged in as u/<name>.`
The login lives in lurk's own profile folder, `~/.local/share/lurk/profile`,
and `lurk login` is always visible, whatever your config says.

## Commands

### search

```sh
lurk search firecrawl --limit 3
```

```
    1↑    10💬  r/ClaudeCode  7mo  Firecrawl Reviews?
       https://www.reddit.com/r/ClaudeCode/comments/1sly75z/
    2↑    20💬  r/ClaudeAI  8d  how to use firecrawl without getting your account banned
       https://www.reddit.com/r/ClaudeAI/comments/1y6l9oi/
  117↑    40💬  r/hermesagent  17d  Firecrawl Local dropped today and Hermes already supports it. Setup + first-look numbers
       https://www.reddit.com/r/hermesagent/comments/1xzp0yj/
```

`lurk search <query> [--sub <name>] [--sort relevance|top|new|comments]
[--time hour|day|week|month|year|all] [--limit N] [--json]`. Defaults:
`--sort relevance --time all --limit 10`.

### sub

```sh
lurk sub LocalLLaMA --limit 3
```

```
  378↑   110💬  r/LocalLLaMA  6h  Qwen 4 Is Looped! +18.3 pts on LiveCodeBench, +6.7 pts on AIME, and Zero Regressions (With Zero LoRA Weights)
       https://www.reddit.com/r/LocalLLaMA/comments/1ydln4h/
  171↑    57💬  r/LocalLLaMA  4h  Qwen 4 35B-A3B is awesome
       https://www.reddit.com/r/LocalLLaMA/comments/1ydp78j/
  565↑    53💬  r/LocalLLaMA  13h  Comments on Minimax 4.1from head if DevRel at Minimax 😳
       https://www.reddit.com/r/LocalLLaMA/comments/1yddrhk/
```

`lurk sub <name> [--sort hot|new|top|rising] [--time hour|day|week|month|year|all]
[--limit N] [--json]`. Defaults: `--sort hot --time week --limit 10`.

Search and sub read reddit's normal pages. Those render only a few posts until
scrolled, so lurk scrolls like a person, one screen at a time, up to 5 screens,
until it has `--limit` posts. They may still show fewer than `--limit`
(`--limit` is 1 to 100). Unknown numbers print as `?`. Ages go `now`, `Nm`,
`Nh`, `Nd`, `Nmo`, `Ny`.

### read

```sh
lurk read https://www.reddit.com/r/ClaudeCode/comments/1sly75z/firecrawl_reviews/ --top 2
```

```
r/ClaudeCode · u/5pmnyc · 8mo · 3↑ · 2 comments
Firecrawl Reviews?
https://www.reddit.com/r/ClaudeCode/comments/1sly75z/firecrawl_reviews/

<the post text, or the link for a link post>

── comments (top 2 of 2, by Reddit's order)
[5↑] u/Terrible-Lie-8263 · 8mo
  I used Firecrawl for a while and ended up switching to Riveter…
  [2↑] u/someone · 8mo
    replies are indented two spaces per level
  … 4 more replies
```

`lurk read <target> [--top N] [--depth N] [--max-chars N] [--json]`. Defaults:
`--top 20 --depth 3 --max-chars 1500`. The target is a post link (any reddit
host, with or without trailing slash or query), a path like
`/r/<sub>/comments/<id>/…`, or a bare post id such as `1sly75z`. Threads come
from reddit's `.json` view; when reddit refuses it, lurk reads the post page
instead.

Add `--json` to any of the three for structured output.

## Configuration

Optional, in `~/.config/lurk/config.toml`; every key has a default:

```toml
window = "background"          # "background" (default) or "visible"
chrome = "/path/to/chrome"     # default: discovered, see above
profile = "~/.local/share/lurk/profile"
pace_seconds = 3               # minimum gap between two reddit requests
```

Unknown keys and bad values are errors that name the file and the key. Every
command takes a global `--config <file>` to use another file.

### The window

Headless doesn't work: reddit blocks it. lurk always runs a real window.

- `visible`: a normal window.
- `background`: the window is moved off screen (`--class=lurk
  --window-position=-32000,-32000`). It is not minimized: a minimized page
  stops loading more posts when scrolled.

### macOS

macOS doesn't let a window sit fully off screen, and Chrome comes to the front
when it starts. So in `background` mode lurk starts Chrome without a window,
then opens one behind your other windows, without taking the focus, pushed left
until only a strip about 40 points wide stays on screen. A second Chrome icon
shows in the Dock while a command runs.

### Hyprland

Hyprland ignores window positions, so send the window to a silent special
workspace with a rule:

```
windowrule = workspace special:lurk silent, class:^(lurk)$
```

Chromium runs as a native Wayland app there and gets the class `lurk` from
`--class=lurk` in background mode, so the rule matches without XWayland. In
`visible` mode the window keeps the default class, so the rule doesn't hide
it, which is what you want.

## Pace

Before every command that talks to reddit, lurk waits until `pace_seconds`
have passed since the last request (kept in `~/.local/state/lurk/last-request`).
It fetches a few documents per command and never crawls.

## Exit codes

| Code | Meaning |
| ---- | ------- |
| 0 | ok |
| 1 | any error |
| 3 | reddit wants a human check: run `lurk login`, solve it in the window, close it |

Errors print as `lurk: <message>`, lowercase, in the first person.

## What lurk will never do

- Bypass reddit's protections: no captcha solving, no stealth patches, no
  fingerprint spoofing, no proxies. When reddit challenges, lurk stops and
  tells you to run `lurk login` and solve it yourself.
- Work at volume: no crawling, no pagination loops.
- Write anything: no posting, voting or commenting.
- Run headless.

## Troubleshooting

- `the profile is open in another browser`: close the other Chromium that uses
  lurk's profile, then try again.
- `you're not logged in yet`: run `lurk login`.
- Exit code 3: run `lurk login`.
