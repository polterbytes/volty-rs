fn main() {
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    for weight in ["Regular", "Medium", "SemiBold"] {
        let path = format!("assets/fonts/Inter-{weight}.ttf");
        println!("cargo:rerun-if-changed={path}");
        let font = std::fs::read(path).expect("failed to read bundled Inter font");
        let compressed = miniz_oxide::deflate::compress_to_vec(&font, 9);
        std::fs::write(out.join(format!("{weight}.deflate")), compressed)
            .expect("failed to write compressed Inter font");
    }

    println!("cargo:rerun-if-changed=assets/volty.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("assets/volty.ico")
            .set("CompanyName", "Polterbytes")
            .compile()
            .expect("failed to embed the Windows application icon");
    }
}
