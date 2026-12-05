use anyhow::{Result, bail};

/// Turns a post link, path or bare id into a lowercase base36 post id.
#[allow(dead_code)] // used from task 7
pub fn post_id(target: &str) -> Result<String> {
    let input = target.trim();
    if let Some(id) = bare_id(input).or_else(|| id_from_link(input)) {
        return Ok(id);
    }
    bail!("i couldn't find a post in '{input}': give me a post link or id")
}

fn bare_id(s: &str) -> Option<String> {
    let lower = s.to_ascii_lowercase();
    let id = lower.strip_prefix("t3_").unwrap_or(&lower);
    let ok = (4..=10).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_digit() || b.is_ascii_lowercase());
    ok.then(|| id.to_string())
}

fn id_from_link(s: &str) -> Option<String> {
    let rest = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"));
    let path = if rest.is_none() && s.starts_with("/r/") {
        s
    } else {
        let rest = rest.unwrap_or(s);
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (host, path) = rest.split_at(end);
        let host = host.rsplit('@').next().unwrap_or(host);
        let host = host.split(':').next().unwrap_or(host).to_ascii_lowercase();
        if host != "reddit.com" && !host.ends_with(".reddit.com") {
            return None;
        }
        path
    };
    let path = path.split(['?', '#']).next().unwrap_or(path);
    let mut segments = path.split('/').filter(|s| !s.is_empty());
    let mut rest = segments.clone();
    // skip `r/<sub>` so a subreddit named "comments" isn't mistaken for the marker
    if rest.next().is_some_and(|s| s.eq_ignore_ascii_case("r")) {
        rest.next();
        segments = rest;
    }
    segments.find(|s| s.eq_ignore_ascii_case("comments"))?;
    bare_id(segments.next()?)
}

/// Accepts `x`, `r/x` and `/r/x/`; returns the bare name with its case kept.
#[allow(dead_code)] // used from task 7
pub fn subreddit(name: &str) -> Result<String> {
    let trimmed = name.trim().trim_matches('/');
    let bare = trimmed.strip_prefix("r/").unwrap_or(trimmed);
    let ok = (2..=21).contains(&bare.len())
        && bare.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    if !ok {
        bail!("i couldn't use '{name}' as a subreddit: give me a name like rust or r/rust");
    }
    Ok(bare.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn post_id_accepts_every_spelling() {
        for input in [
            "https://www.reddit.com/r/ClaudeCode/comments/1sly75z/firecrawl_reviews/",
            "https://old.reddit.com/r/ClaudeCode/comments/1sly75z/",
            "https://np.reddit.com/r/x/comments/1sly75z/t/?utm=1#c",
            "reddit.com/r/x/comments/1sly75z",
            "/r/x/comments/1sly75z/t",
            "1sly75z",
            "t3_1sly75z",
            "1SLY75Z",
            " 1sly75z ",
        ] {
            assert_eq!(post_id(input).unwrap(), "1sly75z", "{input}");
        }
    }

    #[test]
    fn post_id_ignores_subreddit_named_comments() {
        for input in [
            "https://www.reddit.com/r/comments/comments/1sly75z/title",
            "/r/comments/comments/1sly75z",
        ] {
            assert_eq!(post_id(input).unwrap(), "1sly75z", "{input}");
        }
    }

    #[test]
    fn post_id_rejects_junk() {
        for input in [
            "https://example.com/r/x/comments/1sly75z",
            "https://www.reddit.com/r/x/",
            "not an id!",
            "",
        ] {
            let err = post_id(input).unwrap_err().to_string();
            assert!(err.contains("post link or id"), "{input}: {err}");
        }
    }

    #[test]
    fn subreddit_forms() {
        for input in ["LocalLLaMA", "r/LocalLLaMA", "/r/LocalLLaMA/"] {
            assert_eq!(subreddit(input).unwrap(), "LocalLLaMA", "{input}");
        }
        for input in ["a", "has space", &"x".repeat(22)] {
            assert!(subreddit(input).is_err(), "{input}");
        }
    }
}
