use anyhow::{Result, anyhow};
use jiff::Timestamp;

use crate::format;
use crate::model::{parse_thread, trim};
use crate::reddit::{self, NotFound, Reddit};
use crate::target::post_id;

pub fn run(
    r: &mut dyn Reddit,
    target: &str,
    top: usize,
    depth: usize,
    max_chars: usize,
    json: bool,
    now: Timestamp,
) -> Result<String> {
    let id = post_id(target)?;
    let raw = reddit::thread(r, &id, depth).map_err(|e| {
        if e.is::<NotFound>() {
            anyhow!("reddit has no post {id}.")
        } else {
            e
        }
    })?;
    let thread = trim(parse_thread(&raw)?, top, depth, max_chars);
    if json {
        format::json(&thread)
    } else {
        Ok(format::thread(&thread, now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::{FakeReddit, Kind};
    use crate::reddit::{Challenge, thread_path};

    const THREAD: &str = include_str!("../../tests/fixtures/thread.json");

    fn fake(depth: usize) -> FakeReddit {
        let mut f = FakeReddit::new();
        f.json
            .insert(thread_path("1sly75z", depth), Ok(THREAD.into()));
        f
    }

    fn read(f: &mut FakeReddit, json: bool) -> Result<String> {
        run(f, "1sly75z", 20, 3, 1500, json, Timestamp::now())
    }

    #[test]
    fn read_requests_thread_path() {
        let mut f = fake(3);
        let out = read(&mut f, false).unwrap();
        assert_eq!(f.calls, [thread_path("1sly75z", 3)]);
        assert!(out.contains("Firecrawl Reviews?"), "{out}");
    }

    #[test]
    fn read_json_is_trimmed_struct() {
        let out = read(&mut fake(3), true).unwrap();
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["post"]["title"], "Firecrawl Reviews?");
    }

    #[test]
    fn read_not_found() {
        let mut f = FakeReddit::new();
        f.json
            .insert(thread_path("1sly75z", 3), Err(Kind::NotFound));
        let err = read(&mut f, false).unwrap_err();
        assert_eq!(err.to_string(), "reddit has no post 1sly75z.");
    }

    #[test]
    fn read_falls_back_to_the_post_page_on_403() {
        let mut f = FakeReddit::new();
        f.json
            .insert(thread_path("1sly75z", 3), Err(Kind::Forbidden));
        f.thread_page = Ok(THREAD.into());
        let out = read(&mut f, false).unwrap();
        assert!(out.contains("Firecrawl Reviews?"));
        assert_eq!(f.calls.last().unwrap(), "/comments/1sly75z/");
    }

    #[test]
    fn challenge_propagates() {
        let mut f = FakeReddit::new();
        f.json
            .insert(thread_path("1sly75z", 3), Err(Kind::Challenge));
        let err = read(&mut f, false).unwrap_err();
        assert!(err.chain().any(|e| e.is::<Challenge>()));
    }

    #[test]
    fn bad_target_never_calls_reddit() {
        let mut f = fake(3);
        assert!(
            run(
                &mut f,
                "https://example.com/x",
                20,
                3,
                1500,
                false,
                Timestamp::now()
            )
            .is_err()
        );
        assert!(f.calls.is_empty());
    }
}
