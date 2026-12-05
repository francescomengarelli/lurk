use crate::cli::{SearchSort, SubSort, Time};

/// Percent-encodes everything outside `A-Z a-z 0-9 - _ . ~`.
#[allow(dead_code)] // used from task 7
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

#[allow(dead_code)] // used from task 7
pub fn thread_path(id: &str, depth: usize) -> String {
    format!(
        "/comments/{id}.json?raw_json=1&limit=200&depth={}",
        depth + 1
    )
}

#[allow(dead_code)] // used from task 7
pub fn listing_path(sub: &str, sort: SubSort, time: Time, limit: u8) -> String {
    let mut path = format!("/r/{sub}/{}.json?raw_json=1&limit={limit}", sort.as_str());
    if matches!(sort, SubSort::Top) {
        path.push_str(&format!("&t={}", time.as_str()));
    }
    path
}

#[allow(dead_code)] // used from task 7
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
        assert_eq!(
            listing_path("rust", SubSort::Top, Time::Week, 10),
            "/r/rust/top.json?raw_json=1&limit=10&t=week"
        );
        assert_eq!(
            listing_path("rust", SubSort::Hot, Time::Week, 10),
            "/r/rust/hot.json?raw_json=1&limit=10"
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
}
