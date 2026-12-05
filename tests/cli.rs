use assert_cmd::Command;
use predicates::prelude::*;

fn lurk() -> Command {
    Command::cargo_bin("lurk").unwrap()
}

#[test]
fn help_lists_commands() {
    lurk()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("search"))
        .stdout(predicate::str::contains("read"))
        .stdout(predicate::str::contains("sub"))
        .stdout(predicate::str::contains("login"));
}

#[test]
fn limit_out_of_range_fails() {
    lurk()
        .args(["search", "x", "--limit", "0"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("limit"));
}

/// Runs lurk on a config file in a temp dir, so the real one is never read.
fn lurk_isolated(dir: &tempfile::TempDir) -> Command {
    let config = dir.path().join("config.toml");
    std::fs::write(
        &config,
        format!(
            "profile = {:?}\n",
            dir.path().join("no-profile").display().to_string()
        ),
    )
    .unwrap();
    let mut cmd = lurk();
    cmd.env("HOME", dir.path()).arg("--config").arg(config);
    cmd
}

fn fails_fast(args: &[&str], needle: &str) {
    let dir = tempfile::tempdir().unwrap();
    let start = std::time::Instant::now();
    lurk_isolated(&dir)
        .args(args)
        .assert()
        .code(1)
        .stderr(predicate::str::contains(needle));
    assert!(start.elapsed() < std::time::Duration::from_secs(2));
}

#[test]
fn read_bad_target_fails_fast() {
    fails_fast(&["read", "https://example.com/x"], "post link or id");
}

#[test]
fn sub_bad_name_fails_fast() {
    fails_fast(&["sub", "has space"], "subreddit");
}

#[test]
fn search_bad_sub_fails_fast() {
    fails_fast(&["search", "x", "--sub", "has space"], "subreddit");
}

#[test]
fn missing_profile_says_to_log_in() {
    let dir = tempfile::tempdir().unwrap();
    lurk_isolated(&dir)
        .args(["read", "1sly75z"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("lurk login"));
}
