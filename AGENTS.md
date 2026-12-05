# lurk

Rust CLI that reads and searches Reddit through a headed, logged-in Chromium,
for a person and for their agent. Design: `docs/design.md`.

## Before committing

```sh
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
```

All three must be clean.

## Rules

- Tests never hit the network, never launch a browser and never touch the real
  `~/.config/lurk`, `~/.local/share/lurk` or `~/.local/state/lurk`: use temp
  homes and `FakeReddit`. `tests/live.rs` is `#[ignore]` throughout and is run
  by hand: `cargo test --test live -- --ignored --test-threads=1`.
- Error voice: lowercase, first person ("i couldn't ..."), printed as
  `lurk: <msg>`. Exit codes: `0` ok, `1` error, `3` Reddit is challenging or
  blocking.
- Never bypass Reddit's protections: no stealth flags, no captcha solving, no
  fingerprint changes, no proxies. When Reddit challenges, stop and tell the
  person to run `lurk login`.
- Commit messages: `type(scope): subject` (feat, fix, chore, docs, test),
  then a one-paragraph description. Docs and behaviour go in separate commits.
- Releases: `just bump patch|minor|major "message"` bumps the version, commits
  and tags; pushing the tag builds the release assets that `install.sh` and
  `lurk self-upgrade` download.
- Plugin: any change to `skills/`, `plugins/` or the CLI's behaviour bumps the
  version with `just bump`, which bumps the crate and
  `plugins/claude/.claude-plugin/plugin.json` together (patch for wording and
  fixes, minor for new commands; while 0.x, breaking changes bump minor). A
  release reaches `main` only through a GitHub PR, never a local merge or a
  direct push. "Push", "deploy", "ship" or "release" mean: push the branch to
  `origin`, `gh pr create --base main`, `gh pr merge --merge --delete-branch`,
  `git pull --ff-only origin main`, then push the tag. Agents run the whole
  flow without asking again once the user says one of those words. Details in
  `docs/agents/plugin.md`.
