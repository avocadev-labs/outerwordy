//! Today: what each person's moves add up to and what they have in hand right now.

use chrono::{Local, NaiveDate};
use ow_core::presence::Presence;
use ow_core::progress::{self, Standing};
use ow_core::Move;
use serde::Serialize;

use super::ProjectView;

/// One person's day: their standing and what they have in hand right now.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PersonDay {
    pub login: String,
    pub standing: Standing,
    /// The project and move text they are on, from their presence file.
    pub on_project: Option<String>,
    pub doing: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Today {
    pub date: NaiveDate,
    pub me: PersonDay,
    pub others: Vec<PersonDay>,
}

fn today() -> NaiveDate {
    Local::now().date_naive()
}

fn person(all_moves: &[Move], login: &str, presence: Option<&Presence>) -> PersonDay {
    PersonDay {
        login: login.to_owned(),
        standing: progress::standing(all_moves, login, today(), progress::local_day),
        on_project: presence.and_then(|p| p.project.clone()),
        doing: presence.and_then(|p| p.doing.clone()),
    }
}

/// Built as part of the field load, from views that are already in hand. Everyone's moves count
/// toward everyone's standing.
pub fn build(views: &[ProjectView], me: &str, logins: &[String], presence: &[Presence]) -> Today {
    let all_moves: Vec<Move> = views.iter().flat_map(|v| v.moves.iter().cloned()).collect();
    Today {
        date: today(),
        me: person(&all_moves, me, None),
        others: logins.iter().filter(|l| l.as_str() != me).map(|l| person(&all_moves, l, presence.iter().find(|p| &p.login == l))).collect(),
    }
}
