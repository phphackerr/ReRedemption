//! Writes down every value the console commands take that comes from the game's own files.
//!
//! `console-values.md` is written whole. In `console-commands.md` only the parts between
//! `<!-- list:… -->` and `<!-- /list -->` are. With `--check` nothing is written: the program
//! says whether both files are up to date.
//!
//! `cargo run -p re_app --example list_console_values -- <game folder> [--check]`

use anyhow::{Context, Result, ensure};
use re_assets::{AssetClass, AssetProvider};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::path::Path;

/// The chronicles of the single-player story, in the order they are played.
const STORY: [&str; 5] = ["prague", "vienna", "prague2", "london", "new_york"];
const EXIT_ONE_WAY: u32 = re_scene::CHRONICLE_EXIT_FLAG_ONEWAY;

fn stem(path: &str) -> &str {
    let file = path.rsplit(['\\', '/']).next().unwrap_or(path);
    file.rsplit_once('.').map_or(file, |(stem, _)| stem)
}

/// The names of the files of one kind, without the extension, in alphabetical order.
fn files(provider: &AssetProvider, directory: &str, extension: &str) -> Vec<String> {
    let mut names: Vec<_> = provider
        .enumerate(directory)
        .into_iter()
        .filter(|entry| {
            !entry.directory
                && entry
                    .relative_path
                    .to_ascii_lowercase()
                    .ends_with(extension)
        })
        .map(|entry| stem(&entry.relative_path).to_owned())
        .collect();
    names.sort_by_key(|name| name.to_ascii_lowercase());
    names
}

/// Names in a block of their own, as many to a line as fit.
fn block(names: impl IntoIterator<Item = String>) -> String {
    let mut out = String::from("```text\n");
    let mut width = 0;
    for name in names {
        if width > 0 && width + 2 + name.len() > 100 {
            out.push('\n');
            width = 0;
        }
        if width > 0 {
            out.push_str("  ");
            width += 2;
        }
        out.push_str(&name);
        width += name.len();
    }
    out.push_str("\n```\n");
    out
}

fn scene(provider: &AssetProvider, name: &str) -> Option<re_formats::NsdScene> {
    let path = format!("{}.nsd", stem(name));
    let blob = provider.open(&path, AssetClass::Scene).ok()?;
    re_formats::parse_nsd(path, &blob.bytes).ok()
}

/// The entrances of a place, each with the places the player comes from through it.
fn entrances(
    provider: &AssetProvider,
    chronicle: &re_scene::ChronicleInfo,
    location: &re_scene::ChronicleLocation,
) -> String {
    let mut found: BTreeMap<i32, Vec<&str>> = BTreeMap::new();
    for name in [&location.level_name, &location.initial_scene_name] {
        let Some(scene) = scene(provider, name) else {
            continue;
        };
        for start in scene.player_starts.iter().chain(&scene.alternate_starts) {
            found.entry(start.field_34 as i32).or_default();
        }
    }
    for exit in &chronicle.exits {
        let ends = [
            (&exit.to_location, exit.entrance_num, &exit.from_location),
            (&exit.from_location, exit.exit_num, &exit.to_location),
        ];
        let count = if exit.flags & EXIT_ONE_WAY == 0 { 2 } else { 1 };
        for (place, number, other) in &ends[..count] {
            let other = chronicle
                .locations
                .iter()
                .find(|known| known.name.eq_ignore_ascii_case(other));
            if place.eq_ignore_ascii_case(&location.name)
                && let Some(from) = found.get_mut(number)
                && let Some(other) = other
                && !from.contains(&other.name.as_str())
            {
                from.push(&other.name);
            }
        }
    }
    let list: Vec<_> = found
        .into_iter()
        .map(|(number, from)| match from.as_slice() {
            [] => format!("`{number}`"),
            from => format!("`{number}` from {}", from.join(", ")),
        })
        .collect();
    if list.is_empty() {
        "none".into()
    } else {
        list.join("; ")
    }
}

fn locations(provider: &AssetProvider, chronicle: &re_scene::ChronicleInfo) -> String {
    let mut out = String::from(
        "| # | Location | Level | First scene | Entrances |\n| ---: | --- | --- | --- | --- |\n",
    );
    for (index, location) in chronicle.locations.iter().enumerate() {
        let first = stem(&location.initial_scene_name);
        let first = if provider.exists(format!("{first}.nsd"), AssetClass::Scene) {
            format!("`{first}`")
        } else {
            "—".to_owned()
        };
        writeln!(
            out,
            "| {index} | `{}` | `{}` | {first} | {} |",
            location.name,
            stem(&location.level_name),
            entrances(provider, chronicle, location)
        )
        .unwrap();
    }
    out
}

fn disciplines(provider: &AssetProvider) -> Result<String> {
    let blob = provider.open("game.ndd", AssetClass::Misc)?;
    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
    for discipline in re_formats::parse_ndd(&blob.bytes).definitions {
        let group = discipline.group.replace("DGRP_", "");
        let group = match group.strip_prefix("Thau_") {
            Some("BloodPath") => "Thaumaturgy, Blood Path".to_owned(),
            Some("LureOfFlames") => "Thaumaturgy, Lure of Flames".to_owned(),
            Some("HandsOfDestruction") => "Thaumaturgy, Hands of Destruction".to_owned(),
            Some("Rituals") => "Thaumaturgy, Rituals".to_owned(),
            _ => group,
        };
        // The table is read in lower case; the script keeps the capitals of the same name.
        let script = discipline.script.trim_start_matches("Discipline");
        let name = if script.eq_ignore_ascii_case(&discipline.name) {
            script
        } else {
            &discipline.name
        };
        let name = format!("`{name}`");
        match groups.iter_mut().find(|(known, _)| *known == group) {
            Some((_, names)) => names.push(name),
            None => groups.push((group, vec![name])),
        }
    }
    let mut out = String::from("| Group | Names |\n| --- | --- |\n");
    for (group, names) in groups {
        writeln!(out, "| {group} | {} |", names.join(", "))?;
    }
    Ok(out)
}

/// The flags the script of a chronicle gives names to.
fn chronicle_flags(provider: &AssetProvider, class: &str) -> Result<Vec<(i32, String)>> {
    let path = format!("{class}.class");
    let blob = provider.open(&path, AssetClass::Misc)?;
    let class = re_formats::parse_java_classfile(path, &blob.bytes)?;
    let mut flags: Vec<_> = class
        .fields
        .into_iter()
        .filter_map(|field| Some((field.constant_int?, field.name)))
        .collect();
    flags.sort();
    Ok(flags)
}

fn templates(provider: &AssetProvider) -> Result<String> {
    const KINDS: [(&str, &[u32]); 9] = [
        ("Playable characters", &[7]),
        ("Creatures and people", &[0]),
        ("Weapons", &[5]),
        ("Armour, clothes and jewellery", &[6]),
        ("Other items", &[1]),
        ("Containers", &[8]),
        ("Projectiles and thrown pieces", &[4]),
        ("Explosions", &[10]),
        ("Scenery, lights and effects", &[2, 3]),
    ];
    let mut cache = re_scene::RenderSceneBuildCache::new();
    let catalog = cache.thing_template_metadata_catalog(provider)?;
    let mut out = String::new();
    let mut listed = 0;
    let named = |name: &str| !name.starts_with('_');
    for (title, types) in KINDS {
        let names: BTreeSet<_> = catalog
            .iter()
            .filter(|(name, about)| {
                named(name) && about.thing_type.is_some_and(|kind| types.contains(&kind))
            })
            .map(|(name, _)| name.clone())
            .collect();
        listed += names.len();
        write!(out, "\n### {title} ({})\n\n{}", names.len(), block(names))?;
    }
    let all = catalog.iter().filter(|(name, _)| named(name)).count();
    ensure!(listed == all, "{} templates are of no kind", all - listed);
    Ok(out)
}

fn values(provider: &AssetProvider, chronicles: &[re_scene::ChronicleInfo]) -> Result<String> {
    let mut out = String::from(
        "# Values for the console commands\n\n\
         The long lists that go with the [console command reference](console-commands.md). They are\n\
         read from the files of the game by `list_console_values`; do not edit them by hand. Letter\n\
         case does not matter anywhere in them.\n\n\
         - [Multiplayer chronicles](#multiplayer-chronicles): `chronicle`, `jump`\n\
         - [Chronicle flags](#chronicle-flags): `getchronflag`, `setchronflag`, `clearchronflag`\n\
         - [Levels and scenes](#levels-and-scenes): `level`, `map`\n\
         - [Camera paths](#camera-paths): `loadpath`\n\
         - [Texts](#texts): `read`\n\
         - [Particle emitters](#particle-emitters): `emit`\n\
         - [Templates](#templates): `addthing`, `shapeshift`, `throwgib`\n",
    );

    out.push_str(
        "\n## Multiplayer chronicles\n\n\
         Their places can be looked at, but there is no multiplayer game to play in them. A dash\n\
         under *First scene* means the place opens with its standing furniture only.\n",
    );
    for chronicle in chronicles {
        if !STORY.contains(&chronicle.name.as_str()) {
            let table = locations(provider, chronicle);
            write!(out, "\n### `{}`\n\n{table}", chronicle.name)?;
        }
    }

    out.push_str(
        "\n## Chronicle flags\n\n\
         The names are the ones the scripts of each chronicle use. The same number means different\n\
         things in different chronicles. Flag 1023 is used by the weather in all of them.\n",
    );
    for chronicle in chronicles {
        let Some(class) = &chronicle.script_class else {
            continue;
        };
        write!(out, "\n### `{}`\n\n", chronicle.name)?;
        let flags = chronicle_flags(provider, class)?;
        out.push_str(&block(
            flags.iter().map(|(flag, name)| format!("{flag} {name}")),
        ));
    }

    let levels = files(provider, "Levels", ".nil");
    let known: BTreeSet<_> = levels
        .iter()
        .map(|name| name.to_ascii_lowercase())
        .collect();
    let (standing, events): (Vec<_>, Vec<_>) = files(provider, "Scenes", ".nsd")
        .into_iter()
        .partition(|name| known.contains(&name.to_ascii_lowercase()));
    ensure!(standing.len() == levels.len(), "a level has no scene");
    let mut opening = Vec::new();
    let mut later = Vec::new();
    for name in events {
        let found = re_scene::resolve_chronicle_scene(provider, &name)?;
        if found.is_some() {
            opening.push(name);
        } else {
            later.push(name);
        }
    }
    write!(
        out,
        "\n## Levels and scenes\n\n\
         ### Levels ({})\n\n\
         For `level`. Each has a scene of the same name for `map`, with its standing furniture and\n\
         entrances. The start of a name is the place: `p1` and `p2` Prague, `v1` Vienna, `l1` London,\n\
         `n1` New York.\n\n{}\n\
         ### Opening scenes ({})\n\n\
         For `map`. A place opens with one of these when the player first comes to it, so `map` loads\n\
         the place whole, as a part of its chronicle.\n\n{}\n\
         ### Later scenes ({})\n\n\
         For `map`. Scripts put these in place of the opening scenes as the story goes on. On its own\n\
         such a scene comes without the standing furniture and without a chronicle, and `map` finds the\n\
         level by the name alone: `havn_7_4` and `havn_11_1` get the London haven, `orsi_20_6` the New\n\
         York penthouse, and `fro1_20_1`, `hill_8_1` and `hill_13_1` no level at all.\n\n{}",
        levels.len(),
        block(levels),
        opening.len(),
        block(opening),
        later.len(),
        block(later)
    )?;

    let paths = files(provider, "Paths", ".ncp");
    write!(
        out,
        "\n## Camera paths\n\nPlayed by `loadpath`; the start of a name is the level it was made for.\n\n{}",
        block(paths)
    )?;

    out.push_str(
        "\n## Texts\n\n\
         Keys for `read`: the books, letters and notes of the game. Texts of every chronicle can be\n\
         opened from any of them.\n",
    );
    for file in files(provider, "Strings", ".ntx") {
        let blob = provider.open(format!("{file}.ntx"), AssetClass::StringTable)?;
        let table = re_formats::parse_ntx(&file, &blob.bytes)?;
        let keys = table.texts.into_iter().map(|text| text.key);
        write!(out, "\n### `{file}`\n\n{}", block(keys))?;
    }

    let blob = provider.open("game.npd", AssetClass::Misc)?;
    let emitters: BTreeSet<_> = re_formats::parse_npd("game.npd", &blob.bytes)?
        .emitters
        .into_iter()
        .map(|emitter| emitter.name)
        .collect();
    write!(
        out,
        "\n## Particle emitters\n\nNames for `emit`.\n\n{}",
        block(emitters)
    )?;

    out.push_str(
        "\n## Templates\n\n\
         `addthing` takes any of them. `shapeshift` needs a playable character or a creature, and\n\
         `throwgib` is meant for thrown pieces. Templates whose names begin with an underscore only\n\
         hold what others have in common and are left out.\n",
    );
    out.push_str(&templates(provider)?);
    Ok(out)
}

/// Puts a list between its marks in the reference.
fn fill(text: &mut String, name: &str, list: &str) -> Result<()> {
    let open = format!("<!-- list:{name} -->\n");
    let start = text.find(&open).with_context(|| format!("no {open}"))? + open.len();
    let end = text[start..].find("<!-- /list -->").context("open list")? + start;
    text.replace_range(start..end, &format!("\n{list}\n"));
    Ok(())
}

fn main() -> Result<()> {
    let mut arguments = std::env::args().skip(1);
    let game = arguments
        .next()
        .context("usage: list_console_values <game folder> [--check]")?;
    let check = arguments.next().is_some_and(|flag| flag == "--check");
    let mut provider = AssetProvider::new();
    re_assets::mount_default_game_data(&mut provider, Path::new(&game))?;
    let chronicles = re_scene::load_chronicles(&provider)?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2);
    let root = root.context("no project folder")?;

    let reference = root.join("console-commands.md");
    let mut text = std::fs::read_to_string(&reference)?.replace("\r\n", "\n");
    for name in STORY {
        let chronicle = chronicles.iter().find(|chronicle| chronicle.name == name);
        let chronicle = chronicle.with_context(|| format!("no chronicle {name}"))?;
        fill(&mut text, name, &locations(&provider, chronicle))?;
    }
    fill(&mut text, "disciplines", &disciplines(&provider)?)?;
    for (name, directory) in [("music", "Music"), ("ambient", "StereoAmbient")] {
        let tracks = files(&provider, &format!("Sounds\\{directory}"), ".mp3");
        fill(&mut text, name, &block(tracks))?;
    }

    let mut stale = false;
    for (path, text) in [
        (reference, text),
        (
            root.join("console-values.md"),
            values(&provider, &chronicles)?,
        ),
    ] {
        let old = std::fs::read_to_string(&path).unwrap_or_default();
        if old.replace("\r\n", "\n") == text {
            continue;
        }
        stale = true;
        if !check {
            std::fs::write(&path, text)?;
            println!("wrote {}", path.display());
        }
    }
    ensure!(!(check && stale), "the lists are out of date");
    Ok(())
}
