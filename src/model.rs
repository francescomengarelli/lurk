use crate::format::clip;
use anyhow::{Context, Result};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Post {
    pub id: String,
    pub title: String,
    pub subreddit: String,
    pub author: Option<String>,
    pub created: Option<Timestamp>,
    pub score: Option<i64>,
    pub comments: Option<u64>,
    pub url: String,
    pub link: Option<String>,
    pub body: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Comment {
    pub author: Option<String>,
    pub score: Option<i64>,
    pub created: Option<Timestamp>,
    pub body: String,
    pub replies: Vec<Comment>,
    pub more: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Thread {
    pub post: Post,
    pub comments: Vec<Comment>,
    pub more: u64,
}

#[derive(Deserialize)]
struct RawListing {
    data: RawListingData,
}

#[derive(Deserialize)]
struct RawListingData {
    #[serde(default)]
    children: Vec<RawChild>,
}

#[derive(Deserialize)]
struct RawChild {
    #[serde(default)]
    kind: String,
    #[serde(default)]
    data: serde_json::Value,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawPost {
    id: String,
    title: String,
    subreddit: String,
    author: Option<String>,
    created_utc: Option<f64>,
    score: Option<i64>,
    num_comments: Option<u64>,
    permalink: String,
    is_self: bool,
    url: Option<String>,
    selftext: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawComment {
    author: Option<String>,
    score: Option<i64>,
    created_utc: Option<f64>,
    body: String,
    replies: serde_json::Value,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawMore {
    count: u64,
    children: Vec<String>,
}

#[derive(Deserialize)]
struct RawSearchItem {
    id: String,
    title: String,
    subreddit: String,
    author: Option<String>,
    created: Option<Timestamp>,
    score: Option<i64>,
    comments: Option<u64>,
}

fn author(a: Option<String>) -> Option<String> {
    a.filter(|a| a != "[deleted]")
}

fn timestamp(secs: Option<f64>) -> Option<Timestamp> {
    Timestamp::from_millisecond((secs? * 1000.0) as i64).ok()
}

fn post(raw: RawPost) -> Post {
    let link = if raw.is_self {
        None
    } else {
        raw.url.filter(|u| !u.is_empty())
    };
    Post {
        url: format!("https://www.reddit.com{}", raw.permalink),
        id: raw.id,
        title: raw.title,
        subreddit: raw.subreddit,
        author: author(raw.author),
        created: timestamp(raw.created_utc),
        score: raw.score,
        comments: raw.num_comments,
        link,
        body: Some(raw.selftext).filter(|b| !b.trim().is_empty()),
    }
}

fn posts_of(listing: RawListing) -> Result<Vec<Post>> {
    listing
        .data
        .children
        .into_iter()
        .filter(|c| c.kind == "t3")
        .map(|c| Ok(post(serde_json::from_value(c.data)?)))
        .collect()
}

/// Reddit's `.json` listing; only the tests read it now that pages are scraped.
#[cfg(test)]
pub fn parse_listing(json: &str) -> Result<Vec<Post>> {
    let listing: RawListing =
        serde_json::from_str(json).context("i couldn't read reddit's answer as a list of posts")?;
    posts_of(listing).context("i couldn't read a post in reddit's answer")
}

/// Turns a listing's children into comments plus the count of hidden ones.
fn comments_of(children: Vec<RawChild>) -> Result<(Vec<Comment>, u64)> {
    let mut comments = Vec::new();
    let mut more = 0;
    for child in children {
        match child.kind.as_str() {
            "t1" => {
                let raw: RawComment = serde_json::from_value(child.data)?;
                let (replies, hidden) = match raw.replies {
                    serde_json::Value::Object(_) => {
                        let l: RawListing = serde_json::from_value(raw.replies)?;
                        comments_of(l.data.children)?
                    }
                    _ => (Vec::new(), 0),
                };
                comments.push(Comment {
                    author: author(raw.author),
                    score: raw.score,
                    created: timestamp(raw.created_utc),
                    body: raw.body,
                    replies,
                    more: hidden,
                });
            }
            "more" => {
                let m: RawMore = serde_json::from_value(child.data)?;
                more += if m.count > 0 {
                    m.count
                } else {
                    m.children.len() as u64
                };
            }
            _ => {}
        }
    }
    Ok((comments, more))
}

pub fn parse_thread(json: &str) -> Result<Thread> {
    const ERR: &str = "i couldn't read reddit's answer as a thread";
    let [post_listing, comment_listing]: [RawListing; 2] =
        serde_json::from_str(json).context(ERR)?;
    let post = posts_of(post_listing)
        .context(ERR)?
        .into_iter()
        .next()
        .with_context(|| format!("{ERR}: it has no post"))?;
    let (comments, more) = comments_of(comment_listing.data.children).context(ERR)?;
    Ok(Thread {
        post,
        comments,
        more,
    })
}

pub fn parse_search_items(json: &str) -> Result<Vec<Post>> {
    let items: Vec<RawSearchItem> =
        serde_json::from_str(json).context("i couldn't read the search results from the page")?;
    Ok(items
        .into_iter()
        .map(|i| {
            let id = i.id.strip_prefix("t3_").unwrap_or(&i.id).to_string();
            Post {
                url: format!("https://www.reddit.com/r/{}/comments/{id}/", i.subreddit),
                id,
                title: i.title,
                subreddit: i.subreddit,
                author: author(i.author),
                created: i.created,
                score: i.score,
                comments: i.comments,
                link: None,
                body: None,
            }
        })
        .collect())
}

/// Hidden comments under `c`, counting every visible descendant as one.
fn descendants(c: &Comment) -> u64 {
    c.more + c.replies.iter().map(|r| 1 + descendants(r)).sum::<u64>()
}

fn trim_comment(mut c: Comment, level: usize, depth: usize, max_chars: usize) -> Comment {
    c.body = clip(&c.body, max_chars);
    if level >= depth {
        c.more += c.replies.iter().map(|r| 1 + descendants(r)).sum::<u64>();
        c.replies.clear();
    } else {
        c.replies = c
            .replies
            .into_iter()
            .map(|r| trim_comment(r, level + 1, depth, max_chars))
            .collect();
    }
    c
}

pub fn trim(mut t: Thread, top: usize, depth: usize, max_chars: usize) -> Thread {
    t.more += t.comments.len().saturating_sub(top) as u64;
    t.comments.truncate(top);
    t.comments = t
        .comments
        .into_iter()
        .map(|c| trim_comment(c, 1, depth, max_chars))
        .collect();
    t.post.body = t.post.body.map(|b| clip(&b, max_chars));
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    const LISTING: &str = include_str!("../tests/fixtures/listing.json");
    const THREAD: &str = include_str!("../tests/fixtures/thread.json");
    const NESTED: &str = include_str!("../tests/fixtures/thread-nested.json");
    const SEARCH: &str = include_str!("../tests/fixtures/search-items.json");

    #[test]
    fn listing_fixture() {
        let posts = parse_listing(LISTING).unwrap();
        assert_eq!(posts.len(), 5);
        assert!(posts[0].title.starts_with("Qwen/Qwen4-35B-A3B"));
        assert_eq!(posts[0].score, Some(4407));
        assert!(posts[0].link.is_some());
        assert!(posts[4].body.is_some());
        assert_eq!(posts[4].link, None);
        assert_eq!(posts[4].id, "1ycr0wi");
        assert!(
            posts[4]
                .url
                .starts_with("https://www.reddit.com/r/LocalLLaMA/comments/1ycr0wi/")
        );
    }

    #[test]
    fn thread_fixture() {
        let t = parse_thread(THREAD).unwrap();
        assert_eq!(t.post.title, "Firecrawl Reviews?");
        assert_eq!(t.post.author.as_deref(), Some("5pmnyc"));
        assert_eq!(t.comments.len(), 2);
        assert_eq!(t.comments[0].author.as_deref(), Some("Terrible-Lie-8263"));
        assert_eq!(t.more, 0);
    }

    #[test]
    fn nested_fixture() {
        let t = parse_thread(NESTED).unwrap();
        assert!(t.post.link.is_some());
        assert_eq!(t.post.body, None);
        assert_eq!(t.more, 7);
        assert_eq!(t.comments.len(), 4);
        let deleted = &t.comments[1];
        assert_eq!(deleted.author, None);
        assert_eq!(deleted.body, "[removed]");
        assert!(deleted.replies.is_empty());
        let first = &t.comments[0];
        assert_eq!(first.more, 2);
        assert_eq!(first.replies.len(), 1);
        assert_eq!(first.replies[0].replies[0].body, "Third level.");
    }

    #[test]
    fn search_items_fixture() {
        let posts = parse_search_items(SEARCH).unwrap();
        assert_eq!(posts.len(), 3);
        assert_eq!(posts[0].id, "1sly75z");
        assert_eq!(
            posts[0].url,
            "https://www.reddit.com/r/ClaudeCode/comments/1sly75z/"
        );
        assert!(posts[0].created.is_some());
        assert_eq!(posts[2].score, None);
        assert_eq!(posts[2].comments, None);
    }

    #[test]
    fn trim_top_and_depth() {
        let t = parse_thread(NESTED).unwrap();
        let t = trim(t, 1, 1, 10_000);
        assert_eq!(t.comments.len(), 1);
        assert!(t.comments[0].replies.is_empty());
        // own stub 2 + bob 1 + carol 1
        assert_eq!(t.comments[0].more, 4);
        assert_eq!(t.more, 7 + 3);
    }

    #[test]
    fn trim_depth_two_counts_recursively() {
        let t = trim(parse_thread(NESTED).unwrap(), 10, 2, 10_000);
        let first = &t.comments[0];
        assert_eq!(first.replies.len(), 1);
        assert!(first.replies[0].replies.is_empty());
        assert_eq!(first.replies[0].more, 1);
        assert_eq!(first.more, 2);
        assert_eq!(t.more, 7);
    }

    #[test]
    fn trim_clips_bodies() {
        let t = trim(parse_thread(NESTED).unwrap(), 10, 5, 5);
        assert_eq!(t.comments[0].body, "Top c […]");
        assert!(t.post.body.is_none());
    }

    #[test]
    fn garbage_is_an_error() {
        assert!(parse_thread("<html>").is_err());
        assert!(parse_listing("{}").is_err());
    }
}
