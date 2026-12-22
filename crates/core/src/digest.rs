//! Summarize and Explain: Claude's latest message in a session, retold short in the person's
//! language. Long end-of-task reports get skipped; five lines get read. The message comes from the
//! session's transcript and one small headless Claude run rewrites it. That run uses no tools,
//! leaves no session behind and never touches the working session itself. The same transcript
//! reading gives ⌘A the whole conversation and ⌘⇧A the latest answer, word for word.

use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ask::{language, run_claude};
use crate::session_state::transcript_tail;
use crate::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DigestKind {
    /// The few things worth knowing, and what is needed from the person.
    Summarize,
    /// What it means in plain words, for someone not deep in the code.
    Explain,
}

/// The latest turn of a session: what the person asked and everything Claude wrote back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exchange {
    pub asked: Option<String>,
    pub said: String,
}

/// A small fast model: this is rewriting, not thinking, and the person is waiting.
const MODEL: &str = "haiku";
/// The end of the turn carries the verdict, so a very long turn keeps its end.
const SAID_MAX: usize = 24_000;
const ASKED_MAX: usize = 1_500;

fn text_blocks(content: &Value) -> Vec<&str> {
    let blocks = content.as_array().map(Vec::as_slice).unwrap_or_default();
    blocks.iter().filter(|b| b["type"] == "text").filter_map(|b| b["text"].as_str()).collect()
}

/// What the person typed, when this user entry is a prompt and not a tool result or a notice.
fn prompt_of(entry: &Value) -> Option<String> {
    if entry["isMeta"] == true {
        return None;
    }
    let content = &entry["message"]["content"];
    let text = content.as_str().map(str::to_owned).unwrap_or_else(|| text_blocks(content).join("\n"));
    (!text.trim().is_empty()).then_some(text)
}

fn last_chars(s: &str, max: usize) -> String {
    let skip = s.chars().count().saturating_sub(max);
    s.chars().skip(skip).collect()
}

/// Reads Claude's latest message out of transcript text: the newest turn in which Claude wrote
/// something, with the prompt that started it. A turn still waiting for its first words, or one
/// that only ran tools, falls back to the turn before, so there is something to read whenever
/// Claude has written anything at all.
pub fn last_exchange(tail: &str) -> Option<Exchange> {
    let mut asked = None;
    let mut said: Vec<String> = Vec::new();
    let mut latest = None;
    for entry in tail.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok()) {
        if entry["isSidechain"] == true {
            continue;
        }
        match entry["type"].as_str() {
            Some("user") => {
                if let Some(prompt) = prompt_of(&entry) {
                    asked = Some(last_chars(&prompt, ASKED_MAX));
                    said.clear();
                }
            }
            Some("assistant") => {
                said.extend(text_blocks(&entry["message"]["content"]).into_iter().map(str::to_owned));
                let joined = said.join("\n\n");
                if !joined.trim().is_empty() {
                    latest = Some(Exchange { asked: asked.clone(), said: last_chars(&joined, SAID_MAX) });
                }
            }
            _ => {}
        }
    }
    latest
}

/// Claude's latest answer, as ⌘⇧A copies it: the last stretch of text it wrote with no tool call
/// or prompt in between, taken from the newest finished turn (`stop_reason` `end_turn`), so a
/// progress note written while Claude is still working, or before a tool call, is left out. A
/// transcript that records no finished turn falls back to the newest stretch.
pub fn last_answer(tail: &str) -> Option<String> {
    let mut stretch: Vec<String> = Vec::new();
    let mut newest: Option<String> = None;
    let mut finished: Option<String> = None;
    // Set once an entry of the current stretch ends a turn; one message can span several entries.
    let mut ends_turn = false;
    let mut close = |stretch: &mut Vec<String>, ends_turn: &mut bool| {
        let text = stretch.join("\n\n");
        if !text.trim().is_empty() {
            if *ends_turn {
                finished = Some(text.clone());
            }
            newest = Some(text);
        }
        stretch.clear();
        *ends_turn = false;
    };
    for entry in tail.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok()) {
        if entry["isSidechain"] == true {
            continue;
        }
        match entry["type"].as_str() {
            Some("user") if prompt_of(&entry).is_some() => close(&mut stretch, &mut ends_turn),
            Some("assistant") => {
                for block in entry["message"]["content"].as_array().map(Vec::as_slice).unwrap_or_default() {
                    match block["type"].as_str() {
                        Some("text") => stretch.extend(block["text"].as_str().map(str::to_owned)),
                        Some("tool_use") => close(&mut stretch, &mut ends_turn),
                        _ => {}
                    }
                }
                ends_turn |= entry["message"]["stop_reason"] == "end_turn";
            }
            _ => {}
        }
    }
    close(&mut stretch, &mut ends_turn);
    finished.or(newest)
}

/// The text between `<tag>` and `</tag>` in `s`, trimmed.
fn tagged<'a>(s: &'a str, tag: &str) -> Option<&'a str> {
    let start = s.find(&format!("<{tag}>"))? + tag.len() + 2;
    let end = start + s[start..].find(&format!("</{tag}>"))?;
    Some(s[start..end].trim())
}

/// A prompt as the copied conversation shows it: a slash command the person typed becomes
/// `/name args` again. None for what Claude Code wrote itself: command output, background task
/// notices and the interrupt marker.
fn shown_prompt(prompt: &str) -> Option<String> {
    let p = prompt.trim();
    if ["<local-command-", "<task-notification>", "[Request interrupted"].iter().any(|tag| p.starts_with(tag)) {
        return None;
    }
    match tagged(p, "command-name") {
        Some(name) => Some([name, tagged(p, "command-args").unwrap_or_default()].join(" ").trim().to_owned()),
        None => Some(p.to_owned()),
    }
}

/// The whole conversation, as ⌘A copies it: every prompt the person typed and, after each, what
/// Claude answered, without its progress notes. A stretch of Claude's text counts as an answer
/// unless a tool call came right after it; tool output, subagents and compaction summaries are
/// left out. None when nobody has written anything yet.
pub fn conversation(transcript: &str) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    let mut stretch: Vec<String> = Vec::new();
    let keep = |stretch: &mut Vec<String>, parts: &mut Vec<String>| {
        let text = stretch.join("\n\n");
        if !text.trim().is_empty() {
            parts.push(format!("Claude:\n{}", text.trim()));
        }
        stretch.clear();
    };
    for entry in transcript.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok()) {
        if entry["isSidechain"] == true || entry["isCompactSummary"] == true {
            continue;
        }
        match entry["type"].as_str() {
            Some("user") => {
                if let Some(prompt) = prompt_of(&entry) {
                    // An interrupted turn's last words stay its own, not the next answer's.
                    keep(&mut stretch, &mut parts);
                    parts.extend(shown_prompt(&prompt).map(|p| format!("You:\n{p}")));
                }
            }
            Some("assistant") => {
                for block in entry["message"]["content"].as_array().map(Vec::as_slice).unwrap_or_default() {
                    match block["type"].as_str() {
                        Some("text") => stretch.extend(block["text"].as_str().map(str::to_owned)),
                        Some("tool_use") => stretch.clear(),
                        _ => {}
                    }
                }
                // A note whose tool call lands in the next entry is still a progress note.
                if entry["message"]["stop_reason"] == "tool_use" {
                    stretch.clear();
                }
            }
            _ => {}
        }
    }
    keep(&mut stretch, &mut parts);
    (!parts.is_empty()).then(|| parts.join("\n\n"))
}

/// The whole prompt for one digest run.
pub fn build_prompt(kind: DigestKind, exchange: &Exchange, lang: &str) -> String {
    let lang = language(lang);
    let task = match kind {
        DigestKind::Summarize => format!(
            "Summarize it in {lang} for a person who will not read the original. At most five short lines, each starting with \"• \": what was done or found, what was decided or is recommended, anything that failed or is unverified. \
             Then one last line starting with \"→ \": what the person has to do or decide now, or that nothing is needed."
        ),
        DigestKind::Explain => format!(
            "Explain it in {lang}, in plain words, to a smart person who is not deep in this code: what it means and why it matters, in at most 120 words. \
             If it asks the person to choose, list the options, one line each starting with \"• \", and say which one you would pick and why. \
             Then one last line starting with \"→ \": what the person has to do or decide now, or that nothing is needed."
        ),
    };
    let asked = exchange.asked.as_deref().map(|a| format!("The person asked:\n{a}\n\n")).unwrap_or_default();
    format!(
        "Below is the latest turn of a Claude Code working session. Earlier paragraphs are progress notes; the end is Claude's final message and matters most.\n\n\
         {asked}Claude wrote:\n{}\n\n{task}\n\
         Plain text only: no markdown, no headings, no preamble. Keep file names, commands and code words exactly as written. Never invent anything the message does not say.",
        exchange.said
    )
}

/// Reads something from the end of a transcript, and from the whole file when the end does not
/// hold it: huge tool output can fill the tail while the message sits just before it.
pub fn from_transcript<T>(transcript: &Path, read: impl Fn(&str) -> Option<T>) -> Option<T> {
    transcript_tail(transcript).as_deref().and_then(&read).or_else(|| std::fs::read_to_string(transcript).ok().as_deref().and_then(&read))
}

/// Retells a session's latest message. Blocking: call it off the main thread.
pub fn run(transcript: &Path, kind: DigestKind, lang: &str) -> Result<String> {
    let exchange = from_transcript(transcript, last_exchange).ok_or_else(|| Error::Other("Claude has not written anything in this session yet".into()))?;
    let prompt = build_prompt(kind, &exchange, lang);
    // Outside any project, so no project instructions ride along and nothing is listed there.
    let answer = run_claude(&std::env::temp_dir(), &["-p", &prompt, "--output-format", "json", "--model", MODEL, "--tools", "", "--no-session-persistence"])?;
    Ok(answer.text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn line(v: Value) -> String {
        format!("{v}\n")
    }

    fn assistant(text: &str) -> String {
        line(json!({"type":"assistant","message":{"content":[{"type":"text","text":text},{"type":"tool_use","name":"Edit"}]}}))
    }

    #[test]
    fn the_latest_turn_is_the_last_prompt_and_what_followed() {
        let tail = [
            "{\"cut\":\"short".to_owned() + "\n",
            line(json!({"type":"user","message":{"content":"first question"}})),
            assistant("old answer"),
            line(json!({"type":"user","message":{"content":[{"type":"text","text":"fix the swing knob"}]}})),
            assistant("Looking at it."),
            line(json!({"type":"user","message":{"content":[{"type":"tool_result","content":"ok"}]}})),
            line(json!({"type":"assistant","isSidechain":true,"message":{"content":[{"type":"text","text":"subagent chatter"}]}})),
            line(json!({"type":"user","isMeta":true,"message":{"content":"a notice"}})),
            assistant("Fixed. Tests pass."),
        ]
        .concat();
        let exchange = last_exchange(&tail).unwrap();
        assert_eq!(exchange.asked.as_deref(), Some("fix the swing knob"));
        assert_eq!(exchange.said, "Looking at it.\n\nFixed. Tests pass.");
        assert_eq!(last_exchange(&line(json!({"type":"user","message":{"content":"hi"}}))), None, "nothing said yet");
    }

    fn says(text: &str) -> String {
        line(json!({"type":"assistant","message":{"content":[{"type":"text","text":text}]}}))
    }

    #[test]
    fn the_last_answer_is_the_text_after_the_last_tool_call() {
        let tail = [
            line(json!({"type":"user","message":{"content":"fix the swing knob"}})),
            assistant("Looking at it."),
            line(json!({"type":"user","message":{"content":[{"type":"tool_result","content":"ok"}]}})),
            says("Fixed the knob."),
            line(json!({"type":"assistant","isSidechain":true,"message":{"content":[{"type":"text","text":"subagent chatter"}]}})),
            says("Tests pass."),
        ]
        .concat();
        assert_eq!(last_answer(&tail).as_deref(), Some("Fixed the knob.\n\nTests pass."));
    }

    #[test]
    fn an_unanswered_prompt_leaves_the_previous_answer() {
        let waiting = [says("The old answer."), line(json!({"type":"user","message":{"content":"next please"}}))].concat();
        assert_eq!(last_answer(&waiting).as_deref(), Some("The old answer."));
        assert_eq!(last_answer(&line(json!({"type":"user","message":{"content":"hi"}}))), None, "nothing said yet");
    }

    fn ends_turn(text: &str) -> String {
        line(json!({"type":"assistant","message":{"stop_reason":"end_turn","content":[{"type":"text","text":text}]}}))
    }

    #[test]
    fn a_turn_still_running_leaves_the_last_finished_answer() {
        let tail = [
            line(json!({"type":"user","message":{"content":"first question"}})),
            assistant("Looking."),
            line(json!({"type":"user","message":{"content":[{"type":"tool_result","content":"ok"}]}})),
            ends_turn("The finished"),
            ends_turn("answer."),
            line(json!({"type":"user","message":{"content":"next"}})),
            line(json!({"type":"assistant","message":{"stop_reason":"tool_use","content":[{"type":"text","text":"Checking one more thing."}]}})),
        ]
        .concat();
        assert_eq!(last_answer(&tail).as_deref(), Some("The finished\n\nanswer."));
    }

    #[test]
    fn a_turn_without_words_yet_falls_back_to_the_last_answer() {
        let tail = [
            line(json!({"type":"user","message":{"content":"first question"}})),
            assistant("The answer."),
            line(json!({"type":"user","message":{"content":"now do it"}})),
            line(json!({"type":"assistant","message":{"content":[{"type":"tool_use","name":"Bash"}]}})),
        ]
        .concat();
        let exchange = last_exchange(&tail).unwrap();
        assert_eq!((exchange.asked.as_deref(), exchange.said.as_str()), (Some("first question"), "The answer."));
    }

    #[test]
    fn a_very_long_turn_keeps_its_end() {
        let exchange = last_exchange(&assistant(&format!("{}THE VERDICT", "x".repeat(SAID_MAX)))).unwrap();
        assert_eq!(exchange.said.chars().count(), SAID_MAX);
        assert!(exchange.said.ends_with("THE VERDICT") && exchange.asked.is_none());
    }

    #[test]
    fn the_prompt_names_the_language_and_the_shape() {
        let exchange = Exchange { asked: Some("why?".into()), said: "Because of X.".into() };
        let summary = build_prompt(DigestKind::Summarize, &exchange, "he");
        assert!(summary.contains("in Hebrew") && summary.contains("The person asked:\nwhy?") && summary.contains("Claude wrote:\nBecause of X."));
        let explain = build_prompt(DigestKind::Explain, &Exchange { asked: None, said: "S".into() }, "en");
        assert!(explain.contains("in English") && explain.contains("plain words") && !explain.contains("The person asked"));
    }

    #[test]
    fn the_conversation_keeps_prompts_and_answers_but_not_progress_notes() {
        let transcript = [
            line(json!({"type":"user","message":{"content":"fix the swing knob"}})),
            assistant("Looking at it."),
            line(json!({"type":"user","message":{"content":[{"type":"tool_result","content":"ok"}]}})),
            line(json!({"type":"assistant","message":{"stop_reason":"tool_use","content":[{"type":"text","text":"Running the tests."}]}})),
            line(json!({"type":"assistant","message":{"content":[{"type":"tool_use","name":"Bash"}]}})),
            line(json!({"type":"assistant","isSidechain":true,"message":{"content":[{"type":"text","text":"subagent chatter"}]}})),
            ends_turn("Fixed. Tests pass."),
            line(json!({"type":"user","message":{"content":"<local-command-stdout>cleared</local-command-stdout>"}})),
            line(json!({"type":"user","message":{"content":"<task-notification>agent done</task-notification>"}})),
            line(json!({"type":"user","isCompactSummary":true,"message":{"content":"summary of before"}})),
            line(json!({"type":"user","isMeta":true,"message":{"content":"a notice"}})),
            line(json!({"type":"user","message":{"content":[{"type":"text","text":"thanks, ship it"}]}})),
        ]
        .concat();
        assert_eq!(
            conversation(&transcript).as_deref(),
            Some("You:\nfix the swing knob\n\nClaude:\nFixed. Tests pass.\n\nYou:\nthanks, ship it")
        );
        assert_eq!(conversation(&assistant("Only a note before a tool.")), None, "nothing worth copying yet");
    }

    #[test]
    fn a_note_and_its_tool_call_in_separate_entries_is_still_a_note() {
        let transcript = [
            line(json!({"type":"user","message":{"content":"<command-message>review</command-message>\n<command-name>/review</command-name>\n<command-args>the knob</command-args>"}})),
            says("Let me look."),
            line(json!({"type":"assistant","message":{"content":[{"type":"tool_use","name":"Read"}]}})),
            line(json!({"type":"user","message":{"content":[{"type":"tool_result","content":"ok"}]}})),
            says("The knob is fine."),
            line(json!({"type":"user","message":{"content":[{"type":"text","text":"[Request interrupted by user]"}]}})),
            line(json!({"type":"user","message":{"content":"and the fader?"}})),
            says("Also fine."),
        ]
        .concat();
        assert_eq!(
            conversation(&transcript).as_deref(),
            Some("You:\n/review the knob\n\nClaude:\nThe knob is fine.\n\nYou:\nand the fader?\n\nClaude:\nAlso fine.")
        );
    }
}
