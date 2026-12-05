use anyhow::Result;
use std::fmt;

use crate::cli::{SearchSort, SubSort, Time};

/// Where Reddit documents come from: the browser, or a fake in tests.
/// Paths start with `/`; the page methods return `parse_search_items` JSON,
/// `thread_page` returns Reddit-shaped thread JSON for `parse_thread`.
pub trait Reddit {
    /// The body of a `.json` view.
    fn json(&mut self, path: &str) -> Result<String>;
    /// The posts on a search page, scrolling for up to `limit` of them.
    fn search_page(&mut self, path: &str, limit: usize) -> Result<String>;
    /// The posts on a subreddit page, scrolling for up to `limit` of them.
    fn listing_page(&mut self, path: &str, limit: usize) -> Result<String>;
    /// A post page read into thread JSON.
    fn thread_page(&mut self, path: &str) -> Result<String>;
}

/// Thread JSON for post `id`: the `.json` view, or the post page when
/// Reddit refuses the `.json` view.
pub fn thread(reddit: &mut dyn Reddit, id: &str, depth: usize) -> Result<String> {
    match reddit.json(&thread_path(id, depth)) {
        Err(e) if e.is::<Forbidden>() => reddit.thread_page(&thread_page_path(id)),
        other => other,
    }
}

/// Reddit is challenging or blocking; the command exits with 3.
#[derive(Debug)]
pub struct Challenge;

impl fmt::Display for Challenge {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(
            "reddit wants to check you're human. run `lurk login`, solve it in the window, then close the window.",
        )
    }
}

impl std::error::Error for Challenge {}

/// Reddit answered 404.
#[derive(Debug)]
pub struct NotFound;

impl fmt::Display for NotFound {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("not found")
    }
}

impl std::error::Error for NotFound {}

/// Reddit answered 403 to a `.json` view; pages may still load.
#[derive(Debug)]
pub struct Forbidden;

impl fmt::Display for Forbidden {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("reddit refused the request (403)")
    }
}

impl std::error::Error for Forbidden {}

/// Percent-encodes everything outside `A-Z a-z 0-9 - _ . ~`.
pub fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

pub fn thread_path(id: &str, depth: usize) -> String {
    format!(
        "/comments/{id}.json?raw_json=1&limit=200&depth={}",
        depth + 1
    )
}

pub fn thread_page_path(id: &str) -> String {
    format!("/comments/{id}/")
}

pub fn listing_page_path(sub: &str, sort: SubSort, time: Time) -> String {
    let mut path = format!("/r/{sub}/{}/", sort.as_str());
    if matches!(sort, SubSort::Top) {
        path.push_str(&format!("?t={}", time.as_str()));
    }
    path
}

pub fn search_page_path(query: &str, sub: Option<&str>, sort: SearchSort, time: Time) -> String {
    let q = encode(query);
    let (sort, time) = (sort.as_str(), time.as_str());
    match sub {
        Some(sub) => {
            format!("/r/{sub}/search/?q={q}&restrict_sr=1&type=posts&sort={sort}&t={time}")
        }
        None => format!("/search/?q={q}&type=posts&sort={sort}&t={time}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::{FakeReddit, Kind};

    #[test]
    fn encode_query() {
        assert_eq!(encode("qwen 4 & co/ü"), "qwen%204%20%26%20co%2F%C3%BC");
    }

    #[test]
    fn paths_match_spec() {
        assert_eq!(
            thread_path("abc", 3),
            "/comments/abc.json?raw_json=1&limit=200&depth=4"
        );
        assert_eq!(thread_page_path("abc"), "/comments/abc/");
        assert_eq!(
            listing_page_path("rust", SubSort::Top, Time::Week),
            "/r/rust/top/?t=week"
        );
        assert_eq!(
            listing_page_path("rust", SubSort::Hot, Time::Week),
            "/r/rust/hot/"
        );
        assert_eq!(
            search_page_path("a b", Some("rust"), SearchSort::New, Time::All),
            "/r/rust/search/?q=a%20b&restrict_sr=1&type=posts&sort=new&t=all"
        );
        assert_eq!(
            search_page_path("a b", None, SearchSort::Top, Time::Day),
            "/search/?q=a%20b&type=posts&sort=top&t=day"
        );
    }

    fn fake(json: Result<String, Kind>) -> FakeReddit {
        let mut f = FakeReddit::new();
        f.json.insert(thread_path("abc", 3), json);
        f.thread_page = Ok("page".into());
        f
    }

    #[test]
    fn thread_falls_back_to_the_page_on_403_only() {
        let mut ok = fake(Ok("json".into()));
        assert_eq!(thread(&mut ok, "abc", 3).unwrap(), "json");
        assert_eq!(ok.calls.len(), 1);

        let mut refused = fake(Err(Kind::Forbidden));
        assert_eq!(thread(&mut refused, "abc", 3).unwrap(), "page");
        assert_eq!(refused.calls.last().unwrap(), "/comments/abc/");

        let mut missing = fake(Err(Kind::NotFound));
        assert!(thread(&mut missing, "abc", 3).unwrap_err().is::<NotFound>());
        assert_eq!(missing.calls.len(), 1);
    }
}
