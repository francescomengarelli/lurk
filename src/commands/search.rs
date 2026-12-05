use anyhow::Result;
use jiff::Timestamp;

use crate::cli::{SearchSort, Time};
use crate::format;
use crate::model::parse_search_items;
use crate::reddit::{Reddit, search_page_path};

#[allow(clippy::too_many_arguments)]
pub fn run(
    r: &mut dyn Reddit,
    query: &str,
    sub: Option<&str>,
    sort: SearchSort,
    time: Time,
    limit: u8,
    json: bool,
    now: Timestamp,
) -> Result<String> {
    let path = search_page_path(query, sub, sort, time);
    let mut posts = parse_search_items(&r.search_page(&path, limit as usize)?)?;
    posts.truncate(limit as usize);
    if json {
        format::json(&posts)
    } else {
        Ok(format::posts(&posts, now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::{FakeReddit, Kind};
    use crate::reddit::Challenge;

    const ITEMS: &str = include_str!("../../tests/fixtures/search-items.json");

    fn fake() -> FakeReddit {
        let mut f = FakeReddit::new();
        f.search = Ok(ITEMS.into());
        f
    }

    fn run_with(f: &mut FakeReddit, limit: u8) -> Result<String> {
        run(
            f,
            "firecrawl",
            None,
            SearchSort::Relevance,
            Time::All,
            limit,
            false,
            Timestamp::now(),
        )
    }

    #[test]
    fn search_formats_items() {
        let mut f = fake();
        let now = Timestamp::now();
        let out = run(
            &mut f,
            "firecrawl",
            None,
            SearchSort::Relevance,
            Time::All,
            10,
            false,
            now,
        )
        .unwrap();
        assert_eq!(out, format::posts(&parse_search_items(ITEMS).unwrap(), now));
        assert_eq!(
            f.calls,
            ["/search/?q=firecrawl&type=posts&sort=relevance&t=all"]
        );
    }

    #[test]
    fn search_limit_truncates() {
        let out = run_with(&mut fake(), 2).unwrap();
        assert_eq!(out.matches("https://www.reddit.com/").count(), 2);
    }

    #[test]
    fn search_json_is_a_list() {
        let out = run(
            &mut fake(),
            "x",
            None,
            SearchSort::Top,
            Time::Day,
            10,
            true,
            Timestamp::now(),
        )
        .unwrap();
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert!(v.as_array().is_some_and(|a| !a.is_empty()));
    }

    #[test]
    fn challenge_propagates() {
        let mut f = fake();
        f.search = Err(Kind::Challenge);
        let err = run_with(&mut f, 10).unwrap_err();
        assert!(err.chain().any(|e| e.is::<Challenge>()));
    }
}
