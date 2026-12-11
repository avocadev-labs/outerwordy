//! Who is signed in to Claude Code and how much of the plan's limits is used.
//!
//! The limits come from Claude Code's status line: sessions the app starts carry a `statusLine`
//! in their `--settings` (see `session_state::hook_settings`) that runs `ow statusline`, which
//! saves `rate_limits` here. Claude documents two windows, the rolling five hours and the week;
//! it reports no per-model limit. The account comes from `claude auth status --json`.
//!
//! A session only reports when it gets a reply, so [`probe`] asks on demand: one tiny headless
//! request whose stream carries the same two windows, read under the login signed in right now.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One limit window, as Claude Code reports it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Window {
    /// 0 to 100.
    pub used_percentage: f64,
    /// Unix seconds.
    pub resets_at: i64,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Limits {
    pub five_hour: Option<Window>,
    pub seven_day: Option<Window>,
    /// When they were last read.
    pub at: Option<DateTime<Utc>>,
    /// The account a probe read them under; `None` when a session reported them.
    pub account: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub email: Option<String>,
    /// The plan tier when Claude names one (`max_5x`), else the subscription (`pro`).
    pub plan: Option<String>,
}

fn outerwordy_dir() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("/tmp")).join(".outerwordy")
}

pub fn file() -> PathBuf {
    outerwordy_dir().join("usage.json")
}

/// Where the last signed-in account is remembered, so a switch is noticed across launches.
pub fn account_file() -> PathBuf {
    outerwordy_dir().join("usage-account.json")
}

/// The account seen last and since when it has been the one signed in.
#[derive(Serialize, Deserialize)]
struct Seen {
    email: Option<String>,
    since: DateTime<Utc>,
}

/// Since when `email` has been signed in. A new account starts now, so limits saved under the
/// previous one stop counting; the first account ever seen counts from the start.
pub fn signed_in_since(path: &Path, email: Option<&str>, now: DateTime<Utc>) -> DateTime<Utc> {
    let seen: Option<Seen> = fs::read_to_string(path).ok().and_then(|text| serde_json::from_str(&text).ok());
    if let Some(seen) = seen.as_ref().filter(|seen| seen.email.as_deref() == email) {
        return seen.since;
    }
    let since = if seen.is_some() { now } else { DateTime::UNIX_EPOCH };
    if let (Some(dir), Ok(text)) = (path.parent(), serde_json::to_string(&Seen { email: email.map(str::to_owned), since })) {
        let _ = fs::create_dir_all(dir).and_then(|()| fs::write(path, text));
    }
    since
}

/// Since when the remembered account has been signed in, without asking Claude; the start of
/// time before any account was seen.
pub fn since(path: &Path) -> DateTime<Utc> {
    let seen: Option<Seen> = fs::read_to_string(path).ok().and_then(|text| serde_json::from_str(&text).ok());
    seen.map_or(DateTime::UNIX_EPOCH, |seen| seen.since)
}

/// Whether a session started at `started` runs under the login signed in since `since`. A
/// session keeps the login it started with, so an older one reports the previous account's
/// limits. A session the app has no start time for counts.
pub fn current_login(started: Option<DateTime<Utc>>, since: DateTime<Utc>) -> bool {
    started.is_none_or(|started| started >= since)
}

fn window(raw: Option<&Value>) -> Option<Window> {
    let raw = raw?;
    Some(Window { used_percentage: raw.get("used_percentage")?.as_f64()?, resets_at: raw.get("resets_at")?.as_i64()? })
}

/// Reads `rate_limits` out of one status line payload; `None` before the session's first reply.
pub fn limits_from(payload: &Value, now: DateTime<Utc>) -> Option<Limits> {
    let raw = payload.get("rate_limits")?;
    let limits = Limits { five_hour: window(raw.get("five_hour")), seven_day: window(raw.get("seven_day")), at: Some(now), account: None };
    (limits.five_hour.is_some() || limits.seven_day.is_some()).then_some(limits)
}

/// Reads the two windows out of one line of a headless request's stream; `None` for every
/// line but the limits event. There a window's use is a fraction and its reset `resetsAt`.
pub fn limits_from_event(line: &str, now: DateTime<Utc>) -> Option<Limits> {
    let event: Value = serde_json::from_str(line).ok()?;
    let windows = event.get("rate_limit_info")?.get("unifiedWindows")?;
    let window = |key: &str| {
        let raw = windows.get(key)?;
        Some(Window { used_percentage: raw.get("utilization")?.as_f64()? * 100.0, resets_at: raw.get("resetsAt")?.as_i64()? })
    };
    let limits = Limits { five_hour: window("five_hour"), seven_day: window("seven_day"), at: Some(now), account: None };
    (limits.five_hour.is_some() || limits.seven_day.is_some()).then_some(limits)
}

/// The short line the status line prints under Claude's prompt.
pub fn line(limits: &Limits) -> String {
    let part = |label: &str, w: Option<Window>| w.map(|w| format!("{label} {:.0}% used", w.used_percentage));
    [part("5h", limits.five_hour), part("week", limits.seven_day)].into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

/// One status line call: save what it reports and return the line to print.
pub fn record(path: &Path, payload: &Value) -> crate::Result<String> {
    let Some(limits) = limits_from(payload, Utc::now()) else { return Ok(String::new()) };
    save(path, &limits)?;
    Ok(line(&limits))
}

fn save(path: &Path, limits: &Limits) -> crate::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    // Write then rename, so the window never reads half a file.
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, serde_json::to_string(limits)?)?;
    fs::rename(tmp, path)?;
    Ok(())
}

/// What the probe sends: the smallest request Claude answers, on the cheapest model, kept out
/// of the conversations on disk.
const PROBE_ARGS: [&str; 8] = ["-p", "ok", "--model", "haiku", "--output-format", "stream-json", "--verbose", "--no-session-persistence"];

/// Asks Claude for the limits now and saves them under `email`, the account signed in.
/// `path` is where they are saved; the request runs beside it, away from any project's rules.
pub fn probe(path: &Path, email: Option<&str>) -> crate::Result<Limits> {
    let dir = path.parent().unwrap_or(Path::new("/tmp"));
    fs::create_dir_all(dir)?;
    let out = Command::new("claude")
        .args(PROBE_ARGS)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|e| crate::Error::Other(format!("couldn't run claude: {e}")))?;
    let now = Utc::now();
    let mut limits = String::from_utf8_lossy(&out.stdout)
        .lines()
        .find_map(|line| limits_from_event(line, now))
        .ok_or_else(|| crate::Error::Other("claude reported no limits".into()))?;
    limits.account = email.map(str::to_owned);
    save(path, &limits)?;
    Ok(limits)
}

/// The last saved limits, if saved after `since` and not under another account than `email`,
/// without windows that have reset since: their numbers no longer hold.
pub fn load(path: &Path, email: Option<&str>, since: DateTime<Utc>, now: DateTime<Utc>) -> Option<Limits> {
    let mut limits: Limits = serde_json::from_str(&fs::read_to_string(path).ok()?).ok()?;
    if limits.at.is_none_or(|at| at < since) || limits.account.as_deref().is_some_and(|account| Some(account) != email) {
        return None;
    }
    let live = |w: Option<Window>| w.filter(|w| w.resets_at > now.timestamp());
    limits.five_hour = live(limits.five_hour);
    limits.seven_day = live(limits.seven_day);
    Some(limits)
}

pub fn account_from(json: &str) -> Option<Account> {
    let v: Value = serde_json::from_str(json).ok()?;
    if v.get("loggedIn").and_then(Value::as_bool) != Some(true) {
        return None;
    }
    let text = |key: &str| v.get(key).and_then(Value::as_str).map(str::to_owned);
    Some(Account { email: text("email"), plan: text("planTier").or_else(|| text("subscriptionType")) })
}

/// The signed-in account; `None` when Claude is missing or signed out.
pub fn account() -> Option<Account> {
    let out = Command::new("claude").args(["auth", "status", "--json"]).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    account_from(&String::from_utf8_lossy(&out.stdout))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn at(secs: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(secs, 0).unwrap()
    }

    #[test]
    fn reads_both_windows_and_prints_them() {
        let payload = json!({ "rate_limits": { "five_hour": { "used_percentage": 23.5, "resets_at": 2000 }, "seven_day": { "used_percentage": 41.2, "resets_at": 9000 } } });
        let limits = limits_from(&payload, at(1000)).unwrap();
        assert_eq!(limits.five_hour, Some(Window { used_percentage: 23.5, resets_at: 2000 }));
        assert_eq!(line(&limits), "5h 24% used · week 41% used");
    }

    #[test]
    fn nothing_before_the_first_reply() {
        assert_eq!(limits_from(&json!({ "model": {} }), at(0)), None);
        assert_eq!(limits_from(&json!({ "rate_limits": {} }), at(0)), None);
    }

    #[test]
    fn a_reset_window_is_dropped_on_load() {
        let dir = std::env::temp_dir().join(format!("ow-usage-{}", std::process::id()));
        let path = dir.join("usage.json");
        let payload = json!({ "rate_limits": { "five_hour": { "used_percentage": 80.0, "resets_at": 2000 }, "seven_day": { "used_percentage": 10.0, "resets_at": 9000 } } });
        record(&path, &payload).unwrap();
        let saved = limits_from(&payload, at(1000)).unwrap();
        fs::write(&path, serde_json::to_string(&saved).unwrap()).unwrap();
        let limits = load(&path, None, at(0), at(3000)).unwrap();
        assert_eq!(limits.five_hour, None);
        assert_eq!(limits.seven_day.map(|w| w.resets_at), Some(9000));
        assert_eq!(load(&path, None, at(1500), at(3000)), None);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_probe_event_gives_both_windows() {
        let line = r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","unifiedWindows":{"five_hour":{"utilization":0.67,"resetsAt":2000},"seven_day":{"utilization":0.22,"resetsAt":9000}}}}"#;
        let limits = limits_from_event(line, at(1000)).unwrap();
        assert_eq!(limits.five_hour.map(|w| (w.used_percentage.round(), w.resets_at)), Some((67.0, 2000)));
        assert_eq!(limits.seven_day.map(|w| w.used_percentage.round()), Some(22.0));
        assert_eq!(limits_from_event(r#"{"type":"assistant"}"#, at(1000)), None);
        assert_eq!(limits_from_event("not json", at(1000)), None);
    }

    #[test]
    fn a_reading_under_another_account_is_dropped() {
        let dir = std::env::temp_dir().join(format!("ow-tagged-{}", std::process::id()));
        let path = dir.join("usage.json");
        let window = Some(Window { used_percentage: 10.0, resets_at: 9000 });
        let limits = Limits { five_hour: window, seven_day: None, at: Some(at(1000)), account: Some("a@b.c".into()) };
        save(&path, &limits).unwrap();
        assert!(load(&path, Some("a@b.c"), at(0), at(3000)).is_some());
        assert_eq!(load(&path, Some("d@e.f"), at(0), at(3000)), None);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_session_older_than_the_login_does_not_count() {
        assert!(current_login(None, at(500)));
        assert!(current_login(Some(at(600)), at(500)));
        assert!(!current_login(Some(at(400)), at(500)));
    }

    #[test]
    fn a_new_account_starts_fresh() {
        let dir = std::env::temp_dir().join(format!("ow-account-{}", std::process::id()));
        let path = dir.join("usage-account.json");
        assert_eq!(signed_in_since(&path, Some("a@b.c"), at(100)), DateTime::UNIX_EPOCH);
        assert_eq!(signed_in_since(&path, Some("a@b.c"), at(200)), DateTime::UNIX_EPOCH);
        assert_eq!(signed_in_since(&path, Some("d@e.f"), at(300)), at(300));
        assert_eq!(signed_in_since(&path, Some("d@e.f"), at(400)), at(300));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn account_needs_a_login() {
        let json = r#"{"loggedIn":true,"email":"a@b.c","subscriptionType":"max","planTier":"max_5x"}"#;
        assert_eq!(account_from(json), Some(Account { email: Some("a@b.c".into()), plan: Some("max_5x".into()) }));
        assert_eq!(account_from(r#"{"loggedIn":false}"#), None);
    }
}
