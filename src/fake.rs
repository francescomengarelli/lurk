//! A scripted `Reddit` for the command tests.

use anyhow::{Result, bail};
use std::collections::HashMap;

use crate::reddit::{Challenge, Forbidden, NotFound, Reddit};

/// How a scripted answer fails.
#[derive(Clone, Copy)]
pub enum Kind {
    Challenge,
    NotFound,
    Forbidden,
}

impl Kind {
    fn error(self) -> anyhow::Error {
        match self {
            Kind::Challenge => anyhow::Error::new(Challenge),
            Kind::NotFound => anyhow::Error::new(NotFound),
            Kind::Forbidden => anyhow::Error::new(Forbidden),
        }
    }
}

/// Answers `json` by path (unknown paths fail), each page method with its own
/// scripted result, and records every call as the path it was given.
pub struct FakeReddit {
    pub json: HashMap<String, Result<String, Kind>>,
    pub search: Result<String, Kind>,
    pub listing: Result<String, Kind>,
    pub thread_page: Result<String, Kind>,
    pub calls: Vec<String>,
}

impl FakeReddit {
    pub fn new() -> FakeReddit {
        FakeReddit {
            json: HashMap::new(),
            search: Err(Kind::NotFound),
            listing: Err(Kind::NotFound),
            thread_page: Err(Kind::NotFound),
            calls: Vec::new(),
        }
    }

    fn answer(&mut self, path: &str, r: Result<String, Kind>) -> Result<String> {
        self.calls.push(path.to_string());
        r.map_err(Kind::error)
    }
}

impl Reddit for FakeReddit {
    fn json(&mut self, path: &str) -> Result<String> {
        match self.json.get(path).cloned() {
            Some(r) => self.answer(path, r),
            None => {
                self.calls.push(path.to_string());
                bail!("the fake has no answer for {path}")
            }
        }
    }

    fn search_page(&mut self, path: &str, _limit: usize) -> Result<String> {
        let r = self.search.clone();
        self.answer(path, r)
    }

    fn listing_page(&mut self, path: &str, _limit: usize) -> Result<String> {
        let r = self.listing.clone();
        self.answer(path, r)
    }

    fn thread_page(&mut self, path: &str) -> Result<String> {
        let r = self.thread_page.clone();
        self.answer(path, r)
    }
}
