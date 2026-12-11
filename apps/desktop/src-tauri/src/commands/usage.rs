//! The account and plan limits the Sessions rail shows.

use chrono::Utc;
use ow_core::usage::{self, Account, Limits};
use serde::Serialize;

#[derive(Serialize)]
pub struct UsageView {
    account: Option<Account>,
    limits: Option<Limits>,
}

/// Who is signed in to Claude Code and the last limits a session reported under that account.
/// Signed out, there are no limits to show.
#[tauri::command(async)]
pub fn usage_read() -> UsageView {
    let now = Utc::now();
    let account = usage::account();
    let limits = account.as_ref().and_then(|account| {
        let since = usage::signed_in_since(&usage::account_file(), account.email.as_deref(), now);
        usage::load(&usage::file(), account.email.as_deref(), since, now)
    });
    UsageView { account, limits }
}

/// Asks Claude for the limits now (one tiny request on the cheapest model) and reads the view
/// again. A failed ask leaves the last reading in place.
#[tauri::command(async)]
pub fn usage_refresh() -> UsageView {
    if let Some(account) = usage::account() {
        let _ = usage::probe(&usage::file(), account.email.as_deref());
    }
    usage_read()
}
