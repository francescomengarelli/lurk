use anyhow::{Context as _, Result};
use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::context::Context;

pub fn wait(ctx: &Context) -> Result<()> {
    wait_turn(
        &ctx.paths.state.join("last-request"),
        Duration::from_secs(ctx.config.pace_seconds),
        SystemTime::now(),
        &mut std::thread::sleep,
    )
}

pub fn wait_turn(
    file: &Path,
    gap: Duration,
    now: SystemTime,
    sleep: &mut dyn FnMut(Duration),
) -> Result<()> {
    let now_ms = now
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    // missing, garbled or future timestamps mean "no wait"
    let last_ms = fs::read_to_string(file)
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .filter(|&ms| ms <= now_ms);
    let mut wake_ms = now_ms;
    if let Some(last_ms) = last_ms {
        // saturating: a huge `pace_seconds` must not overflow
        let remaining = Duration::from_millis(last_ms)
            .saturating_add(gap)
            .saturating_sub(Duration::from_millis(now_ms));
        if !remaining.is_zero() {
            sleep(remaining);
            let remaining_ms = u64::try_from(remaining.as_millis()).unwrap_or(u64::MAX);
            wake_ms = now_ms.saturating_add(remaining_ms);
        }
    }
    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir).with_context(|| format!("i couldn't create {}", dir.display()))?;
    }
    fs::write(file, wake_ms.to_string())
        .with_context(|| format!("i couldn't write {}", file.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW_MS: u64 = 1_800_000_000_000;

    fn now() -> SystemTime {
        UNIX_EPOCH + Duration::from_millis(NOW_MS)
    }

    fn run(content: Option<&str>, gap: u64) -> (Vec<Duration>, String) {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("state").join("last-request");
        if let Some(c) = content {
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(&file, c).unwrap();
        }
        let mut slept = Vec::new();
        wait_turn(&file, Duration::from_secs(gap), now(), &mut |d| {
            slept.push(d)
        })
        .unwrap();
        (slept, fs::read_to_string(&file).unwrap())
    }

    #[test]
    fn no_file_no_wait() {
        let (slept, written) = run(None, 3);
        assert!(slept.is_empty());
        assert_eq!(written, NOW_MS.to_string());
    }

    #[test]
    fn inside_gap_sleeps_remaining() {
        let (slept, written) = run(Some(&(NOW_MS - 1000).to_string()), 3);
        assert_eq!(slept, vec![Duration::from_secs(2)]);
        assert_eq!(written, (NOW_MS + 2000).to_string());
    }

    #[test]
    fn outside_gap_no_wait() {
        let (slept, written) = run(Some(&(NOW_MS - 10_000).to_string()), 3);
        assert!(slept.is_empty());
        assert_eq!(written, NOW_MS.to_string());
    }

    #[test]
    fn huge_gap_does_not_overflow() {
        let (slept, written) = run(Some(&(NOW_MS - 1000).to_string()), u64::MAX);
        assert_eq!(slept.len(), 1);
        assert_eq!(written, u64::MAX.to_string());
    }

    #[test]
    fn garbled_or_future_no_wait() {
        let (slept, written) = run(Some("banana"), 3);
        assert!(slept.is_empty());
        assert_eq!(written, NOW_MS.to_string());
        let (slept, written) = run(Some(&(NOW_MS + 60_000).to_string()), 3);
        assert!(slept.is_empty());
        assert_eq!(written, NOW_MS.to_string());
    }
}
