//! Self-update through Avocado Sync. The check reads the latest stable GitHub release through the
//! `gh` CLI (a private repo works with the login the user already has) and accepts it when Avocado
//! Sync published it, i.e. it carries Avocado's signed manifest. Installing is Avocado Sync's job:
//! `avosync install outerwordy --restart` verifies the signature, keeps the old copy as a backup,
//! quits this app and opens the new one.

use std::ffi::OsStr;
use std::fs::File;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Error, Result};

/// The signed manifest Avocado Sync attaches to every release it publishes.
pub const MANIFEST_ASSET: &str = "avocado-manifest.json";
/// Where releases are published unless the config says otherwise.
pub const DEFAULT_REPO: &str = "avocadev-labs/outerwordy";
/// This app's id in its `avocado.json`, which `avosync install` takes.
pub const AVOCADO_ID: &str = "outerwordy";
/// The Avocado Sync command line, as `build.sh --install` links it onto `PATH`.
const AVOSYNC: &str = "avosync";
/// The same binary inside the installed toolbox, for a Mac without the link.
pub const AVOSYNC_IN_APP: &str = "/Applications/AVOCADO SYNC.app/Contents/MacOS/AvocadoSync";
/// What the update button says when there is nothing to hand the install to.
pub const NO_AVOSYNC: &str = "Install Avocado Sync to update Outerwordy";
const NOTES_MAX: usize = 600;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Update {
    pub tag: String,
    pub version: String,
    pub notes: String,
    pub url: String,
}

fn parts(v: &str) -> Vec<u64> {
    v.trim_start_matches('v').split('.').map(|p| p.parse().unwrap_or(0)).collect()
}

/// Whether `candidate` is a later version than `current` (numeric, `v` prefix ignored).
pub fn newer(candidate: &str, current: &str) -> bool {
    parts(candidate) > parts(current)
}

/// Whether `tag` is a stable `vX.Y.Z` tag; Avocado Sync's betas carry a suffix.
fn is_stable_tag(tag: &str) -> bool {
    let Some(numbers) = tag.strip_prefix('v') else { return false };
    let fields: Vec<&str> = numbers.split('.').collect();
    fields.len() == 3 && fields.iter().all(|f| !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()))
}

/// The `.app` bundle an executable lives in, when it is `<bundle>/Contents/MacOS/<exe>`.
pub fn bundle_of(exe: &Path) -> Option<PathBuf> {
    let bundle = exe.parent()?.parent()?.parent()?;
    (bundle.extension()? == "app").then(|| bundle.to_path_buf())
}

/// Reads a `releases/latest` response: an update only when Avocado Sync published it as a stable
/// release (a `vX.Y.Z` tag with its manifest) and it is newer than `current`.
pub fn parse_release(body: &str, current: &str) -> Option<Update> {
    let v: Value = serde_json::from_str(body).ok()?;
    let has_manifest = v["assets"].as_array()?.iter().any(|a| a["name"] == MANIFEST_ASSET);
    let tag = v["tag_name"].as_str()?.to_owned();
    if !has_manifest || v["prerelease"] == true || !is_stable_tag(&tag) || !newer(&tag, current) {
        return None;
    }
    let notes: String = v["body"].as_str().unwrap_or("").chars().take(NOTES_MAX).collect();
    Some(Update { version: tag.trim_start_matches('v').to_owned(), tag, notes, url: v["html_url"].as_str().unwrap_or("").to_owned() })
}

fn run(cmd: &str, args: &[&str]) -> Result<String> {
    let out = Command::new(cmd).args(args).output().map_err(|e| Error::Other(format!("couldn't run {cmd}: {e}")))?;
    if !out.status.success() {
        return Err(Error::Other(format!("{cmd}: {}", String::from_utf8_lossy(&out.stderr).trim())));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// Looks for a newer release. `Ok(None)` when up to date or the repo has no release yet; an
/// error when `gh` is missing or has no access, so the window can say why there are no updates.
pub fn check(repo: &str, current: &str) -> Result<Option<Update>> {
    let out = Command::new("gh")
        .args(["api", &format!("repos/{repo}/releases/latest")])
        .output()
        .map_err(|e| Error::Other(format!("couldn't run gh: {e}")))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        // A repo without releases answers 404 too; only a missing login or access is worth a warning.
        if stderr.contains("HTTP 404") {
            return Ok(None);
        }
        // The API allows 5,000 calls an hour shared by every tool on the account; once other
        // sessions use them up, git still answers, so the button shows anyway.
        if let Some(found) = latest_tag(repo).filter(|tag| newer(tag, current)) {
            return Ok(Some(from_tag(repo, &found)));
        }
        return Err(Error::Other(format!("updates need GitHub access to {repo}: {}", stderr.trim())));
    }
    Ok(parse_release(&String::from_utf8_lossy(&out.stdout), current))
}

/// The highest `v*` tag on the repo, read through git rather than GitHub's rate-limited API.
fn latest_tag(repo: &str) -> Option<String> {
    let out = Command::new("git")
        .args(["-c", "credential.https://github.com.helper=!gh auth git-credential"])
        .args(["ls-remote", "--tags", "--refs", &format!("https://github.com/{repo}.git"), "v*"])
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .ok()?;
    out.status.success().then(|| highest_tag(&String::from_utf8_lossy(&out.stdout)))?
}

/// The highest stable version among `ls-remote` lines (`<sha>\trefs/tags/v1.2.3`).
fn highest_tag(listing: &str) -> Option<String> {
    listing
        .lines()
        .filter_map(|l| l.split("refs/tags/").nth(1))
        .filter(|t| is_stable_tag(t))
        .map(str::to_owned)
        .max_by_key(|t| parts(t))
}

/// An update known only from its tag: the notes wait for the release page.
fn from_tag(repo: &str, tag: &str) -> Update {
    Update { version: tag.trim_start_matches('v').to_owned(), tag: tag.to_owned(), notes: String::new(), url: format!("https://github.com/{repo}/releases/tag/{tag}") }
}

/// The version a bundle says it is, from its `Info.plist`.
pub fn bundle_version(bundle: &Path) -> Result<String> {
    let plist = bundle.join("Contents/Info.plist");
    run("/usr/libexec/PlistBuddy", &["-c", "Print :CFBundleShortVersionString", &plist.to_string_lossy()])
}

/// The version the copy at `exe` really is: the one stamped on the bundle around it, which is
/// what Avocado Sync releases and compares, else `built` (a dev run has no bundle). An automatic
/// publish stamps only the bundle, so `built` can be one release behind the copy it is in.
pub fn running_version(exe: &Path, built: &str) -> String {
    bundle_of(exe).and_then(|bundle| bundle_version(&bundle).ok()).filter(|v| !v.is_empty()).unwrap_or_else(|| built.to_owned())
}

fn is_executable(path: &Path) -> bool {
    path.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// Where the Avocado Sync command line is: `avosync` on `path` (the app adopts the login
/// shell's, which includes `~/.local/bin`), else `in_app` inside the installed toolbox.
pub fn find_avosync(path: Option<&OsStr>, in_app: &Path) -> Option<PathBuf> {
    let on_path = path.into_iter().flat_map(std::env::split_paths).map(|dir| dir.join(AVOSYNC));
    on_path.chain(std::iter::once(in_app.to_path_buf())).find(|p| is_executable(p))
}

/// Hands the install to Avocado Sync and waits for it. `avosync --restart` quits this app before
/// it swaps the bundle and opens the new copy, so it runs in its own process group, immune to
/// hangups and writing to `log` rather than a terminal that may close: it outlives us. Returns
/// only when Avocado Sync finished without quitting us (an error, or an app that wasn't running).
pub fn apply(log: &Path) -> Result<()> {
    let avosync = find_avosync(std::env::var_os("PATH").as_deref(), Path::new(AVOSYNC_IN_APP)).ok_or_else(|| Error::Other(NO_AVOSYNC.into()))?;
    install_with(&avosync, log)
}

/// Runs `avosync install outerwordy --restart` detached from our terminal and process group.
fn install_with(avosync: &Path, log: &Path) -> Result<()> {
    if let Some(dir) = log.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let out = File::create(log)?;
    let status = Command::new("/usr/bin/nohup")
        .arg(avosync)
        .args(["install", AVOCADO_ID, "--restart"])
        .stdin(Stdio::null())
        .stdout(out.try_clone()?)
        .stderr(out)
        .process_group(0)
        .status()
        .map_err(|e| Error::Other(format!("couldn't run {}: {e}", avosync.display())))?;
    if status.success() {
        return Ok(());
    }
    let said = std::fs::read_to_string(log).unwrap_or_default();
    Err(Error::Other(last_line(&said).unwrap_or("Avocado Sync couldn't install the update").to_owned()))
}

/// The last non-empty line of a log, where `avosync` puts its error, without its `error: ` tag.
fn last_line(log: &str) -> Option<&str> {
    let line = log.lines().map(str::trim).rfind(|l| !l.is_empty())?;
    Some(line.strip_prefix("error: ").unwrap_or(line))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions_numerically() {
        assert!(newer("v0.10.0", "0.9.3"));
        assert!(newer("0.2.0", "0.1.9"));
        assert!(!newer("v0.2.0", "0.2.0"));
        assert!(!newer("0.1.0", "0.2.0"));
    }

    #[test]
    fn finds_the_bundle_around_an_executable() {
        let exe = Path::new("/Applications/Outerwordy.app/Contents/MacOS/outerwordy");
        assert_eq!(bundle_of(exe), Some(PathBuf::from("/Applications/Outerwordy.app")));
        assert_eq!(bundle_of(Path::new("/repo/target/debug/outerwordy")), None);
    }

    #[test]
    fn the_running_version_is_the_bundles_not_the_built_one() {
        let tmp = tempfile::tempdir().unwrap();
        let contents = tmp.path().join("Outerwordy.app/Contents");
        std::fs::create_dir_all(contents.join("MacOS")).unwrap();
        let plist = r#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>CFBundleShortVersionString</key><string>0.11.4</string></dict></plist>"#;
        std::fs::write(contents.join("Info.plist"), plist).unwrap();
        assert_eq!(running_version(&contents.join("MacOS/outerwordy-desktop"), "0.11.3"), "0.11.4");
    }

    #[test]
    fn outside_a_bundle_the_running_version_is_the_built_one() {
        assert_eq!(running_version(Path::new("/repo/target/debug/outerwordy-desktop"), "0.11.3"), "0.11.3");
        assert_eq!(running_version(Path::new("/nowhere/Gone.app/Contents/MacOS/x"), "0.11.3"), "0.11.3");
    }

    #[test]
    fn a_bundle_without_a_readable_version_falls_back_to_the_built_one() {
        let tmp = tempfile::tempdir().unwrap();
        let contents = tmp.path().join("Outerwordy.app/Contents");
        std::fs::create_dir_all(&contents).unwrap();
        std::fs::write(contents.join("Info.plist"), "not a plist").unwrap();
        assert_eq!(running_version(&contents.join("MacOS/outerwordy-desktop"), "0.11.3"), "0.11.3");
    }

    #[test]
    fn the_highest_stable_tag_wins_numerically() {
        let listing = "a\trefs/tags/v0.8.9\nb\trefs/tags/v0.8.24\nc\trefs/tags/v0.8.10\nd\trefs/tags/v0.9.0-beta.1\n";
        assert_eq!(highest_tag(listing).as_deref(), Some("v0.8.24"));
        assert_eq!(highest_tag(""), None);
    }

    #[test]
    fn only_an_avocado_stable_release_is_an_update() {
        let body = |tag: &str, asset: &str, pre: bool| {
            format!(r#"{{"tag_name":"{tag}","prerelease":{pre},"body":"notes","html_url":"u","assets":[{{"name":"{asset}"}},{{"name":"icon.png"}}]}}"#)
        };
        let found = parse_release(&body("v0.9.0", MANIFEST_ASSET, false), "0.8.40").expect("newer Avocado release");
        assert_eq!((found.tag.as_str(), found.version.as_str(), found.notes.as_str()), ("v0.9.0", "0.9.0", "notes"));
        assert_eq!(parse_release(&body("v0.8.40", MANIFEST_ASSET, false), "0.8.40"), None, "same version");
        assert_eq!(parse_release(&body("v0.9.0", "Outerwordy-macos-arm64.tar.gz", false), "0.8.40"), None, "legacy release");
        assert_eq!(parse_release(&body("v0.9.0", MANIFEST_ASSET, true), "0.8.40"), None, "prerelease");
        assert_eq!(parse_release(&body("v0.9.0-beta.1", MANIFEST_ASSET, false), "0.8.40"), None, "beta tag");
    }

    fn executable(path: &Path) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn avosync_is_found_on_path_first_then_in_the_app() {
        let tmp = tempfile::tempdir().unwrap();
        let (empty, bin) = (tmp.path().join("empty"), tmp.path().join("bin"));
        std::fs::create_dir_all(&empty).unwrap();
        let in_app = tmp.path().join("AVOCADO SYNC.app/Contents/MacOS/AvocadoSync");
        let path = std::env::join_paths([&empty, &bin]).unwrap();

        assert_eq!(find_avosync(Some(&path), &in_app), None, "not installed");
        executable(&in_app);
        assert_eq!(find_avosync(Some(&path), &in_app), Some(in_app.clone()), "only the app");
        assert_eq!(find_avosync(None, &in_app), Some(in_app.clone()), "no PATH at all");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join(AVOSYNC), "not executable").unwrap();
        assert_eq!(find_avosync(Some(&path), &in_app), Some(in_app.clone()), "skips a file that can't run");
        executable(&bin.join(AVOSYNC));
        assert_eq!(find_avosync(Some(&path), &in_app), Some(bin.join(AVOSYNC)), "PATH wins");
    }

    #[test]
    fn avosync_gets_the_install_command_and_its_error_comes_back() {
        let tmp = tempfile::tempdir().unwrap();
        let fake = tmp.path().join("avosync");
        executable(&fake);
        std::fs::write(&fake, "#!/bin/sh\necho \"$@\"\necho 'error: signature invalid' >&2\nexit 1\n").unwrap();
        let log = tmp.path().join("logs/update.log");
        let failed = install_with(&fake, &log).unwrap_err();
        assert_eq!(failed.to_string(), Error::Other("signature invalid".into()).to_string());
        assert!(std::fs::read_to_string(&log).unwrap().starts_with("install outerwordy --restart\n"));

        std::fs::write(&fake, "#!/bin/sh\nexit 0\n").unwrap();
        assert!(install_with(&fake, &log).is_ok());
    }

    #[test]
    fn no_avosync_anywhere_says_to_install_avocado_sync() {
        let missing = Path::new("/nonexistent/AvocadoSync");
        assert_eq!(find_avosync(Some(OsStr::new("/nonexistent")), missing), None);
        assert!(NO_AVOSYNC.contains("Avocado Sync"));
    }

    #[test]
    fn the_error_is_the_last_line_avosync_printed() {
        assert_eq!(last_line("downloading\nerror: signature invalid\n\n"), Some("signature invalid"));
        assert_eq!(last_line("  \n"), None);
    }
}
