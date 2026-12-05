use anyhow::{Result, anyhow};
use jiff::Timestamp;

use crate::cli::{SubSort, Time};
use crate::format;
use crate::model::parse_search_items;
use crate::reddit::{NotFound, Reddit, listing_page_path};

pub fn run(
    r: &mut dyn Reddit,
    name: &str,
    sort: SubSort,
    time: Time,
    limit: u8,
    json: bool,
    now: Timestamp,
) -> Result<String> {
    let path = listing_page_path(name, sort, time);
    let page = r.listing_page(&path, limit as usize).map_err(|e| {
        if e.is::<NotFound>() {
            anyhow!("there's no r/{name}.")
        } else {
            e
        }
    })?;
    let mut posts = parse_search_items(&page)?;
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

    const ITEMS: &str = include_str!("../../tests/fixtures/search-items.json");

    #[test]
    fn sub_formats_listing() {
        let mut f = FakeReddit::new();
        f.listing = Ok(ITEMS.into());
        let now = Timestamp::now();
        let out = run(
            &mut f,
            "LocalLLaMA",
            SubSort::Hot,
            Time::Week,
            10,
            false,
            now,
        )
        .unwrap();
        assert_eq!(out, format::posts(&parse_search_items(ITEMS).unwrap(), now));
        assert_eq!(
            f.calls,
            [listing_page_path("LocalLLaMA", SubSort::Hot, Time::Week)]
        );
    }

    #[test]
    fn sub_limit_truncates() {
        let mut f = FakeReddit::new();
        f.listing = Ok(ITEMS.into());
        let out = run(
            &mut f,
            "x1",
            SubSort::New,
            Time::Week,
            1,
            false,
            Timestamp::now(),
        )
        .unwrap();
        assert_eq!(out.matches("https://www.reddit.com/").count(), 1);
    }

    #[test]
    fn sub_not_found() {
        let mut f = FakeReddit::new();
        f.listing = Err(Kind::NotFound);
        let err = run(
            &mut f,
            "nope",
            SubSort::Hot,
            Time::Week,
            10,
            false,
            Timestamp::now(),
        )
        .unwrap_err();
        assert_eq!(err.to_string(), "there's no r/nope.");
    }
}
