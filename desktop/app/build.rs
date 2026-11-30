fn main() {
    println!("cargo:rerun-if-changed=ui");
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=../../assets/musik.ico");
    println!("cargo:rerun-if-changed=../../assets/musik-logo.png");
    println!("cargo:rerun-if-changed=../../assets/musik-mark.png");
    println!("cargo:rerun-if-changed=../../assets/fonts");

    slint_build::compile("ui/main.slint").expect("Slint UI compilation failed");

    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_manifest_file("app.manifest");
        let ico = std::path::Path::new("../../assets/musik.ico");
        if ico.exists() {
            res.set_icon("../../assets/musik.ico");
        }
        res.set("ProductName", "Musik");
        res.set(
            "FileDescription",
            "Musik — Client YouTube Music per Windows 11",
        );
        res.set("LegalCopyright", "GPL-3.0-only");
        if let Err(err) = res.compile() {
            println!("cargo:warning=winresource compile skipped: {err}");
        }
    }
}
