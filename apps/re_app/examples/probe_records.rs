fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let game = args.next().unwrap();
    let mut provider = re_assets::AssetProvider::new();
    re_assets::mount_default_game_data(&mut provider, std::path::Path::new(&game))?;
    for name in args {
        let blob = provider.open(&name, re_assets::AssetClass::UiLookup)?;
        let doc = re_formats::parse_nui(&blob.bytes);
        println!(
            "== {name} name={:?} pos={:?} attrs={:?}",
            doc.name, doc.position, doc.attributes
        );
        for quad in &doc.quads {
            println!(
                "quad {:?} pos={:?} size={:?} flags={:#x}",
                quad.material, quad.position, quad.size, quad.flags
            );
        }
        for element in &doc.elements {
            println!(
                "element {} {:?} pos={:?} size={:?} flags={:#x} attrs={:?}",
                element.kind,
                element.name,
                element.position,
                element.size,
                element.flags,
                element.attributes
            );
        }
    }
    Ok(())
}
