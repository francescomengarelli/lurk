//! Drives a headed Chromium on the logged-in profile.

use anyhow::{Context as _, Result, anyhow, bail};
use chromiumoxide::browser::BrowserConfig;
use chromiumoxide::cdp::browser_protocol::browser::{
    Bounds, GetWindowForTargetParams, SetWindowBoundsParams, WindowState,
};
use chromiumoxide::{Browser as Chrome, Page};
use futures::StreamExt;
use serde::Deserialize;
use std::ffi::OsStr;
use std::fs;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tokio::runtime::Runtime;
use tokio::task::JoinHandle;

use crate::config::{Config, Window};
use crate::context::Context;
use crate::pace;
use crate::reddit::{Challenge, Forbidden, NotFound, Reddit};

const HOME: &str = "https://www.reddit.com";
const PAGE_LOAD: Duration = Duration::from_secs(30);
const FETCH: Duration = Duration::from_secs(20);

const ON_PATH: [&str; 4] = [
    "chromium",
    "chromium-browser",
    "google-chrome-stable",
    "google-chrome",
];
const ON_MAC: [&str; 2] = [
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Chromium.app/Contents/MacOS/Chromium",
];

/// The configured Chrome, else the newest Playwright Chromium, else one on
/// `PATH`, else the macOS apps.
pub fn find_chrome(cfg: &Config, home: &Path, path_env: Option<&OsStr>) -> Result<PathBuf> {
    if let Some(chrome) = &cfg.chrome {
        return Ok(chrome.clone());
    }
    if let Some(chrome) = newest_playwright(&home.join(".cache/ms-playwright")) {
        return Ok(chrome);
    }
    let dirs: Vec<PathBuf> = path_env
        .map(|p| std::env::split_paths(p).collect())
        .unwrap_or_default();
    let on_path = ON_PATH
        .iter()
        .flat_map(|name| dirs.iter().map(move |dir| dir.join(name)));
    let on_mac = ON_MAC
        .iter()
        .map(PathBuf::from)
        .filter(|_| cfg!(target_os = "macos"));
    on_path.chain(on_mac).find(|p| p.is_file()).context(
        "i couldn't find chrome or chromium. install chromium, or set `chrome` in the config.",
    )
}

fn newest_playwright(dir: &Path) -> Option<PathBuf> {
    let mut builds: Vec<(u32, PathBuf)> = fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|e| {
            let n = e
                .file_name()
                .to_str()?
                .strip_prefix("chromium-")?
                .parse()
                .ok()?;
            Some((n, e.path()))
        })
        .collect();
    builds.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
    builds.into_iter().find_map(|(_, build)| {
        fs::read_dir(build)
            .ok()?
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with("chrome-linux"))
            .map(|e| e.path().join("chrome"))
            .find(|p| p.is_file())
    })
}

/// The pid in the profile's `SingletonLock` (`<host>-<pid>`), if that
/// process is alive.
pub fn profile_lock_pid(profile: &Path) -> Option<u32> {
    let target = fs::read_link(profile.join("SingletonLock")).ok()?;
    let pid: u32 = target.to_str()?.rsplit_once('-')?.1.parse().ok()?;
    let alive = !cfg!(target_os = "linux") || Path::new(&format!("/proc/{pid}")).exists();
    alive.then_some(pid)
}

pub fn looks_challenged(title: &str, body_text: &str) -> bool {
    title.contains("Prove your humanity") || body_text.contains("blocked by network security")
}

const SEARCH_JS: &str = include_str!("js/search.js");
const SUB_JS: &str = include_str!("js/sub.js");
const THREAD_JS: &str = include_str!("js/thread.js");

/// How to tell a page is ready: `ready` matches, and the number of `count`
/// matches has held still for `SETTLE`; or its text matches `empty`.
struct Wait {
    ready: &'static str,
    count: &'static str,
    empty: &'static str,
}

const SETTLE: Duration = Duration::from_secs(1);

/// What a page shows so far: `challenge`, `empty`, or the number of `count`
/// matches once `ready` matches (`0` while it is still loading).
fn page_state_js(w: &Wait) -> String {
    let q = |s: &str| serde_json::to_string(s).unwrap_or_default();
    format!(
        r#"() => {{
  const text = document.body ? document.body.innerText : '';
  if (document.title.includes('Prove your humanity') || text.includes('blocked by network security')) return 'challenge';
  if (document.querySelector({ready})) return String(document.querySelectorAll({count}).length);
  if ({empty} && new RegExp({empty}, 'i').test(text)) return 'empty';
  return '0';
}}"#,
        ready = q(w.ready),
        count = q(w.count),
        empty = q(w.empty),
    )
}

/// The HTTP status of the page's own document, 0 when unknown.
const NAV_STATUS_JS: &str =
    "() => (performance.getEntriesByType('navigation')[0] || {}).responseStatus || 0";

/// A headed Chromium on the profile, with reddit.com loaded in one page.
pub struct Browser {
    rt: Runtime,
    chrome: Chrome,
    handler: JoinHandle<()>,
    page: Page,
}

impl Browser {
    pub fn open(ctx: &Context, window: Window) -> Result<Browser> {
        let profile = &ctx.config.profile;
        if !profile.is_dir() {
            bail!("you're not logged in yet. run `lurk login` first.");
        }
        check_unlocked(profile)?;
        pace::wait(ctx)?;
        let exe = find_chrome(
            &ctx.config,
            &ctx.paths.home,
            std::env::var_os("PATH").as_deref(),
        )?;
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .context("i couldn't start the async runtime")?;
        let (chrome, handler, page) = rt.block_on(launch(&exe, profile, window))?;
        let browser = Browser {
            rt,
            chrome,
            handler,
            page,
        };
        browser.goto(HOME, "reddit's home page")?;
        in_step("reddit's home page", browser.check_challenge())?;
        Ok(browser)
    }

    fn block_on<T>(&self, f: impl Future<Output = T>) -> T {
        self.rt.block_on(f)
    }

    fn goto(&self, url: &str, what: &str) -> Result<()> {
        let page = &self.page;
        match self.block_on(async { tokio::time::timeout(PAGE_LOAD, page.goto(url)).await }) {
            Ok(r) => r
                .map(|_| ())
                .with_context(|| format!("i couldn't load {what}")),
            Err(_) => bail!("i couldn't load {what} within {} s", PAGE_LOAD.as_secs()),
        }
    }

    fn eval<T: serde::de::DeserializeOwned>(&self, js: &str, timeout: Duration) -> Result<T> {
        let run = async {
            let r = tokio::time::timeout(timeout, self.page.evaluate_function(js)).await;
            r.map_err(|_| anyhow!("the page didn't answer within {} s", timeout.as_secs()))?
                .context("i couldn't run a script in the page")?
                .into_value::<T>()
                .context("the page answered something i didn't expect")
        };
        self.block_on(run)
    }

    fn check_challenge(&self) -> Result<()> {
        let (title, text): (String, String) = self.eval(
            "() => [document.title, document.body ? document.body.innerText : '']",
            FETCH,
        )?;
        if looks_challenged(&title, &text) {
            return Err(anyhow::Error::new(Challenge));
        }
        Ok(())
    }
}

#[derive(Deserialize)]
struct Fetched {
    status: u16,
    body: String,
}

impl Reddit for Browser {
    fn json(&mut self, path: &str) -> Result<String> {
        let js = format!(
            "async () => {{ const r = await fetch({}, {{credentials: 'include'}}); \
             return {{status: r.status, body: await r.text()}}; }}",
            serde_json::to_string(path)?
        );
        let r: Fetched = self
            .eval(&js, FETCH)
            .with_context(|| format!("i couldn't fetch {path}"))?;
        match r.status {
            200 => Ok(r.body),
            404 => Err(anyhow::Error::new(NotFound)),
            403 => Err(anyhow::Error::new(Forbidden)),
            status => bail!("reddit answered {status} for {path}"),
        }
    }

    fn search_page(&mut self, path: &str, limit: usize) -> Result<String> {
        let title = r#"a[data-testid="post-title"]"#;
        let wait = Wait {
            ready: title,
            count: title,
            empty: "couldn.t find any results|no results",
        };
        self.read_page(path, "the search page", &wait, SEARCH_JS, limit)
    }

    fn listing_page(&mut self, path: &str, limit: usize) -> Result<String> {
        let wait = Wait {
            ready: "shreddit-post",
            count: "shreddit-post",
            empty: "doesn.t have any posts|community not found",
        };
        self.read_page(path, "the subreddit page", &wait, SUB_JS, limit)
    }

    fn thread_page(&mut self, path: &str) -> Result<String> {
        let wait = Wait {
            ready: "shreddit-post",
            count: "shreddit-post, shreddit-comment",
            empty: "",
        };
        self.read_page(path, "the post page", &wait, THREAD_JS, 0)
    }
}

impl Browser {
    /// Loads `path`, waits up to 30 s for it to be ready (see `Wait`), then
    /// runs `js` in the page and returns the JSON string it builds. While
    /// that has fewer than `limit` items, scrolls down a screen and reads
    /// again, like a person would (see `should_scroll`).
    fn read_page(
        &self,
        path: &str,
        what: &str,
        wait: &Wait,
        js: &str,
        limit: usize,
    ) -> Result<String> {
        in_step(what, self.read_page_now(path, what, wait, js, limit))
    }

    fn read_page_now(
        &self,
        path: &str,
        what: &str,
        wait: &Wait,
        js: &str,
        limit: usize,
    ) -> Result<String> {
        let start = Instant::now();
        self.goto(&format!("{HOME}{path}"), what)?;
        if self.eval::<u16>(NAV_STATUS_JS, FETCH)? == 404 {
            return Err(anyhow::Error::new(NotFound));
        }
        let state_js = page_state_js(wait);
        let (mut last, mut since) = (0, Instant::now());
        loop {
            let state: String = self.eval(&state_js, FETCH)?;
            match state.as_str() {
                "empty" => break,
                "challenge" => return Err(anyhow::Error::new(Challenge)),
                n => {
                    let n: usize = n.parse().unwrap_or(0);
                    if n != last {
                        (last, since) = (n, Instant::now());
                    } else if n > 0 && since.elapsed() >= SETTLE {
                        break;
                    }
                }
            }
            if start.elapsed() > PAGE_LOAD {
                if last > 0 {
                    break; // still growing: take what is there
                }
                bail!(
                    "{what} didn't show anything within {} s",
                    PAGE_LOAD.as_secs()
                );
            }
            self.block_on(async { tokio::time::sleep(Duration::from_millis(250)).await });
        }
        self.check_challenge()?;
        let mut items: String = self.eval(js, FETCH)?;
        let (mut count, mut last, mut steps) = (item_count(&items), 0, 0);
        while should_scroll(count, last, limit, steps) {
            self.eval::<bool>(
                "() => { window.scrollBy(0, window.innerHeight); return true; }",
                FETCH,
            )?;
            self.block_on(async { tokio::time::sleep(SCROLL_WAIT).await });
            self.check_challenge()?;
            items = self.eval(js, FETCH)?;
            (last, count, steps) = (count, item_count(&items), steps + 1);
        }
        Ok(items)
    }
}

/// Names the step in an error, e.g. `i couldn't read the search page: the
/// page didn't answer within 20 s`. `Challenge` and `NotFound` pass through
/// unchanged: their messages are already the whole story and the commands
/// look for them.
fn in_step<T>(what: &str, r: Result<T>) -> Result<T> {
    r.map_err(|e| {
        if e.is::<Challenge>() || e.is::<NotFound>() {
            e
        } else {
            e.context(format!("i couldn't read {what}"))
        }
    })
}

const SCROLL_WAIT: Duration = Duration::from_secs(1);
const SCROLL_STEPS: usize = 5;

/// Scroll again while there are fewer than `limit` items, the last scroll
/// brought more (or there was none yet), and fewer than 5 scrolls are done.
fn should_scroll(count: usize, last: usize, limit: usize, steps: usize) -> bool {
    count < limit && steps < SCROLL_STEPS && (steps == 0 || count > last)
}

/// The length of the JSON array a page script returned.
fn item_count(items: &str) -> usize {
    serde_json::from_str::<Vec<serde_json::Value>>(items).map_or(0, |v| v.len())
}

impl Drop for Browser {
    fn drop(&mut self) {
        let chrome = &mut self.chrome;
        self.rt.block_on(async {
            let _ = tokio::time::timeout(Duration::from_secs(5), chrome.close()).await;
            if tokio::time::timeout(Duration::from_secs(5), chrome.wait())
                .await
                .is_err()
            {
                let _ = chrome.kill().await;
                let _ = chrome.wait().await;
            }
        });
        self.handler.abort();
    }
}

fn check_unlocked(profile: &Path) -> Result<()> {
    match profile_lock_pid(profile) {
        Some(pid) => {
            bail!("the profile is open in another browser (pid {pid}). close it and try again.")
        }
        None => Ok(()),
    }
}

async fn launch(
    exe: &Path,
    profile: &Path,
    window: Window,
) -> Result<(Chrome, JoinHandle<()>, Page)> {
    let mut config = BrowserConfig::builder()
        .chrome_executable(exe)
        .user_data_dir(profile)
        .with_head()
        .viewport(None)
        .window_size(1280, 900);
    if window == Window::Background {
        config = config
            .arg(("class", "lurk"))
            .arg(("window-position", "-32000,-32000"));
    }
    let config = config
        .build()
        .map_err(|e| anyhow!("i couldn't set up chrome: {e}"))?;
    let (chrome, mut events) = Chrome::launch(config)
        .await
        .with_context(|| format!("i couldn't start {}", exe.display()))?;
    let handler = tokio::spawn(async move { while events.next().await.is_some() {} });
    let page = chrome
        .new_page("about:blank")
        .await
        .context("i couldn't open a tab")?;
    if window == Window::Background {
        // compositors may ignore this; the README covers Hyprland
        let _ = minimize(&page).await;
    }
    Ok((chrome, handler, page))
}

async fn minimize(page: &Page) -> Result<()> {
    let win = page.execute(GetWindowForTargetParams::default()).await?;
    let bounds = Bounds::builder()
        .window_state(WindowState::Minimized)
        .build();
    page.execute(SetWindowBoundsParams::new(win.window_id, bounds))
        .await?;
    Ok(())
}

/// `lurk login`: a plain visible Chrome on the profile at the login page;
/// once the person closes it, check who reddit thinks is logged in.
pub fn login(ctx: &Context) -> Result<()> {
    let profile = &ctx.config.profile;
    fs::create_dir_all(profile)
        .with_context(|| format!("i couldn't create {}", profile.display()))?;
    check_unlocked(profile)?;
    let exe = find_chrome(
        &ctx.config,
        &ctx.paths.home,
        std::env::var_os("PATH").as_deref(),
    )?;
    let mut child = std::process::Command::new(&exe)
        .arg(format!("--user-data-dir={}", profile.display()))
        .arg("--window-size=1280,900")
        .arg(format!("{HOME}/login/"))
        .spawn()
        .with_context(|| format!("i couldn't start {}", exe.display()))?;
    println!("log in to reddit in the window (solve any check), then close the window.");
    child.wait().context("i lost track of the browser")?;

    let mut browser = Browser::open(ctx, ctx.config.window)?;
    match browser.json("/api/me.json") {
        Ok(body) => match me_name(&body) {
            Some(name) => println!("logged in as u/{name}."),
            None => println!("reddit loads fine, but i couldn't tell who's logged in."),
        },
        Err(e) if e.is::<Challenge>() => return Err(e),
        Err(_) => println!("reddit loads fine, but i couldn't tell who's logged in."),
    }
    Ok(())
}

/// The `name` in `/api/me.json`, which may sit under `data`.
fn me_name(body: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let name = v.get("name").or_else(|| v.get("data")?.get("name"))?;
    name.as_str().filter(|n| !n.is_empty()).map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Window;
    use std::fs;

    fn cfg(chrome: Option<PathBuf>) -> Config {
        Config {
            window: Window::Background,
            chrome,
            profile: PathBuf::from("/nowhere"),
            pace_seconds: 3,
        }
    }

    fn touch(path: &Path) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "").unwrap();
    }

    #[test]
    fn finds_newest_playwright_chromium() {
        let home = tempfile::tempdir().unwrap();
        let pw = home.path().join(".cache/ms-playwright");
        let old = pw.join("chromium-1200/chrome-linux/chrome");
        let new = pw.join("chromium-1255/chrome-linux-arm64/chrome");
        touch(&old);
        touch(&new);
        let empty = OsStr::new("");
        assert_eq!(
            find_chrome(&cfg(None), home.path(), Some(empty)).unwrap(),
            new
        );

        let mine = PathBuf::from("/opt/my/chrome");
        let found = find_chrome(&cfg(Some(mine.clone())), home.path(), Some(empty)).unwrap();
        assert_eq!(found, mine);

        let bare = tempfile::tempdir().unwrap();
        let e = find_chrome(&cfg(None), bare.path(), Some(empty)).unwrap_err();
        let e = format!("{e:#}");
        assert!(e.contains("chrome") && e.contains("config"), "{e}");
    }

    #[test]
    fn finds_chrome_on_path() {
        let home = tempfile::tempdir().unwrap();
        let bin = tempfile::tempdir().unwrap();
        let chromium = bin.path().join("chromium");
        touch(&chromium);
        let path_env = std::env::join_paths([Path::new("/nonexistent"), bin.path()]).unwrap();
        let found = find_chrome(&cfg(None), home.path(), Some(&path_env)).unwrap();
        assert_eq!(found, chromium);
    }

    #[test]
    fn lock_detection() {
        let profile = tempfile::tempdir().unwrap();
        assert_eq!(profile_lock_pid(profile.path()), None);

        let lock = profile.path().join("SingletonLock");
        let me = std::process::id();
        std::os::unix::fs::symlink(format!("host-{me}"), &lock).unwrap();
        assert_eq!(profile_lock_pid(profile.path()), Some(me));

        fs::remove_file(&lock).unwrap();
        std::os::unix::fs::symlink("host-999999999", &lock).unwrap();
        assert_eq!(profile_lock_pid(profile.path()), None);
    }

    #[test]
    fn challenge_detection() {
        assert!(looks_challenged("Reddit - Prove your humanity", ""));
        assert!(looks_challenged(
            "",
            "You've been blocked by network security."
        ));
        assert!(!looks_challenged("Firecrawl Reviews? : r/ClaudeCode", "…"));
    }

    /// What `js/thread.js` built from a synthetic post page (run once in
    /// Chromium by hand): `parse_thread` must read it unchanged.
    #[test]
    fn thread_page_json_parses() {
        let t =
            crate::model::parse_thread(include_str!("../tests/fixtures/thread-page.json")).unwrap();
        assert_eq!(t.post.id, "abc");
        assert_eq!(t.post.body.as_deref(), Some("body text"));
        assert_eq!(t.comments.len(), 2);
        assert_eq!(t.comments[0].replies[0].body, "reply");
        assert_eq!(t.comments[1].author, None);
    }

    #[test]
    fn in_step_names_the_step_and_keeps_markers() {
        let e = in_step::<()>(
            "the search page",
            Err(anyhow!("the page didn't answer within 20 s")),
        )
        .unwrap_err();
        assert_eq!(
            format!("{e:#}"),
            "i couldn't read the search page: the page didn't answer within 20 s"
        );

        let e = in_step::<()>("the search page", Err(anyhow::Error::new(Challenge))).unwrap_err();
        assert!(e.chain().any(|e| e.is::<Challenge>()));
        assert!(e.is::<Challenge>());
        assert_eq!(format!("{e:#}"), Challenge.to_string());

        let e = in_step::<()>("the post page", Err(anyhow::Error::new(NotFound))).unwrap_err();
        assert!(e.chain().any(|e| e.is::<NotFound>()));
    }

    #[test]
    fn scroll_stop_rule() {
        assert!(should_scroll(3, 0, 10, 0));
        assert!(should_scroll(6, 3, 10, 1));
        assert!(!should_scroll(10, 6, 10, 2), "reached the limit");
        assert!(!should_scroll(6, 6, 10, 2), "stopped growing");
        assert!(!should_scroll(8, 7, 10, 5), "five scrolls done");
        assert!(!should_scroll(0, 0, 0, 0), "no limit asked");
        assert_eq!(item_count("[1,2]"), 2);
        assert_eq!(item_count("null"), 0);
    }

    #[test]
    fn me_name_reads_name() {
        assert_eq!(me_name(r#"{"name":"bob"}"#).as_deref(), Some("bob"));
        assert_eq!(
            me_name(r#"{"data":{"name":"bob"}}"#).as_deref(),
            Some("bob")
        );
        assert_eq!(me_name(r#"{"kind":"t2"}"#), None);
        assert_eq!(me_name("<html>"), None);
    }
}

/// Temporary: drives `Browser` directly until task 7 wires the commands
/// (then `tests/live.rs` covers it). Run by hand:
/// `cargo test --bin lurk live_ -- --ignored --test-threads=1 --nocapture`,
/// with `LURK_LIVE_WINDOW=visible` for the visible mode.
#[cfg(test)]
mod live {
    use super::*;
    use crate::cli::{SearchSort, SubSort, Time};
    use crate::config::Paths;
    use crate::model::{parse_search_items, parse_thread};
    use crate::reddit::{listing_page_path, search_page_path, thread};

    const VIEWPORT_JS: &str =
        "() => `${innerWidth}x${innerHeight} (window ${outerWidth}x${outerHeight})`";

    #[test]
    #[ignore]
    fn live_browser_direct() {
        let home = dirs::home_dir().unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let window = match std::env::var("LURK_LIVE_WINDOW").as_deref() {
            Ok("visible") => Window::Visible,
            _ => Window::Background,
        };
        let mut config = Config {
            window,
            chrome: None,
            profile: home.join(".local/share/playwright-profiles/reddit"),
            pace_seconds: 10,
        };
        config.chrome = Some(find_chrome(&config, &home, None).unwrap());
        let ctx = Context {
            paths: Paths::from_home(tmp.path(), None),
            config,
        };
        let mut b = Browser::open(&ctx, window).unwrap();

        let t = parse_thread(&thread(&mut b, "1sly75z", 3).unwrap()).unwrap();
        println!(
            "thread: {:?}, {} top comments",
            t.post.title,
            t.comments.len()
        );

        let sub = listing_page_path("LocalLLaMA", SubSort::Hot, Time::Week);
        let started = Instant::now();
        let subs = parse_search_items(&b.listing_page(&sub, 10).unwrap()).unwrap();
        println!(
            "sub: {} posts in {:?}, tenth {:?}",
            subs.len(),
            started.elapsed(),
            subs.get(9)
        );
        println!(
            "viewport: {}",
            b.eval::<String>(VIEWPORT_JS, FETCH).unwrap()
        );

        let path = search_page_path("firecrawl", None, SearchSort::Relevance, Time::All);
        let started = Instant::now();
        let posts = parse_search_items(&b.search_page(&path, 10).unwrap()).unwrap();
        println!(
            "search: {} items in {:?}, last {:?}",
            posts.len(),
            started.elapsed(),
            posts.last()
        );

        match b.json("/api/me.json") {
            Ok(body) => println!(
                "me: 200, name {:?}, body {}",
                me_name(&body),
                body.chars().take(120).collect::<String>()
            ),
            Err(e) => println!("me: {e:#}"),
        }
        assert!(subs.len() >= 10);
        assert!(!posts.is_empty());
    }
}
