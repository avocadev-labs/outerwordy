//! Settles a file two people changed between syncs. Called by the store when a pull stops on a
//! conflict: `base` is the last version both had, `upstream` is what came from GitHub, `local`
//! is this Mac's change. The local write is never thrown away without a reason.

use chrono::{DateTime, Utc};
use serde_json::{Map, Value};

fn object(text: Option<&str>) -> Option<Map<String, Value>> {
    serde_json::from_str::<Value>(text?).ok()?.as_object().cloned()
}

fn updated_at(obj: &Map<String, Value>) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(obj.get("updatedAt")?.as_str()?).ok().map(|d| d.with_timezone(&Utc))
}

/// Lists that only ever grow: both sides' additions are kept.
const GROWING: [&str; 1] = ["parkedPrs"];

/// Everything in `upstream`, then what only `local` has. `None` unless both are lists.
fn both(upstream: Option<&Value>, local: Option<&Value>) -> Option<Value> {
    let mut all = upstream?.as_array()?.clone();
    for item in local?.as_array()? {
        if !all.contains(item) {
            all.push(item.clone());
        }
    }
    Some(Value::Array(all))
}

/// Field by field: a field this Mac changed keeps its local value, every other field takes
/// what came from upstream.
fn three_way(base: &Map<String, Value>, upstream: &Map<String, Value>, local: &Map<String, Value>) -> Map<String, Value> {
    let mut out = upstream.clone();
    for key in base.keys().chain(local.keys()) {
        if local.get(key) == base.get(key) {
            continue;
        }
        if GROWING.contains(&key.as_str()) {
            if let Some(all) = both(upstream.get(key), local.get(key)) {
                out.insert(key.clone(), all);
                continue;
            }
        }
        match local.get(key) {
            Some(v) => out.insert(key.clone(), v.clone()),
            None => out.remove(key),
        };
    }
    out
}

/// The text to keep, or `None` when the file should not exist.
pub fn resolve(base: Option<&str>, upstream: Option<&str>, local: Option<&str>) -> Option<String> {
    let (Some(up), Some(loc)) = (object(upstream), object(local)) else {
        // Not two JSON records (a note, or one side removed the file): keep the local change if
        // there is one, else take upstream.
        return if local != base { local.or(upstream) } else { upstream }.map(str::to_owned);
    };
    let merged = match (updated_at(&up), updated_at(&loc)) {
        // A move: one person's whole edit wins, the newer one, so a state and its stamps stay consistent.
        (Some(u), Some(l)) => {
            if l >= u {
                loc
            } else {
                up
            }
        }
        _ => three_way(&object(base).unwrap_or_default(), &up, &loc),
    };
    serde_json::to_string_pretty(&Value::Object(merged)).ok().map(|t| t + "\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json(text: &str) -> Value {
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn a_record_merges_field_by_field() {
        let base = r#"{"id":"p","title":"P","next":"a","tags":["x"]}"#;
        let upstream = r#"{"id":"p","title":"P renamed","next":"a","tags":["x"]}"#;
        let local = r#"{"id":"p","title":"P","next":"b"}"#;
        let merged = json(&resolve(Some(base), Some(upstream), Some(local)).unwrap());
        assert_eq!(merged, json(r#"{"id":"p","title":"P renamed","next":"b"}"#), "their rename, my next, my removal of tags");
    }

    #[test]
    fn changes_parked_on_two_macs_are_all_kept() {
        let base = r#"{"id":"p","parkedPrs":[1]}"#;
        let upstream = r#"{"id":"p","parkedPrs":[1,2]}"#;
        let local = r#"{"id":"p","parkedPrs":[1,3]}"#;
        let merged = json(&resolve(Some(base), Some(upstream), Some(local)).unwrap());
        assert_eq!(merged, json(r#"{"id":"p","parkedPrs":[1,2,3]}"#));
    }

    #[test]
    fn the_newer_edit_of_a_move_wins_whole() {
        let older = r#"{"id":"m","text":"T","state":"doing","by":"dor","updatedAt":"2026-11-21T10:00:00Z"}"#;
        let newer = r#"{"id":"m","text":"T","state":"done","doneBy":"alina","updatedAt":"2026-11-21T10:05:00Z"}"#;
        assert_eq!(json(&resolve(None, Some(older), Some(newer)).unwrap()), json(newer));
        assert_eq!(json(&resolve(None, Some(newer), Some(older)).unwrap()), json(newer));
    }

    #[test]
    fn text_files_keep_the_local_change() {
        assert_eq!(resolve(Some("a"), Some("theirs"), Some("mine")).as_deref(), Some("mine"));
        assert_eq!(resolve(Some("a"), Some("theirs"), Some("a")).as_deref(), Some("theirs"));
        assert_eq!(resolve(Some("a"), Some("theirs"), None).as_deref(), Some("theirs"), "an edit beats a removal");
        assert_eq!(resolve(Some("a"), None, Some("mine")).as_deref(), Some("mine"));
    }
}
