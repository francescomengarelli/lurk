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
