use crate::model::{Comment, Post, Thread};
use anyhow::Result;
use jiff::Timestamp;
use serde::Serialize;

/// Tidies `s` for compact output: trailing whitespace per line goes, runs of
/// blank lines become one, the ends are trimmed, and it is cut to `max`
/// characters (not bytes) with ` […]` appended when cut.
pub fn clip(s: &str, max: usize) -> String {
    let mut out = String::new();
    let mut blank = false;
    for line in s.lines() {
        let line = line.trim_end();
        if line.is_empty() {
            blank = true;
            continue;
        }
        if !out.is_empty() {
            out.push('\n');
            if blank {
                out.push('\n');
            }
        }
        blank = false;
        out.push_str(line);
    }
    let out = out.trim();
    match out.char_indices().nth(max) {
        Some((i, _)) => format!("{} […]", out[..i].trim_end()),
        None => out.to_string(),
    }
}

/// Compact age of `t` as seen from `now`; `?` when unknown.
pub fn age(t: Option<Timestamp>, now: Timestamp) -> String {
    let Some(t) = t else {
        return "?".into();
    };
    let secs = now.as_second().saturating_sub(t.as_second()).max(0);
    let days = secs / 86_400;
    match secs {
        0..60 => "now".into(),
        60..3_600 => format!("{}m", secs / 60),
        3_600..86_400 => format!("{}h", secs / 3_600),
        _ if days < 30 => format!("{days}d"),
        // 360-364 days would be 12mo: cap it below a year
        _ if days < 365 => format!("{}mo", (days / 30).min(11)),
        _ => format!("{}y", days / 365),
    }
}

fn num<T: std::fmt::Display>(n: Option<T>) -> String {
    n.map_or_else(|| "?".into(), |n| n.to_string())
}

/// One post per line, its link on the next.
pub fn posts(posts: &[Post], now: Timestamp) -> String {
    if posts.is_empty() {
        return "no posts.\n".into();
    }
    posts
        .iter()
        .map(|p| {
            format!(
                "{:>5}↑ {:>5}💬  r/{}  {}  {}\n       {}\n",
                num(p.score),
                num(p.comments),
                p.subreddit,
                age(p.created, now),
                p.title,
                p.url
            )
        })
        .collect()
}

fn indent(text: &str, spaces: usize) -> String {
    let pad = " ".repeat(spaces);
    text.lines()
        .map(|l| {
            if l.is_empty() {
                String::new()
            } else {
                format!("{pad}{l}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn comment(c: &Comment, level: usize, now: Timestamp, out: &mut String) {
    let pad = " ".repeat(2 * level);
    out.push_str(&format!(
        "{pad}[{}↑] u/{} · {}\n",
        num(c.score),
        c.author.as_deref().unwrap_or("[deleted]"),
        age(c.created, now)
    ));
    out.push_str(&indent(&c.body, 2 * (level + 1)));
    out.push('\n');
    for r in &c.replies {
        comment(r, level + 1, now, out);
    }
    if c.more > 0 {
        out.push_str(&format!("{pad}  … {} more replies\n", c.more));
    }
}

/// A post with its comment tree, as `lurk read` prints it.
pub fn thread(t: &Thread, now: Timestamp) -> String {
    let p = &t.post;
    let mut out = format!(
        "r/{} · u/{} · {} · {}↑ · {} comments\n{}\n{}\n",
        p.subreddit,
        p.author.as_deref().unwrap_or("[deleted]"),
        age(p.created, now),
        num(p.score),
        num(p.comments),
        p.title,
        p.url
    );
    if let Some(text) = p.body.as_deref().or(p.link.as_deref()) {
        out.push_str(&format!("\n{text}\n"));
    }
    out.push('\n');
    if t.comments.is_empty() && t.more == 0 {
        out.push_str("── no comments\n");
        return out;
    }
    let shown = t.comments.len() as u64;
    // the post page fallback knows no `more`: the post's own count is the total
    let total = (shown + t.more).max(p.comments.unwrap_or(0));
    out.push_str(&format!(
        "── comments (top {shown} of {total}, by Reddit's order)\n"
    ));
    for c in &t.comments {
        comment(c, 0, now, &mut out);
    }
    if t.more > 0 {
        out.push_str(&format!("… {} more replies\n", t.more));
    }
    out
}

/// Pretty-printed JSON of the normalized structs.
pub fn json<T: Serialize>(v: &T) -> Result<String> {
    Ok(serde_json::to_string_pretty(v)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{parse_search_items, parse_thread, trim};

    const NESTED: &str = include_str!("../tests/fixtures/thread-nested.json");
    const SEARCH: &str = include_str!("../tests/fixtures/search-items.json");

    fn now() -> Timestamp {
        "2026-12-05T22:00:00Z".parse().unwrap()
    }

    fn ago(secs: i64) -> Option<Timestamp> {
        Some(Timestamp::from_second(now().as_second() - secs).unwrap())
    }

    #[test]
    fn age_buckets() {
        let d = 86_400;
        assert_eq!(age(ago(30), now()), "now");
        assert_eq!(age(ago(300), now()), "5m");
        assert_eq!(age(ago(3 * 3_600), now()), "3h");
        assert_eq!(age(ago(2 * d), now()), "2d");
        assert_eq!(age(ago(45 * d), now()), "1mo");
        assert_eq!(age(ago(359 * d), now()), "11mo");
        assert_eq!(age(ago(364 * d), now()), "11mo", "never 12mo");
        assert_eq!(age(ago(365 * d), now()), "1y");
        assert_eq!(age(ago(400 * d), now()), "1y");
        assert_eq!(age(None, now()), "?");
    }

    #[test]
    fn posts_layout() {
        let mut ps = parse_search_items(SEARCH).unwrap();
        assert_eq!(
            posts(&ps[..1], now()),
            "    1↑    10💬  r/ClaudeCode  7mo  Firecrawl Reviews?\n       https://www.reddit.com/r/ClaudeCode/comments/1sly75z/\n"
        );
        ps[0].score = None;
        assert!(posts(&ps[..1], now()).starts_with("    ?↑"));
    }

    #[test]
    fn thread_layout() {
        let t = trim(parse_thread(NESTED).unwrap(), 20, 3, 1500);
        let out = thread(&t, now());
        assert!(out.contains("u/[deleted]"));
        assert!(out.contains("\n  [removed]\n"));
        assert!(out.contains("\n  [20↑] u/bob · "));
        assert!(out.contains("\n    [5↑] u/carol · "));
        assert!(out.contains("\n      Third level.\n"));
        assert!(out.contains("\n  … 2 more replies\n"));
        assert!(out.contains("\n… 7 more replies\n"));
        assert_eq!(out.matches("more replies").count(), 2);
        assert!(out.contains("── comments (top 4 of 11, by Reddit's order)\n[50↑] u/alice · "));
    }

    /// The post page fallback shows only what loaded, with no `more` count:
    /// the header takes the post's own comment count when that is larger.
    #[test]
    fn comments_total_uses_the_post_count_when_larger() {
        let mut t = trim(parse_thread(NESTED).unwrap(), 20, 3, 1500);
        t.more = 0;
        t.post.comments = Some(250);
        assert!(thread(&t, now()).contains("── comments (top 4 of 250, by Reddit's order)\n"));
        t.post.comments = Some(2);
        assert!(thread(&t, now()).contains("── comments (top 4 of 4, by Reddit's order)\n"));
        t.post.comments = None;
        assert!(thread(&t, now()).contains("── comments (top 4 of 4, by Reddit's order)\n"));
    }

    #[test]
    fn empty_cases() {
        assert_eq!(posts(&[], now()), "no posts.\n");
        let mut t = parse_thread(NESTED).unwrap();
        t.comments.clear();
        t.more = 0;
        assert!(thread(&t, now()).contains("── no comments"));
    }

    #[test]
    fn json_is_pretty() {
        let ps = parse_search_items(SEARCH).unwrap();
        let s = json(&ps).unwrap();
        assert!(s.contains("\n    \"id\": \"1sly75z\""));
    }

    #[test]
    fn clip_unicode() {
        assert_eq!(clip("ciao 👋🏽 世界", 6), "ciao 👋 […]");
        assert_eq!(clip("a\n\n\n\nb  \n", 100), "a\n\nb");
        assert_eq!(clip("abc", 3), "abc");
        assert_eq!(clip("abc def", 4), "abc […]");
    }
}
