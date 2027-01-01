//! The `outerwordy/v1` envelope: what ChatGPT, Claude and the CLI hand us, and how it merges.
//!
//! Rules: scalars replace, `null` clears; `tags` and `resources` union by value; `decisions`
//! append and ignore duplicates by date and text; unknown fields are kept. `stage` is accepted
//! as a convenience and translated into the facts that drive it. `op: replace` skips the merge
//! and stores the given record as is, for the raw editor.

mod moves;
mod notes;

pub use moves::merge_moves;
pub use notes::merge_notes;

use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::model::{Project, Touch};
use crate::{Error, Result, SCHEMA};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Op {
    Upsert,
    Archive,
    Replace,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Envelope {
    pub schema: String,
    pub op: Op,
    pub project: Value,
}

impl Envelope {
    /// Parses and validates the envelope shape. Field-level validation happens on merge.
    pub fn parse(text: &str) -> Result<Envelope> {
        let text = strip_fence(text);
        let env: Envelope = serde_json::from_str(text).map_err(|e| Error::Invalid(e.to_string()))?;
        if env.schema != SCHEMA {
            return Err(Error::Invalid(format!("schema must be {SCHEMA}, got {}", env.schema)));
        }
        let id = env.id()?;
        if !Project::valid_id(&id) {
            return Err(Error::Invalid(format!("project.id `{id}` is not a lowercase slug")));
        }
        Ok(env)
    }

    pub fn id(&self) -> Result<String> {
        self.project
            .get("id")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| Error::Invalid("project.id is required".into()))
    }
}

/// Splits pasted text into envelopes: one block, or a JSON list of them (a file written to bring
/// many projects in at once). Each comes back as its own text, ready for `Envelope::parse`.
pub fn split_envelopes(text: &str) -> Result<Vec<String>> {
    match serde_json::from_str(strip_fence(text)).map_err(|e| Error::Invalid(e.to_string()))? {
        Value::Array(items) if items.is_empty() => Err(Error::Invalid("the list holds no envelopes".into())),
        Value::Array(items) => Ok(items.iter().map(Value::to_string).collect()),
        one => Ok(vec![one.to_string()]),
    }
}

/// Accepts the block as ChatGPT prints it, with or without a ```json fence.
fn strip_fence(text: &str) -> &str {
    let t = text.trim();
    if let Some(rest) = t.strip_prefix("```") {
        let rest = rest.trim_start_matches(|c: char| c.is_ascii_alphabetic());
        return rest.trim_end_matches("```").trim();
    }
    t
}

/// One field that would change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Change {
    pub field: String,
    pub before: Option<String>,
    pub after: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Preview {
    pub id: String,
    pub creates: bool,
    pub changes: Vec<Change>,
    pub project: Project,
}

/// Computes the merged record without writing it.
pub fn preview_envelope(existing: Option<&Project>, env: &Envelope, actor: &str, via: &str) -> Result<Preview> {
    let id = env.id()?;
    let patch = env
        .project
        .as_object()
        .ok_or_else(|| Error::Invalid("project must be an object".into()))?;
    let before: Map<String, Value> = match existing {
        Some(p) => serde_json::to_value(p)?.as_object().cloned().unwrap_or_default(),
        None => Map::new(),
    };
    let mut after = if env.op == Op::Replace { Map::new() } else { before.clone() };

    for (k, v) in patch {
        match k.as_str() {
            "stage" => apply_stage(&mut after, v)?,
            "links" => union(&mut after, "resources", v),
            "tags" | "resources" | "parkedPrs" if env.op != Op::Replace => union(&mut after, k, v),
            "decisions" => append_decisions(&mut after, v),
            // Moves and notes live in their own files; `write::plan_write` routes them there.
            "moves" | "notes" => {}
            _ => {
                if v.is_null() {
                    after.remove(k);
                } else {
                    after.insert(k.clone(), v.clone());
                }
            }
        }
    }
    if env.op == Op::Archive {
        after.insert("archived".into(), Value::Bool(true));
    }
    if existing.is_none() {
        if after.get("title").and_then(Value::as_str).is_none() || after.get("domain").is_none() {
            return Err(Error::UnknownProject(id));
        }
        after.entry("owner").or_insert_with(|| Value::String(actor.to_owned()));
    }
    if after.get("waitingOn").is_some_and(|w| !w.is_null()) && !before.contains_key("waitingOn") {
        after.insert("waitingSince".into(), serde_json::to_value(Utc::now())?);
    }
    if after.get("waitingOn").is_none_or(Value::is_null) {
        after.remove("waitingSince");
    }
    after.insert(
        "touched".into(),
        serde_json::to_value(Touch { at: Utc::now(), by: actor.to_owned(), via: via.to_owned() })?,
    );

    let project: Project = serde_json::from_value(Value::Object(after.clone()))
        .map_err(|e| Error::Invalid(format!("after merge: {e}")))?;
    let changes = diff(&before, &after);
    Ok(Preview { id, creates: existing.is_none(), changes, project })
}

/// `stage` from a chat is a hint about facts, not a stored field.
fn apply_stage(after: &mut Map<String, Value>, v: &Value) -> Result<()> {
    let Some(stage) = v.as_str() else { return Ok(()) };
    match stage {
        "now" => {
            after.insert("workedAt".into(), serde_json::to_value(Utc::now())?);
            after.remove("waitingOn");
            after.remove("shelvedAt");
        }
        "blocked" | "waiting" => {
            if after.get("waitingOn").is_none_or(Value::is_null) {
                return Err(Error::Invalid("stage blocked needs waitingOn".into()));
            }
            after.remove("shelvedAt");
        }
        "ideas" | "idea" | "later" | "parked" => {
            after.remove("waitingOn");
            after.remove("shelvedAt");
            after.insert("pinned".into(), Value::Bool(false));
        }
        "shelf" | "done" | "shipped" => {
            after.insert("shelvedAt".into(), Value::String(Utc::now().date_naive().to_string()));
            after.remove("waitingOn");
        }
        other => return Err(Error::Invalid(format!("unknown stage `{other}`"))),
    }
    Ok(())
}

fn union(after: &mut Map<String, Value>, key: &str, v: &Value) {
    let Some(add) = v.as_array() else {
        if v.is_null() { after.remove(key); }
        return;
    };
    let mut cur = after.get(key).and_then(Value::as_array).cloned().unwrap_or_default();
    for item in add {
        if !cur.contains(item) {
            cur.push(item.clone());
        }
    }
    after.insert(key.to_owned(), Value::Array(cur));
}

fn append_decisions(after: &mut Map<String, Value>, v: &Value) {
    let Some(add) = v.as_array() else { return };
    let mut cur = after.get("decisions").and_then(Value::as_array).cloned().unwrap_or_default();
    let same = |a: &Value, b: &Value| a.get("date") == b.get("date") && a.get("text") == b.get("text");
    for d in add {
        if !cur.iter().any(|c| same(c, d)) {
            cur.push(d.clone());
        }
    }
    after.insert("decisions".into(), Value::Array(cur));
}

fn diff(before: &Map<String, Value>, after: &Map<String, Value>) -> Vec<Change> {
    let mut keys: Vec<&String> = before.keys().chain(after.keys()).collect();
    keys.sort();
    keys.dedup();
    keys.into_iter()
        .filter(|k| k.as_str() != "touched")
        .filter(|k| before.get(*k) != after.get(*k))
        .map(|k| Change { field: k.clone(), before: before.get(k).map(render), after: after.get(k).map(render) })
        .collect()
}

fn render(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().map(render).collect::<Vec<_>>().join(" · "),
        Value::Object(o) => o.get("text").or(o.get("label")).map(render).unwrap_or_else(|| v.to_string()),
        other => other.to_string(),
    }
}

/// Merges and returns the record to store.
pub fn apply_envelope(existing: Option<&Project>, env: &Envelope, actor: &str, via: &str) -> Result<Project> {
    Ok(preview_envelope(existing, env, actor, via)?.project)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(json: &str) -> Envelope {
        Envelope::parse(json).unwrap()
    }

    #[test]
    fn pasted_text_is_one_envelope_or_a_list_of_them() {
        let one = r#"{"schema":"outerwordy/v1","op":"upsert","project":{"id":"a"}}"#;
        assert_eq!(split_envelopes(one).unwrap().len(), 1);
        let parts = split_envelopes(&format!("```json\n[{one},{}]\n```", one.replace("\"a\"", "\"b\""))).unwrap();
        assert_eq!(parts.iter().map(|p| env(p).id().unwrap()).collect::<Vec<_>>(), ["a", "b"]);
        assert!(split_envelopes("[]").is_err() && split_envelopes("not json").is_err());
    }

    #[test]
    fn creates_with_title_and_domain_only() {
        let e = env(r#"{"schema":"outerwordy/v1","op":"upsert","project":{"id":"cv-expander","title":"CV expander","domain":"electronics","next":"Order parts","waitingOn":"parts order"}}"#);
        let p = preview_envelope(None, &e, "dor", "paste").unwrap();
        assert!(p.creates);
        assert_eq!(p.project.owner, "dor");
        assert!(p.project.waiting_since.is_some());
    }

    #[test]
    fn refuses_unknown_project_without_title() {
        let e = env(r#"{"schema":"outerwordy/v1","op":"upsert","project":{"id":"ghost","next":"x"}}"#);
        assert!(matches!(preview_envelope(None, &e, "a", "cli"), Err(Error::UnknownProject(_))));
    }

    #[test]
    fn merges_lists_and_clears_with_null() {
        let e = env(r#"{"schema":"outerwordy/v1","op":"upsert","project":{"id":"p","title":"P","domain":"software","tags":["a"],"waitingOn":"x","links":[{"label":"Docs","url":"https://x"}]}}"#);
        let p1 = apply_envelope(None, &e, "alina", "cli").unwrap();
        assert_eq!(p1.resources.len(), 1, "links alias lands in resources");
        let e2 = env(r#"{"schema":"outerwordy/v1","op":"upsert","project":{"id":"p","tags":["a","b"],"waitingOn":null,"decisions":[{"date":"2026-11-16","text":"d","by":"chatgpt"}]}}"#);
        let pv = preview_envelope(Some(&p1), &e2, "alina", "paste").unwrap();
        assert_eq!(pv.project.tags, vec!["a", "b"]);
        assert!(pv.project.waiting_on.is_none() && pv.project.waiting_since.is_none());
        assert_eq!(pv.project.decisions.len(), 1);
        assert!(pv.changes.iter().any(|c| c.field == "waitingOn" && c.after.is_none()));
        let again = apply_envelope(Some(&pv.project), &e2, "alina", "paste").unwrap();
        assert_eq!(again.decisions.len(), 1, "duplicate decision ignored");
    }

    #[test]
    fn parking_adds_to_what_the_other_person_parked() {
        let e = env(r#"{"schema":"outerwordy/v1","op":"upsert","project":{"id":"p","title":"P","domain":"web","parkedPrs":[3]}}"#);
        let theirs = apply_envelope(None, &e, "dor", "app").unwrap();
        let mine = env(r#"{"schema":"outerwordy/v1","op":"upsert","project":{"id":"p","parkedPrs":[3,7]}}"#);
        assert_eq!(apply_envelope(Some(&theirs), &mine, "alina", "app").unwrap().parked_prs, vec![3, 7]);
    }

    #[test]
    fn stage_hint_sets_facts_and_fence_is_stripped() {
        let e = env("```json\n{\"schema\":\"outerwordy/v1\",\"op\":\"upsert\",\"project\":{\"id\":\"p\",\"title\":\"P\",\"domain\":\"music\",\"stage\":\"shelf\"}}\n```");
        let p = apply_envelope(None, &e, "a", "paste").unwrap();
        assert!(p.shelved_at.is_some());
    }

    #[test]
    fn replace_drops_fields_left_out() {
        let e = env(r#"{"schema":"outerwordy/v1","op":"upsert","project":{"id":"p","title":"P","domain":"web","tags":["x"],"next":"n"}}"#);
        let p1 = apply_envelope(None, &e, "a", "cli").unwrap();
        let e2 = env(r#"{"schema":"outerwordy/v1","op":"replace","project":{"id":"p","title":"P2","domain":"web","owner":"a"}}"#);
        let p2 = apply_envelope(Some(&p1), &e2, "a", "app").unwrap();
        assert!(p2.tags.is_empty() && p2.next.is_none() && p2.title == "P2");
    }

    #[test]
    fn archive_hides() {
        let e = env(r#"{"schema":"outerwordy/v1","op":"archive","project":{"id":"p","title":"P","domain":"web"}}"#);
        assert!(apply_envelope(None, &e, "a", "cli").unwrap().archived);
    }

    #[test]
    fn category_is_set_and_cleared_like_any_scalar() {
        let e = env(r#"{"schema":"outerwordy/v1","op":"upsert","project":{"id":"p","title":"P","domain":"web","category":"Elektron"}}"#);
        let p1 = apply_envelope(None, &e, "a", "cli").unwrap();
        assert_eq!(p1.category.as_deref(), Some("Elektron"));
        let clear = env(r#"{"schema":"outerwordy/v1","op":"upsert","project":{"id":"p","category":null}}"#);
        assert!(apply_envelope(Some(&p1), &clear, "a", "cli").unwrap().category.is_none());
    }
}
