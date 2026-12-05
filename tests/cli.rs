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

/// Without a chrome, lurk fails before taking its pace turn: nothing is
/// written to the state folder. (Not on macOS, where an installed Chrome
/// would be found and launched.)
#[cfg(not(target_os = "macos"))]
#[test]
fn missing_chrome_fails_before_pacing() {
    let dir = tempfile::tempdir().unwrap();
    let profile = dir.path().join("profile");
    std::fs::create_dir(&profile).unwrap();
    let config = dir.path().join("config.toml");
    std::fs::write(
        &config,
        format!("profile = {:?}\n", profile.display().to_string()),
    )
    .unwrap();
    lurk()
        .env("HOME", dir.path())
        .env("PATH", dir.path().join("no-bin"))
        .arg("--config")
        .arg(config)
        .args(["sub", "rust"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("couldn't find chrome"));
    assert!(!dir.path().join(".local/state/lurk/last-request").exists());
}

/// The profile lock is checked after the pace turn, right before launching:
/// a parallel run that held the profile while this one waited is caught.
#[test]
fn profile_lock_is_checked_after_pacing() {
    let dir = tempfile::tempdir().unwrap();
    let profile = dir.path().join("profile");
    std::fs::create_dir(&profile).unwrap();
    let me = std::process::id();
    std::os::unix::fs::symlink(format!("host-{me}"), profile.join("SingletonLock")).unwrap();
    let config = dir.path().join("config.toml");
    std::fs::write(
        &config,
        format!(
            "profile = {:?}\nchrome = \"/nonexistent/chrome\"\npace_seconds = 0\n",
            profile.display().to_string()
        ),
    )
    .unwrap();
    lurk()
        .env("HOME", dir.path())
        .arg("--config")
        .arg(config)
        .args(["sub", "rust"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains(format!(
            "the profile is open in another browser (pid {me})"
        )));
    assert!(dir.path().join(".local/state/lurk/last-request").exists());
}
