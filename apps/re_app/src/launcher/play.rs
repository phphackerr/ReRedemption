//! Running the game.

use super::{Language, console, own_folder};
use std::{
    fmt::Display,
    fs::File,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
};

static STARTED: AtomicBool = AtomicBool::new(false);

/// Whether a game was started since the launcher was.
pub(super) fn started() -> bool {
    STARTED.load(Ordering::Relaxed)
}

/// Plays the game in `folder` and returns once it is over.
pub(crate) fn play(folder: &Path, language: Language) -> Result<(), String> {
    STARTED.store(true, Ordering::Relaxed);
    let program = std::env::current_exe()
        .map_err(|error| language.with("problem.self", &[("reason", &error)]))?;
    let mut command = Command::new(program);
    command.arg("--game-data").arg(folder).arg("--window");
    command.current_dir(folder);
    wait(command, console::present(), language)
}

/// Without a console, what the game writes goes to a file.
fn wait(mut command: Command, console: bool, language: Language) -> Result<(), String> {
    let mut report = None;
    if !console {
        command.stdin(Stdio::null());
        command.stdout(Stdio::null()).stderr(Stdio::null());
        if let Some((path, file)) = create_report()
            && let Ok(copy) = file.try_clone()
        {
            command.stdout(copy).stderr(file);
            report = Some(path);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
    }
    let status = command
        .status()
        .map_err(|error| language.with("problem.start", &[("reason", &error)]))?;
    if status.success() {
        return Ok(());
    }
    let Some(path) = report else {
        return Err(language.with("problem.console", &[("reason", &status)]));
    };
    let text = std::fs::read(&path).unwrap_or_default();
    let reason = reason(&String::from_utf8_lossy(&text)).unwrap_or(status.to_string());
    let words: [(&str, &dyn Display); 2] = [("reason", &reason), ("file", &path.display())];
    Err(language.with("problem.ended", &words))
}

fn create_report() -> Option<(PathBuf, File)> {
    let folder = own_folder()?;
    std::fs::create_dir_all(&folder).ok()?;
    let path = folder.join("game.log");
    Some((path.clone(), File::create(path).ok()?))
}

/// Why the game ended: its last error with what lies at the bottom of it, or the words of a panic.
fn reason(report: &str) -> Option<String> {
    let mut lines = report.lines();
    let mut found: Option<String> = None;
    let mut cause = None;
    while let Some(line) = lines.next() {
        if let Some(error) = line.strip_prefix("Error: ") {
            found = Some(error.to_owned());
            cause = None;
        } else if line.starts_with("thread '") && line.contains("panicked at") {
            found = lines.next().map(str::to_owned);
            cause = None;
        } else if found.is_some() && line.starts_with("    ") {
            // Several causes are numbered, a single one is not.
            let line = line.trim();
            let numbered = line.split_once(": ");
            let numbered = numbered.filter(|(number, _)| number.parse::<u32>().is_ok());
            cause = Some(numbered.map_or(line, |(_, text)| text));
        }
    }
    let mut found = found?;
    if let Some(cause) = cause {
        found = format!("{found}: {cause}");
    }
    let found = found.trim().trim_end_matches('.');
    (!found.is_empty()).then(|| found.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reason_is_found_among_other_lines() {
        let error =
            "    loading\nError: no renderer\n\nCaused by:\n    0: the card\n    1: too old\n";
        assert_eq!(reason(error).as_deref(), Some("no renderer: too old"));
        let error = "Error: no renderer\n\nCaused by:\n    too old\n";
        assert_eq!(reason(error).as_deref(), Some("no renderer: too old"));
        let panic = "\nthread 'main' (12) panicked at src/a.rs:1:2:\nno such thing.\nnote: run\n";
        assert_eq!(reason(panic).as_deref(), Some("no such thing"));
        assert_eq!(reason("all is well\n"), None);
    }

    /// The test program stands in for the game.
    #[test]
    fn a_game_that_fails_says_why() {
        let start = |arguments: &[&str]| {
            let mut command = Command::new(std::env::current_exe().unwrap());
            command.args(arguments);
            wait(command, false, Language::english())
        };
        assert_eq!(start(&["--list"]), Ok(()));
        let failed = start(&["--no-such-option"]).unwrap_err();
        assert!(failed.contains("game.log"), "{failed}");
        let mut missing = Command::new("no-such-program-here");
        missing.arg("x");
        assert!(
            wait(missing, false, Language::english())
                .unwrap_err()
                .contains("not be started")
        );
    }
}
