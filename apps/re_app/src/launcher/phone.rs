//! What the launcher on a phone asks for. Its window is made in Kotlin, in `apps/re_android`; the
//! settings and what counts as the game are the same as in the window of this program.

use super::{Choices, Kind, Language, Page, Row, choices_with, rows};
use std::path::Path;

/// The settings of the game in `folder`, one in each line, with the page it is on. The parts of
/// a line are separated by tabs.
fn settings(folder: &Path, language: Language) -> String {
    let choices = Choices::read(Some(folder));
    let pages = Page::ALL.into_iter().map(|page| {
        let rows = rows(page, &choices, language).into_iter();
        rows.map(|row| line(page.title(language), &row))
            .collect::<String>()
    });
    pages.collect()
}

/// How the setting `id` would look with another value.
fn preview(folder: &Path, id: &str, value: f32, language: Language) -> String {
    let choices = choices_with(folder, id, value);
    let pages = Page::ALL
        .into_iter()
        .map(|page| (page, rows(page, &choices, language)));
    pages
        .flat_map(|(page, rows)| rows.into_iter().map(move |row| (page, row)))
        .find(|(_, row)| row.id == id)
        .map(|(page, row)| line(page.title(language), &row))
        .unwrap_or_default()
}

fn line(page: &str, row: &Row) -> String {
    let mut parts = vec![
        page.to_owned(),
        row.id.to_owned(),
        row.label.to_owned(),
        row.note.to_owned(),
        row.value.to_string(),
        u8::from(row.idle).to_string(),
    ];
    match &row.kind {
        Kind::Toggle => parts.push("toggle".to_owned()),
        Kind::Slider(limits, shown) => {
            parts.push("slider".to_owned());
            parts.extend([limits.min, limits.max, limits.step].map(|limit| limit.to_string()));
            parts.push(shown.clone());
        }
        Kind::Choice(options) => {
            parts.push("choice".to_owned());
            parts.extend(options.iter().cloned());
        }
    }
    parts.join("\t") + "\n"
}

/// The languages to choose from: the code of each and how it calls itself.
fn languages() -> String {
    let all = Language::all();
    all.map(|one| format!("{}\t{}\n", one.code(), one.text("language")))
        .collect()
}

#[cfg(target_os = "android")]
mod calls {
    //! The functions of the Kotlin object `Engine`.

    use super::*;
    use crate::launcher::{change, is_game};
    use jni::{
        Env, EnvUnowned,
        errors::LogErrorAndDefault,
        objects::{JObject, JString},
        sys::{jboolean, jfloat},
    };

    fn text<'a>(
        mut env: EnvUnowned<'a>,
        make: impl FnOnce(&mut Env<'_>) -> jni::errors::Result<String>,
    ) -> JString<'a> {
        env.with_env(|env| {
            let text = make(env)?;
            env.new_string(text)
        })
        .resolve::<LogErrorAndDefault>()
    }

    fn known(code: &str) -> Language {
        Language::chosen_or(code, [])
    }

    #[unsafe(no_mangle)]
    extern "system" fn Java_com_reredemption_launcher_Engine_languages<'a>(
        env: EnvUnowned<'a>,
        _this: JObject<'a>,
    ) -> JString<'a> {
        text(env, |_| Ok(languages()))
    }

    /// The code of the language to speak. `system` lists those of the phone, the best known first.
    #[unsafe(no_mangle)]
    extern "system" fn Java_com_reredemption_launcher_Engine_language<'a>(
        env: EnvUnowned<'a>,
        _this: JObject<'a>,
        chosen: JString<'a>,
        system: JString<'a>,
    ) -> JString<'a> {
        text(env, |env| {
            let system = system.try_to_string(env)?;
            let language = Language::chosen_or(&chosen.try_to_string(env)?, system.split(','));
            Ok(language.code().to_owned())
        })
    }

    #[unsafe(no_mangle)]
    extern "system" fn Java_com_reredemption_launcher_Engine_texts<'a>(
        env: EnvUnowned<'a>,
        _this: JObject<'a>,
        language: JString<'a>,
    ) -> JString<'a> {
        text(env, |env| {
            Ok(known(&language.try_to_string(env)?).everything())
        })
    }

    #[unsafe(no_mangle)]
    extern "system" fn Java_com_reredemption_launcher_Engine_isGame<'a>(
        mut env: EnvUnowned<'a>,
        _this: JObject<'a>,
        folder: JString<'a>,
    ) -> jboolean {
        env.with_env(|env| -> jni::errors::Result<_> {
            Ok(is_game(Path::new(&folder.try_to_string(env)?)))
        })
        .resolve::<LogErrorAndDefault>()
    }

    #[unsafe(no_mangle)]
    extern "system" fn Java_com_reredemption_launcher_Engine_settings<'a>(
        env: EnvUnowned<'a>,
        _this: JObject<'a>,
        language: JString<'a>,
        folder: JString<'a>,
    ) -> JString<'a> {
        text(env, |env| {
            let language = known(&language.try_to_string(env)?);
            Ok(settings(Path::new(&folder.try_to_string(env)?), language))
        })
    }

    #[unsafe(no_mangle)]
    extern "system" fn Java_com_reredemption_launcher_Engine_preview<'a>(
        env: EnvUnowned<'a>,
        _this: JObject<'a>,
        language: JString<'a>,
        folder: JString<'a>,
        id: JString<'a>,
        value: jfloat,
    ) -> JString<'a> {
        text(env, |env| {
            let language = known(&language.try_to_string(env)?);
            let (folder, id) = (folder.try_to_string(env)?, id.try_to_string(env)?);
            Ok(preview(Path::new(&folder), &id, value, language))
        })
    }

    /// Returns what went wrong, if anything did.
    #[unsafe(no_mangle)]
    extern "system" fn Java_com_reredemption_launcher_Engine_change<'a>(
        env: EnvUnowned<'a>,
        _this: JObject<'a>,
        language: JString<'a>,
        folder: JString<'a>,
        id: JString<'a>,
        value: jfloat,
    ) -> JString<'a> {
        text(env, |env| {
            let language = known(&language.try_to_string(env)?);
            let (folder, id) = (folder.try_to_string(env)?, id.try_to_string(env)?);
            let changed = change(Path::new(&folder), &id, value, language);
            Ok(changed.err().unwrap_or_default())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_tells_all_there_is_about_a_setting() {
        let folder = tempfile::tempdir().unwrap();
        let text = settings(folder.path(), Language::english());
        let find = |id: &str| {
            let lines = text
                .lines()
                .map(|line| line.split('\t').collect::<Vec<_>>());
            lines.into_iter().find(|parts| parts[1] == id).unwrap()
        };
        assert_eq!(find("bloodless")[..2], ["Gameplay", "bloodless"]);
        assert_eq!(find("bloodless")[4..], ["0", "0", "toggle"]);
        assert_eq!(
            find("music")[4..],
            ["0.75", "0", "slider", "0", "1", "0.05", "75%"]
        );
        assert_eq!(find("performanceSide")[4..7], ["0", "1", "choice"]);
        assert_eq!(find("performanceSide")[7..], ["Upper right", "Upper left"]);
    }

    #[test]
    fn the_phone_speaks_the_same_languages() {
        assert!(languages().lines().any(|line| line == "ru\tРусский"));
        let folder = tempfile::tempdir().unwrap();
        let text = settings(folder.path(), Language::of(["ru"]));
        assert!(text.starts_with("Экран\t"), "{text}");
        assert!(text.contains("\tСубтитры\t"));
    }

    #[test]
    fn a_preview_changes_nothing() {
        let folder = tempfile::tempdir().unwrap();
        let shown = preview(folder.path(), "music", 0.5, Language::english());
        assert!(shown.ends_with("\t50%\n"), "{shown}");
        assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
        assert_eq!(
            preview(folder.path(), "nothing", 1., Language::english()),
            ""
        );
    }
}
