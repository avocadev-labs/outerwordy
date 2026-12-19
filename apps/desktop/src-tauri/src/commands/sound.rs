//! Alert sounds. Short phrases, one per kind of alert, rendered in several voices by
//! `sounds/synth.py`; Settings picks the voice per alert. They are built into the binary and
//! played with macOS's own `afplay`, so a sound works with the window closed or behind others
//! and needs no permission.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use super::{err, CmdResult};

/// One voice: its name and its four alert sounds, each by name.
type Voice = (&'static str, [(&'static str, &'static [u8]); 4]);

/// One voice's four alert sounds, by the names the window asks for them with.
macro_rules! voice {
    ($v:literal) => {
        (
            $v,
            [
                ("permission", include_bytes!(concat!("../../sounds/", $v, "/permission.wav")).as_slice()),
                ("question", include_bytes!(concat!("../../sounds/", $v, "/question.wav")).as_slice()),
                ("ready", include_bytes!(concat!("../../sounds/", $v, "/ready.wav")).as_slice()),
                ("long", include_bytes!(concat!("../../sounds/", $v, "/long.wav")).as_slice()),
            ],
        )
    };
}

/// Every voice, the first being the one a missing or unknown choice falls back to.
const VOICES: [Voice; 6] =
    [voice!("fm"), voice!("pluck"), voice!("chip"), voice!("marimba"), voice!("glass"), voice!("soft")];

fn folder() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("/tmp")).join(".outerwordy").join("sounds")
}

/// The bytes of one alert sound in one voice; an unknown voice plays the first.
fn sound(name: &str, voice: &str) -> Option<(&'static str, &'static [u8])> {
    let (voice, sounds) = VOICES.iter().find(|(v, _)| *v == voice).unwrap_or(&VOICES[0]);
    sounds.iter().find(|(n, _)| *n == name).map(|(_, bytes)| (*voice, *bytes))
}

/// Plays one alert sound in `voice` at `volume` (0 to 100, clamped) and returns at once; the
/// sound finishes on its own.
#[tauri::command]
pub fn play_sound(name: String, voice: String, volume: u8) -> CmdResult<()> {
    let (voice, bytes) = sound(&name, &voice).ok_or_else(|| format!("no sound named {name}"))?;
    let dir = folder().join(voice);
    let file = dir.join(format!("{name}.wav"));
    // Written again when an update changed the sound; a changed sound almost always changes length.
    if fs::metadata(&file).map(|m| m.len()).ok() != Some(bytes.len() as u64) {
        fs::create_dir_all(&dir).map_err(err)?;
        fs::write(&file, bytes).map_err(err)?;
    }
    let gain = f32::from(volume.min(100)) / 100.0;
    Command::new("afplay").arg("-v").arg(gain.to_string()).arg(&file).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map(|_| ()).map_err(err)
}

#[cfg(test)]
mod tests {
    use super::sound;

    #[test]
    fn finds_each_voice_and_falls_back_to_the_first() {
        assert_eq!(sound("ready", "glass").map(|(v, _)| v), Some("glass"));
        assert_eq!(sound("ready", "nope").map(|(v, _)| v), Some("fm"));
        assert!(sound("hands", "fm").is_none());
    }
}
