//! Builds the launcher's windows and gives the Windows program its icon.

fn main() {
    const ICON: &str = "../../icons/windows/icon.ico";
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={ICON}");
    list_languages();
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("android")
        && let Err(error) = fused_compiler::compile("src/launcher/App.fused")
    {
        eprintln!("{error}");
        std::process::exit(1);
    }
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winresource::WindowsResource::new();
        resource
            .set_icon(ICON)
            .set("ProductName", "ReRedemption")
            .set("FileDescription", "ReRedemption")
            .set("LegalCopyright", "GPL-3.0-or-later")
            .set_manifest(include_str!("windows.manifest"));
        if let Err(error) = resource.compile_for("re_app") {
            println!("cargo:warning=the program is left without its icon: {error}");
        }
    }
}

/// Every file in the folder is a language, called by its code.
fn list_languages() {
    const FOLDER: &str = "languages";
    println!("cargo:rerun-if-changed={FOLDER}");
    let here = std::env::var("CARGO_MANIFEST_DIR").expect("cargo tells it");
    let folder = std::path::Path::new(&here).join(FOLDER);
    let entries = std::fs::read_dir(folder).expect("the languages can be read");
    let mut files: Vec<_> = entries
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|kind| kind == "txt"))
        .collect();
    files.sort();
    let lines = files.iter().map(|path| {
        let code = path.file_stem().unwrap_or_default().to_string_lossy();
        format!("({code:?}, include_str!({:?})),\n", path.to_string_lossy())
    });
    let list = format!("&[\n{}]", lines.collect::<String>());
    let out = std::env::var("OUT_DIR").expect("cargo tells it");
    std::fs::write(std::path::Path::new(&out).join("languages.rs"), list)
        .expect("the list of languages can be written");
}
