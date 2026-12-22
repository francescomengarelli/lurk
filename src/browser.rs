//! Drives a headed Chromium on the logged-in profile.

use anyhow::{Context as _, Result, anyhow, bail};
use chromiumoxide::browser::BrowserConfig;
use chromiumoxide::cdp::browser_protocol::target::CreateTargetParams;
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
const COMMAND: Duration = Duration::from_secs(90);

/// Flags that decide how the profile stores cookies and whether Chrome shows
/// its first-run UI. They must match `chromiumoxide`'s defaults (its
/// `DEFAULT_ARGS`): `lurk login` starts Chrome without it, and cookies saved
/// under the OS keyring there couldn't be read by the runs that use it.
const PROFILE_FLAGS: [&str; 3] = ["password-store=basic", "use-mock-keychain", "no-first-run"];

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
    pid_alive(pid).then_some(pid)
}

/// `/proc/<pid>` on Linux; elsewhere `kill -0 <pid>`, which signals nothing
/// and succeeds when the process exists (and is ours, as the lock's is).
fn pid_alive(pid: u32) -> bool {
    if cfg!(target_os = "linux") {
        Path::new(&format!("/proc/{pid}")).exists()
    } else {
        kill_zero(pid)
    }
}

fn kill_zero(pid: u32) -> bool {
    std::process::Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

pub fn looks_challenged(title: &str, body_text: &str) -> bool {
    title.contains("Prove your humanity") || body_text.contains("blocked by network security")
}

const SEARCH_JS: &str = include_str!("js/search.js");
const SUB_JS: &str = include_str!("js/sub.js");
const THREAD_JS: &str = include_str!("js/thread.js");

/// How to tell a page is ready: `ready` matches, and the number of `count`
/// matches has held still for `SETTLE`; or its text matches `missing` (the
/// thing doesn't exist, though Reddit answers 200) or `empty` (it exists but
/// has nothing to show). Empty patterns never match.
struct Wait {
    ready: &'static str,
    count: &'static str,
    missing: &'static str,
    empty: &'static str,
}

const SEARCH_TITLE: &str = r#"a[data-testid="post-title"]"#;

const SEARCH_WAIT: Wait = Wait {
    ready: SEARCH_TITLE,
    count: SEARCH_TITLE,
    missing: "",
    empty: "couldn.t find any results|no results",
};

const LISTING_WAIT: Wait = Wait {
    ready: "shreddit-post",
    count: "shreddit-post",
    missing: "community not found",
    empty: "doesn.t have any posts",
};

const THREAD_WAIT: Wait = Wait {
    ready: "shreddit-post",
    count: "shreddit-post, shreddit-comment",
    missing: "",
    empty: "",
};

const SETTLE: Duration = Duration::from_secs(1);

/// What a page shows so far: `challenge`, `missing`, `empty`, or the number
/// of `count` matches once `ready` matches (`0` while it is still loading).
fn page_state_js(w: &Wait) -> String {
    let q = |s: &str| serde_json::to_string(s).unwrap_or_default();
    format!(
        r#"() => {{
  const text = document.body ? document.body.innerText : '';
  const has = (re) => re && new RegExp(re, 'i').test(text);
  if (document.title.includes('Prove your humanity') || text.includes('blocked by network security')) return 'challenge';
  if (document.querySelector({ready})) return String(document.querySelectorAll({count}).length);
  if (has({missing})) return 'missing';
  if (has({empty})) return 'empty';
  return '0';
}}"#,
        ready = q(w.ready),
        count = q(w.count),
        missing = q(w.missing),
        empty = q(w.empty),
    )
}

/// What `page_state_js` answered.
#[derive(Debug, PartialEq)]
enum PageState {
    Challenge,
    Missing,
    Empty,
    /// How many `count` matches; `0` while still loading.
    Count(usize),
}

impl PageState {
    fn parse(s: &str) -> PageState {
        match s {
            "challenge" => PageState::Challenge,
            "missing" => PageState::Missing,
            "empty" => PageState::Empty,
            n => PageState::Count(n.parse().unwrap_or(0)),
        }
    }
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
    /// When the whole command runs out of time; every step checks it.
    deadline: Instant,
}

impl Browser {
    pub fn open(ctx: &Context, window: Window) -> Result<Browser> {
        let profile = &ctx.config.profile;
        if !profile.is_dir() {
            bail!("you're not logged in yet. run `lurk login` first.");
        }
        let exe = find_chrome(
            &ctx.config,
            &ctx.paths.home,
            std::env::var_os("PATH").as_deref(),
        )?;
        pace::wait(ctx)?;
        // after the wait: another lurk run may have held the profile until now
        check_unlocked(profile)?;
        let deadline = Instant::now() + COMMAND;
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
            deadline,
        };
        browser.goto(HOME, "reddit's home page")?;
        in_step("reddit's home page", browser.check_challenge())?;
        Ok(browser)
    }

    fn block_on<T>(&self, f: impl Future<Output = T>) -> T {
        self.rt.block_on(f)
    }

    /// `limit`, cut to what is left of the command's 90 s.
    fn within(&self, limit: Duration, what: &str) -> Result<Duration> {
        let left = self.deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            bail!(
                "the command took longer than {} s while {what}",
                COMMAND.as_secs()
            );
        }
        Ok(limit.min(left))
    }

    fn goto(&self, url: &str, what: &str) -> Result<()> {
        let page = &self.page;
        let limit = self.within(PAGE_LOAD, &format!("loading {what}"))?;
        match self.block_on(async { tokio::time::timeout(limit, page.goto(url)).await }) {
            Ok(r) => r
                .map(|_| ())
                .with_context(|| format!("i couldn't load {what}")),
            Err(_) => bail!("i couldn't load {what} within {} s", limit.as_secs().max(1)),
        }
    }

    fn eval<T: serde::de::DeserializeOwned>(&self, js: &str, timeout: Duration) -> Result<T> {
        let timeout = self.within(timeout, "waiting for the page")?;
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
        self.read_page(path, "the search page", &SEARCH_WAIT, SEARCH_JS, limit)
    }

    fn listing_page(&mut self, path: &str, limit: usize) -> Result<String> {
        self.read_page(path, "the subreddit page", &LISTING_WAIT, SUB_JS, limit)
    }

    fn thread_page(&mut self, path: &str) -> Result<String> {
        self.read_page(path, "the post page", &THREAD_WAIT, THREAD_JS, 0)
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
        let (mut last, mut since, mut empty) = (0, Instant::now(), false);
        loop {
            let state: String = self.eval(&state_js, FETCH)?;
            match PageState::parse(&state) {
                PageState::Empty => {
                    empty = true;
                    break;
                }
                PageState::Missing => return Err(anyhow::Error::new(NotFound)),
                PageState::Challenge => return Err(anyhow::Error::new(Challenge)),
                PageState::Count(n) => {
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
        // a page that says it has nothing has nothing to scroll for
        let limit = scroll_limit(empty, limit);
        let (mut count, mut steps, mut stalls) = (item_count(&items), 0, 0);
        while should_scroll(count, limit, steps, stalls) {
            self.eval::<bool>(
                "() => { window.scrollBy(0, window.innerHeight); return true; }",
                FETCH,
            )?;
            self.block_on(async { tokio::time::sleep(SCROLL_WAIT).await });
            self.check_challenge()?;
            items = self.eval(js, FETCH)?;
            let before = count;
            count = item_count(&items);
            steps += 1;
            stalls = if count > before { 0 } else { stalls + 1 };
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

/// Scroll again while there are fewer than `limit` items, the last two
/// scrolls didn't both come back empty (Reddit's feed can load slower than a
/// second), and fewer than 5 scrolls are done.
fn should_scroll(count: usize, limit: usize, steps: usize, stalls: usize) -> bool {
    count < limit && steps < SCROLL_STEPS && stalls < 2
}

/// How many items to scroll for: none when the page said it is empty.
fn scroll_limit(empty: bool, limit: usize) -> usize {
    if empty { 0 } else { limit }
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

const WINDOW: (u32, u32) = (1280, 900);

/// The tab of a background run on macOS. There Chrome comes to the front
/// when it opens its own first window, and `--window-position` is pulled back
/// onto the screen. So it starts with no window, and this one opens behind
/// the others, without taking the focus, as far left as macOS allows: a
/// 40-point strip stays on screen. The page still counts as visible.
fn quiet_mac_tab() -> CreateTargetParams {
    CreateTargetParams {
        left: Some(-32000),
        top: Some(-32000),
        width: Some(WINDOW.0.into()),
        height: Some(WINDOW.1.into()),
        new_window: Some(true),
        background: Some(true),
        ..CreateTargetParams::new("about:blank")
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
        .args(PROFILE_FLAGS)
        .viewport(None)
        .window_size(WINDOW.0, WINDOW.1);
    let quiet_mac = window == Window::Background && cfg!(target_os = "macos");
    if quiet_mac {
        config = config.arg("no-startup-window");
    } else if window == Window::Background {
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
    let tab = if quiet_mac {
        quiet_mac_tab()
    } else {
        CreateTargetParams::new("about:blank")
    };
    let page = chrome
        .new_page(tab)
        .await
        .context("i couldn't open a tab")?;
    Ok((chrome, handler, page))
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
        .args(login_args(profile))
        .spawn()
        .with_context(|| format!("i couldn't start {}", exe.display()))?;
    println!("log in to reddit in the window (solve any check), then close the window.");
    child.wait().context("i lost track of the browser")?;

    let verdict = {
        let mut browser = Browser::open(ctx, ctx.config.window)?;
        login_verdict(browser.json("/api/me.json"))?
    };
    println!("{verdict}");
    Ok(())
}

const NOT_LOGGED_IN: &str = "i don't think you're logged in: reddit didn't say who you are. \
run `lurk login` again and log in in the window.";

/// What `lurk login` says about reddit's `/api/me.json` answer: who is
/// logged in, or why it can't tell.
fn login_verdict(me: Result<String>) -> Result<String> {
    match me {
        Ok(body) => match me_name(&body) {
            Some(name) => Ok(format!("logged in as u/{name}.")),
            None => bail!(NOT_LOGGED_IN),
        },
        Err(e) if e.is::<Challenge>() => Err(e),
        Err(e) => Err(e.context("i couldn't tell who's logged in")),
    }
}

/// The command line for `lurk login`'s plain Chrome.
fn login_args(profile: &Path) -> Vec<String> {
    let mut args = vec![
        format!("--user-data-dir={}", profile.display()),
        "--window-size=1280,900".to_string(),
    ];
    args.extend(PROFILE_FLAGS.iter().map(|f| format!("--{f}")));
    args.push(format!("{HOME}/login/"));
    args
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
    fn quiet_mac_tab_opens_behind_and_off_screen() {
        let tab = quiet_mac_tab();
        assert_eq!(tab.background, Some(true));
        assert_eq!(tab.new_window, Some(true));
        assert!(tab.left < Some(0) && tab.top < Some(0));
        // a hidden target is a hidden page: reddit stops loading posts
        assert_eq!(tab.hidden, None);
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

        // macOS machines (CI included) may have Chrome in /Applications
        if !cfg!(target_os = "macos") {
            let bare = tempfile::tempdir().unwrap();
            let e = find_chrome(&cfg(None), bare.path(), Some(empty)).unwrap_err();
            let e = format!("{e:#}");
            assert!(e.contains("chrome") && e.contains("config"), "{e}");
        }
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
    fn kill_zero_finds_live_pids() {
        assert!(kill_zero(std::process::id()));
        assert!(!kill_zero(999_999_999));
        assert!(pid_alive(std::process::id()));
        assert!(!pid_alive(999_999_999));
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
    fn page_states() {
        assert_eq!(PageState::parse("challenge"), PageState::Challenge);
        assert_eq!(PageState::parse("missing"), PageState::Missing);
        assert_eq!(PageState::parse("empty"), PageState::Empty);
        assert_eq!(PageState::parse("7"), PageState::Count(7));
        assert_eq!(PageState::parse("?"), PageState::Count(0));
    }

    /// A missing subreddit answers 200 with "community not found": that is
    /// `missing` (there's no r/<name>), not `empty` (no posts).
    #[test]
    fn missing_subreddit_is_not_empty() {
        assert!(LISTING_WAIT.missing.contains("community not found"));
        assert!(!LISTING_WAIT.empty.contains("community"));
        let js = page_state_js(&LISTING_WAIT);
        assert!(
            js.contains(r#"if (has("community not found")) return 'missing';"#),
            "{js}"
        );
        assert!(js.find("'missing'") < js.find("'empty'"));
    }

    #[test]
    fn scroll_stop_rule() {
        assert!(should_scroll(3, 10, 0, 0));
        assert!(should_scroll(6, 10, 2, 1), "one empty scroll is tolerated");
        assert!(!should_scroll(10, 10, 2, 0), "reached the limit");
        assert!(!should_scroll(6, 10, 3, 2), "stopped growing");
        assert!(!should_scroll(8, 10, 5, 0), "five scrolls done");
        assert!(!should_scroll(0, 0, 0, 0), "no limit asked");
        assert!(
            !should_scroll(0, scroll_limit(true, 10), 0, 0),
            "empty page"
        );
        assert_eq!(scroll_limit(false, 10), 10);
        assert_eq!(item_count("[1,2]"), 2);
        assert_eq!(item_count("null"), 0);
    }

    #[test]
    fn login_stores_cookies_like_the_other_runs() {
        let args = login_args(Path::new("/p"));
        for flag in [
            "--password-store=basic",
            "--use-mock-keychain",
            "--no-first-run",
        ] {
            assert!(args.iter().any(|a| a == flag), "{flag} in {args:?}");
        }
        assert_eq!(args[0], "--user-data-dir=/p");
        assert_eq!(args.last().unwrap(), "https://www.reddit.com/login/");
    }

    #[test]
    fn login_verdicts() {
        let v = login_verdict(Ok(r#"{"data":{"name":"bob"}}"#.into())).unwrap();
        assert_eq!(v, "logged in as u/bob.");

        let e = login_verdict(Ok("{}".into())).unwrap_err();
        assert_eq!(e.to_string(), NOT_LOGGED_IN);
        assert!(NOT_LOGGED_IN.contains("run `lurk login` again"));

        let e = login_verdict(Err(anyhow::Error::new(Challenge))).unwrap_err();
        assert!(e.is::<Challenge>());

        let e = login_verdict(Err(anyhow!("the page didn't answer within 20 s"))).unwrap_err();
        assert_eq!(
            format!("{e:#}"),
            "i couldn't tell who's logged in: the page didn't answer within 20 s"
        );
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
