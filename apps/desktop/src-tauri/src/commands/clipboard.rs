//! The Mac's clipboard for the terminal. The webview's own Copy does not see xterm's selection
//! and its Paste is unreliable, so the window copies and pastes through `pbcopy`, `pbpaste` and,
//! for a screenshot, AppleScript.

use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};

use serde::Serialize;

use super::image::new_image_path;
use super::{err, CmdResult};

/// What ⌘V puts into the terminal.
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Clip {
    Text { text: String },
    /// An image saved to a file; Claude Code attaches an image from its path.
    Image { path: String },
    Empty,
}

/// Tells `pbcopy` or `pbpaste` to use UTF-8. An app opened from the Finder has no locale, and
/// without one both fall back to Mac Roman, which turns Hebrew into question marks.
fn in_utf8(mut tool: Command) -> Command {
    tool.env("LC_ALL", "en_US.UTF-8");
    tool
}

/// Puts `text` on the Mac's clipboard.
#[tauri::command]
pub fn clipboard_write(text: String) -> CmdResult<()> {
    write_text(in_utf8(Command::new("pbcopy")), &text)
}

fn write_text(mut pbcopy: Command, text: &str) -> CmdResult<()> {
    let mut child = pbcopy.stdin(Stdio::piped()).spawn().map_err(err)?;
    child.stdin.take().ok_or("pbcopy has no input")?.write_all(text.as_bytes()).map_err(err)?;
    let status = child.wait().map_err(err)?;
    if status.success() { Ok(()) } else { Err(format!("pbcopy failed: {status}")) }
}

/// Reads the clipboard: its text when it has any, else an image saved as a PNG file.
#[tauri::command(async)]
pub fn clipboard_read() -> CmdResult<Clip> {
    let out = in_utf8(Command::new("pbpaste")).output().map_err(err)?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    if !text.is_empty() {
        return Ok(Clip::Text { text });
    }
    Ok(save_png()?.map_or(Clip::Empty, |path| Clip::Image { path }))
}

/// Writes the clipboard's PNG data to a new file, or None when it holds no image.
fn save_png() -> CmdResult<Option<String>> {
    let path = new_image_path("png")?;
    let target = path.to_string_lossy().into_owned();
    let script = [
        format!("set f to open for access POSIX file \"{target}\" with write permission"),
        "write (the clipboard as «class PNGf») to f".to_owned(),
        "close access f".to_owned(),
    ];
    let ok = Command::new("osascript")
        .args(script.iter().flat_map(|line| ["-e", line.as_str()]))
        .output()
        .map_err(err)?
        .status
        .success();
    let written = fs::metadata(&path).map(|m| m.len() > 0).unwrap_or(false);
    if ok && written {
        return Ok(Some(target));
    }
    let _ = fs::remove_file(&path);
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "שלום — hello";

    /// A clipboard tool with no locale, like one started by an app opened from the Finder. It uses
    /// the ruler pasteboard, so running the tests leaves the real clipboard alone.
    fn bare(tool: &str) -> Command {
        let mut command = Command::new(format!("/usr/bin/{tool}"));
        command.env_clear().args(["-pboard", "ruler"]);
        command
    }

    /// The same tool with UTF-8 set by the test itself, to check the code under test against.
    fn reference(tool: &str) -> Command {
        let mut command = bare(tool);
        command.env("LC_ALL", "en_US.UTF-8");
        command
    }

    fn read(mut pbpaste: Command) -> String {
        String::from_utf8_lossy(&pbpaste.output().unwrap().stdout).into_owned()
    }

    /// Each direction is checked alone: without a locale, copy and paste make opposite mistakes
    /// that cancel out. One test, because both directions share the pasteboard.
    #[test]
    fn hebrew_survives_copy_and_paste() {
        write_text(in_utf8(bare("pbcopy")), TEXT).unwrap();
        assert_eq!(read(reference("pbpaste")), TEXT, "copy");

        write_text(reference("pbcopy"), TEXT).unwrap();
        assert_eq!(read(in_utf8(bare("pbpaste"))), TEXT, "paste");
    }
}
