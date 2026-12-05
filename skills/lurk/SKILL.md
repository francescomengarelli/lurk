---
name: lurk
description: Read and search Reddit with the lurk command line tool, which drives a real logged-in browser and prints compact text. Use when the user shares a Reddit link, names a subreddit or r/ community, asks what Reddit thinks of something, or asks to search Reddit, find a thread, or see what's new in a subreddit.
---

# Reading Reddit with lurk

Use `lurk` for anything on Reddit. Web search and fetch tools are blocked by Reddit, so don't try them for reddit.com links or Reddit content.

If `lurk` isn't installed, ask the person whether to install it, and only once they agree run:

```sh
curl -fsSL https://get.mengarelli.eu/lurk | sh
```

lurk only reads. It never posts, votes or comments.

## Commands

- `lurk search "<query>"` finds threads. Add `--sub <name>` to stay in one subreddit, `--sort relevance|top|new|comments`, `--time hour|day|week|month|year|all`.
- `lurk read <link>` prints a thread with its top comments. The link can be a full Reddit URL, a `/r/<sub>/comments/<id>/...` path or a bare post id. Read the one to three most relevant threads, not every result.
- `lurk sub <name>` lists a subreddit's posts, for "what's new in r/x". Add `--sort hot|new|top|rising` and `--time ...`.

Each search or sub result is one line (votes, comments, subreddit, age, title) followed by the thread link.

## Keep it light

- The defaults are tuned to fit in context. Raise `--limit` (search, sub) or `--top`, `--depth` and `--max-chars` (read) only when the answer needs more.
- Use `--json` only when you need to process the output with code.
- A handful of commands per question is plenty. Don't loop over many threads: lurk spaces its requests on purpose and is not for crawling.
- Run lurk commands one at a time, never in parallel: they share one browser profile. If lurk says the profile is open in another browser, wait for the other lurk command to finish, then run it again.

## When Reddit asks for a check

If lurk exits with code 3, or says it isn't logged in, Reddit wants a human. Stop there. Ask the person to run `lurk login`, solve the check in the window that opens and close it, then run the command again once they say it's done. Don't retry on your own and don't look for a way around it.

## Answering

Cite the thread links you used, and say which posts and comments a claim comes from. If a search returns fewer posts than asked for, say so rather than filling the gap from memory.
