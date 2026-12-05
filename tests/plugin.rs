use std::fs;
use std::path::Path;

const ALLOWED: [&str; 6] = [
    "name",
    "description",
    "license",
    "compatibility",
    "metadata",
    "allowed-tools",
];

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn skill_frontmatter_is_spec_only() {
    let mut seen = 0;
    for entry in fs::read_dir(root().join("skills")).expect("skills/ exists") {
        let dir = entry.unwrap().path();
        if !dir.is_dir() {
            continue;
        }
        let folder = dir.file_name().unwrap().to_str().unwrap().to_string();
        let text = fs::read_to_string(dir.join("SKILL.md")).expect("SKILL.md exists");
        let rest = text.strip_prefix("---\n").expect("starts with frontmatter");
        let (front, body) = rest.split_once("\n---\n").expect("frontmatter is closed");

        let mut name = None;
        let mut description = None;
        for line in front.lines() {
            if line.starts_with(' ') || line.trim().is_empty() {
                continue;
            }
            let (key, value) = line.split_once(':').expect("key: value");
            assert!(
                ALLOWED.contains(&key),
                "{folder}: key {key} is not in the spec"
            );
            match key {
                "name" => name = Some(value.trim().to_string()),
                "description" => description = Some(value.trim().to_string()),
                _ => {}
            }
        }
        assert_eq!(
            name.as_deref(),
            Some(folder.as_str()),
            "name matches folder"
        );
        let description = description.expect("description");
        assert!(!description.is_empty() && description.len() <= 1024);
        assert!(!text.contains("${CLAUDE_"), "{folder}: no client variables");
        assert!(!body.trim().is_empty());
        seen += 1;
    }
    assert!(seen > 0, "no skills found");
}

fn plugin_json() -> serde_json::Value {
    let text = fs::read_to_string(root().join("plugins/claude/.claude-plugin/plugin.json"))
        .expect("plugin.json exists");
    serde_json::from_str(&text).expect("plugin.json is json")
}

#[test]
fn plugin_version_matches_cargo() {
    assert_eq!(
        plugin_json()["version"].as_str(),
        Some(env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn plugin_skills_link_reaches_the_shared_skill() {
    assert!(root().join("plugins/claude/skills/lurk/SKILL.md").is_file());
}

#[test]
fn marketplace_points_at_the_plugin() {
    let text = fs::read_to_string(root().join(".claude-plugin/marketplace.json")).unwrap();
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(json["plugins"][0]["source"], "./plugins/claude");
}
