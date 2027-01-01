//! Stage is never stored. It is derived from facts the record and the machine already know.

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

use crate::model::Project;

/// Days since the last work signal that keep a project in Now.
pub const NOW_WINDOW_DAYS: i64 = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    /// Being worked on: pinned, or a work signal inside the window.
    Now,
    /// Cannot move until something outside the code happens.
    Blocked,
    /// Everything else that is not shipped: fresh ideas and paused work alike.
    Ideas,
    /// Shipped.
    Shelf,
}

impl Stage {
    pub const ALL: [Stage; 4] = [Stage::Now, Stage::Blocked, Stage::Ideas, Stage::Shelf];

    pub fn as_str(self) -> &'static str {
        match self {
            Stage::Now => "now",
            Stage::Blocked => "blocked",
            Stage::Ideas => "ideas",
            Stage::Shelf => "shelf",
        }
    }
}

/// Facts outside the record that influence the stage.
#[derive(Debug, Clone, Copy, Default)]
pub struct StageInput {
    /// Most recent Claude session activity for the project's local path.
    pub last_session_at: Option<DateTime<Utc>>,
    /// Most recent commit in the local repo.
    pub last_commit_at: Option<DateTime<Utc>>,
    /// Now, injectable for tests.
    pub now: Option<DateTime<Utc>>,
}

pub fn derive_stage(p: &Project, input: StageInput) -> Stage {
    if p.shelved_at.is_some() {
        return Stage::Shelf;
    }
    if p.waiting_on.is_some() {
        return Stage::Blocked;
    }
    if p.pinned {
        return Stage::Now;
    }
    let now = input.now.unwrap_or_else(Utc::now);
    let window = now - Duration::days(NOW_WINDOW_DAYS);
    let recent = |t: Option<DateTime<Utc>>| t.is_some_and(|t| t >= window);
    if recent(p.worked_at) || recent(input.last_session_at) || recent(input.last_commit_at) {
        Stage::Now
    } else {
        Stage::Ideas
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Domain;
    use chrono::TimeZone;

    fn project() -> Project {
        Project {
            id: "x".into(),
            title: "X".into(),
            one_liner: None,
            domain: Domain::Software,
            category: None,
            owner: "alina".into(),
            collaborators: vec![],
            next: None,
            waiting_on: None,
            waiting_since: None,
            shelved_at: None,
            pinned: false,
            tried_version: None,
            parked_prs: vec![],
            archived: false,
            description: None,
            decisions: vec![],
            repo: None,
            local_path: None,
            resources: vec![],
            tags: vec![],
            effort: None,
            worked_at: None,
            plan: None,
            touched: None,
            extra: Default::default(),
        }
    }

    fn at(day: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, day, 12, 0, 0).unwrap()
    }

    #[test]
    fn untouched_is_an_idea() {
        let p = project();
        assert_eq!(derive_stage(&p, StageInput { now: Some(at(20)), ..Default::default() }), Stage::Ideas);
    }

    #[test]
    fn recent_work_is_now_and_drifts_out() {
        let mut p = project();
        p.worked_at = Some(at(15));
        assert_eq!(derive_stage(&p, StageInput { now: Some(at(20)), ..Default::default() }), Stage::Now);
        assert_eq!(derive_stage(&p, StageInput { now: Some(at(28)), ..Default::default() }), Stage::Ideas);
    }

    #[test]
    fn session_counts_as_work() {
        let p = project();
        let input = StageInput { last_session_at: Some(at(19)), now: Some(at(20)), ..Default::default() };
        assert_eq!(derive_stage(&p, input), Stage::Now);
    }

    #[test]
    fn waiting_beats_recent_work_and_shelf_beats_all() {
        let mut p = project();
        p.worked_at = Some(at(20));
        p.waiting_on = Some("parts".into());
        assert_eq!(derive_stage(&p, StageInput { now: Some(at(20)), ..Default::default() }), Stage::Blocked);
        p.shelved_at = Some(at(20).date_naive());
        assert_eq!(derive_stage(&p, StageInput { now: Some(at(20)), ..Default::default() }), Stage::Shelf);
    }

    #[test]
    fn pinned_stays_now() {
        let mut p = project();
        p.pinned = true;
        assert_eq!(derive_stage(&p, StageInput { now: Some(at(20)), ..Default::default() }), Stage::Now);
    }
}
