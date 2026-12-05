use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "lurk", about = "read and search reddit from the terminal", version = env!("CARGO_PKG_VERSION"))]
pub struct Cli {
    /// Path to a custom config file (default: ~/.config/lurk/config.toml)
    #[arg(long, global = true)]
    pub config: Option<PathBuf>,
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Search reddit.
    ///
    /// Example: `lurk search "firecrawl alternatives" --sub ClaudeCode --sort top`
    Search {
        query: String,
        /// Only search this subreddit.
        #[arg(long = "sub")]
        sub: Option<String>,
        #[arg(long, value_enum, default_value = "relevance")]
        sort: SearchSort,
        #[arg(long, value_enum, default_value = "all")]
        time: Time,
        /// How many posts, 1 to 100.
        #[arg(long, default_value_t = 10, value_parser = clap::value_parser!(u8).range(1..=100))]
        limit: u8,
        /// Print structured JSON instead of text.
        #[arg(long)]
        json: bool,
    },
    /// Read a post and its top comments.
    ///
    /// The target is a post URL, a /r/<sub>/comments/<id>/ path or a post id.
    Read {
        target: String,
        /// How many top-level comments.
        #[arg(long, default_value_t = 20)]
        top: usize,
        /// How many levels of replies.
        #[arg(long, default_value_t = 3)]
        depth: usize,
        /// Cut any body longer than this many characters.
        #[arg(long, default_value_t = 1500)]
        max_chars: usize,
        /// Print structured JSON instead of text.
        #[arg(long)]
        json: bool,
    },
    /// List a subreddit's posts.
    Sub {
        name: String,
        #[arg(long, value_enum, default_value = "hot")]
        sort: SubSort,
        #[arg(long, value_enum, default_value = "week")]
        time: Time,
        /// How many posts, 1 to 100.
        #[arg(long, default_value_t = 10, value_parser = clap::value_parser!(u8).range(1..=100))]
        limit: u8,
        /// Print structured JSON instead of text.
        #[arg(long)]
        json: bool,
    },
    /// Log in to reddit in a browser window, once.
    Login,
    /// Upgrade lurk to the latest release.
    SelfUpgrade,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum SearchSort {
    Relevance,
    Top,
    New,
    Comments,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum SubSort {
    Hot,
    New,
    Top,
    Rising,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum Time {
    Hour,
    Day,
    Week,
    Month,
    Year,
    All,
}

// Reddit's own lowercase values, used by later tasks to build URLs.
#[allow(dead_code)]
impl SearchSort {
    pub fn as_str(&self) -> &'static str {
        match self {
            SearchSort::Relevance => "relevance",
            SearchSort::Top => "top",
            SearchSort::New => "new",
            SearchSort::Comments => "comments",
        }
    }
}

#[allow(dead_code)]
impl SubSort {
    pub fn as_str(&self) -> &'static str {
        match self {
            SubSort::Hot => "hot",
            SubSort::New => "new",
            SubSort::Top => "top",
            SubSort::Rising => "rising",
        }
    }
}

#[allow(dead_code)]
impl Time {
    pub fn as_str(&self) -> &'static str {
        match self {
            Time::Hour => "hour",
            Time::Day => "day",
            Time::Week => "week",
            Time::Month => "month",
            Time::Year => "year",
            Time::All => "all",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_str_is_reddits_lowercase_value() {
        assert_eq!(SearchSort::Comments.as_str(), "comments");
        assert_eq!(SubSort::Rising.as_str(), "rising");
        assert_eq!(Time::All.as_str(), "all");
        assert_eq!(Time::Hour.as_str(), "hour");
    }
}
