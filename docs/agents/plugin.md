# The Claude plugin

The `lurk` skill is provider-agnostic and lives in `skills/lurk/SKILL.md`.
`plugins/claude/` is a thin adapter beside it: `.claude-plugin/plugin.json`
and a `skills` symlink to `../../skills`, so there is one copy of the skill.
`.claude-plugin/marketplace.json` makes the repo a marketplace
(`source: ./plugins/claude`). Another provider later gets its own
`plugins/<provider>/` pointing at the same `skills/`; never fork the skill.

## Skill rules

- Frontmatter uses only the spec's keys: `name`, `description`, `license`,
  `compatibility`, `metadata`, `allowed-tools`. `tests/plugin.rs` checks this.
- No Claude-only features, no `${CLAUDE_*}` variables, tools named by purpose
  ("web search", "fetch"), not by a client's tool name.
- Never suggest anything that gets around Reddit's checks. On exit code 3 the
  agent stops and asks the person to run `lurk login`.
- No `icon` in `plugin.json`: only the public directory reads it, and
  claude.ai's org sync strips it with a warning.

## Releasing

Claude Code and claude.ai update an installed plugin only when a version bump
reaches `main` through a merged GitHub PR. A bump merged locally and pushed is
never seen.

1. Branch off `main`, make the change, and run `just bump patch|minor|major
   "message"`. It bumps `Cargo.toml` and `plugin.json` together (the plugin
   follows the crate; `tests/plugin.rs` checks they match), commits and tags.
   While 0.x, breaking changes bump minor.
2. `git push -u origin <branch>`, then `gh pr create --base main`.
3. `gh pr merge --merge --delete-branch`, then `git pull --ff-only origin main`.
4. Push the tag: `git push origin v<version>`. That builds the release assets
   that `install.sh` and `lurk self-upgrade` download.

Agents run the whole flow without asking again once the user says "push",
"deploy", "ship" or "release".

## Getting it to people

- Claude Code: `/plugin marketplace add francescomengarelli/lurk`, then
  `/plugin install lurk@lurk`.
- claude.ai and Claude Desktop: `sh scripts/plugin-zip.sh` (needs `bsdtar`)
  writes `dist/lurk-claude-plugin.zip`; upload it under Customize > Plugins.
- Check: `claude plugin validate plugins/claude` and
  `claude plugin validate .`. The symlink warning is expected: installs from a
  git marketplace copy the link, and the zip script follows it.
