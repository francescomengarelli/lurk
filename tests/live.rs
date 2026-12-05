//! Live checks against Reddit through the real browser. Every test is
//! `#[ignore]`; run by hand, a few times at most:
//! `cargo test --test live -- --ignored --test-threads=1`.
//!
//! They use the profile at `LURK_LIVE_PROFILE` (default
//! `~/.local/share/playwright-profiles/reddit`) through a temp config, never
//! the real `~/.config/lurk`.

use assert_cmd::Command;
use std::path::PathBuf;

fn profile() -> PathBuf {
    std::env::var_os("LURK_LIVE_PROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| dirs_home().join(".local/share/playwright-profiles/reddit"))
}

fn dirs_home() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").expect("HOME is set"))
}

/// Runs `lurk --config <temp config> <args>` and returns its stdout.
fn lurk(args: &[&str]) -> String {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.toml");
    let profile = profile();
    std::fs::write(
        &config,
        format!(
            "profile = {:?}\npace_seconds = 10\nwindow = \"background\"\n",
            profile.display().to_string()
        ),
    )
    .unwrap();
    let out = Command::cargo_bin("lurk")
        .unwrap()
        .arg("--config")
        .arg(&config)
        .args(args)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        out.status.success(),
        "{args:?} exited {:?}\n{stdout}\n{}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr)
    );
    stdout
}

fn links(out: &str) -> usize {
    out.lines()
        .filter(|l| l.contains("https://www.reddit.com/"))
        .count()
}

#[test]
#[ignore]
fn live_read() {
    assert!(lurk(&["read", "1sly75z"]).contains("Firecrawl Reviews?"));
}

#[test]
#[ignore]
fn live_sub() {
    let out = lurk(&["sub", "LocalLLaMA", "--limit", "10"]);
    assert_eq!(links(&out), 10, "{out}");
}

#[test]
#[ignore]
fn live_search() {
    let out = lurk(&["search", "firecrawl", "--limit", "10"]);
    assert!(links(&out) >= 5, "{out}");
}

#[test]
#[ignore]
fn live_search_sub() {
    lurk(&["search", "firecrawl", "--sub", "LocalLLaMA"]);
}
