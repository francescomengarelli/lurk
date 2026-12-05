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
- TODO(task 9): plugin rule from the `plugin-packaging` skill (the `lurk` skill
  and plugin ship from this repo; releases only through a PR that bumps the
  version).
