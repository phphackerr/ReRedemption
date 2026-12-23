//! Builds the launcher's windows and gives the Windows program its icon.

fn main() {
    const ICON: &str = "../../icons/windows/icon.ico";
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={ICON}");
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
