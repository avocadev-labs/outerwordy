//! The project record as stored in `projects/<id>/project.json`.

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

/// What kind of thing a project is. Decides the creature's species and colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Domain {
    Software,
    Music,
    Electronics,
    Web,
    Hardware,
    Design,
    Learning,
}

impl Domain {
    pub const ALL: [Domain; 7] = [
        Domain::Software,
        Domain::Music,
        Domain::Electronics,
        Domain::Web,
        Domain::Hardware,
        Domain::Design,
        Domain::Learning,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Domain::Software => "software",
            Domain::Music => "music",
            Domain::Electronics => "electronics",
            Domain::Web => "web",
            Domain::Hardware => "hardware",
            Domain::Design => "design",
            Domain::Learning => "learning",
        }
    }
}

/// A decision taken in a chat, kept as a short log line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Decision {
    pub date: NaiveDate,
    pub text: String,
    /// Who decided: `alina`, `dor`, `chatgpt`, `claude`.
    pub by: String,
}

/// Something the project leans on: a URL or a path on this machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resource {
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

/// The last time anyone edited the record, and how.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Touch {
    pub at: DateTime<Utc>,
    pub by: String,
    /// `paste`, `cli`, `app`, `session`.
    pub via: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub one_liner: Option<String>,
    /// A few paragraphs: what it is, why, how far. Markdown-ish plain text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub domain: Domain,
    /// The person's own grouping on the Apps screen ("Elektron", "Web"). Free text, unlike `domain`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    pub owner: String,
    #[serde(default)]
    pub collaborators: Vec<String>,
    /// The one sentence that says what to do next. The card shows it; review nags for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
    /// Set when the project cannot move until something outside the code happens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waiting_on: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waiting_since: Option<DateTime<Utc>>,
    /// Set when the project shipped. The creature is complete from then on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shelved_at: Option<NaiveDate>,
    /// Keeps the project in Now regardless of recent work.
    #[serde(default)]
    pub pinned: bool,
    /// The released version someone tried and answered for, good or bad, on the Status view.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tried_version: Option<String>,
    /// Open pull requests parked for later, so the Status view stops calling them stuck.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parked_prs: Vec<u32>,
    /// Dropped. Hidden from every screen, kept in git history.
    #[serde(default)]
    pub archived: bool,
    #[serde(default)]
    pub decisions: Vec<Decision>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_path: Option<String>,
    #[serde(default, alias = "links")]
    pub resources: Vec<Resource>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// Last time real work happened: a Claude session, a commit, or `ow touch`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worked_at: Option<DateTime<Utc>>,
    /// Plan progress typed in by hand or by an assistant. GitHub, when linked, overrides it at runtime.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<Plan>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub touched: Option<Touch>,
    /// Fields this version does not know. Kept verbatim so a newer app or ChatGPT never loses data.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub done: u32,
    pub total: u32,
    #[serde(default)]
    pub open_prs: u32,
    #[serde(default)]
    pub merged_prs: u32,
}

impl Project {
    /// Fraction of the creature revealed: 1.0 on the shelf, else `plan` progress (GitHub's when given).
    pub fn progress(&self, github_plan: Option<Plan>) -> f32 {
        if self.shelved_at.is_some() {
            return 1.0;
        }
        match github_plan.or(self.plan) {
            Some(Plan { done, total, .. }) if total > 0 => (done as f32 / total as f32).clamp(0.0, 1.0),
            _ => 0.0,
        }
    }

    /// Lowercase slug: letters, digits and dashes only, never empty.
    /// Whether `login` owns the project or collaborates on it. The data repo is shared, so this
    /// is what decides whose screens a project appears on.
    pub fn involves(&self, login: &str) -> bool {
        std::iter::once(&self.owner).chain(&self.collaborators).any(|who| who.eq_ignore_ascii_case(login))
    }

    /// Whether any of `names` is involved: a person's login plus the GitHub organisations they
    /// belong to, so a repo moved into a shared organisation stays on its members' screens.
    pub fn involves_any(&self, names: &[String]) -> bool {
        names.iter().any(|name| self.involves(name))
    }

    pub fn valid_id(id: &str) -> bool {
        !id.is_empty()
            && id.len() <= 64
            && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            && !id.starts_with('-')
            && !id.ends_with('-')
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_involves_its_owner_and_collaborators_only() {
        let p: Project = serde_json::from_value(serde_json::json!({"id":"p","title":"P","domain":"web","owner":"Alina-sul","collaborators":["dorefraim-dev"]})).unwrap();
        assert!(p.involves("alina-sul") && p.involves("dorefraim-dev") && !p.involves("someone"));
    }

    #[test]
    fn an_organisation_project_involves_its_members() {
        let p: Project = serde_json::from_value(serde_json::json!({"id":"p","title":"P","domain":"web","owner":"avocadev-labs"})).unwrap();
        assert!(p.involves_any(&["Alina-sul".into(), "avocadev-labs".into()]) && !p.involves_any(&["Alina-sul".into()]));
    }
}
