fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/icon.png");
    println!("cargo:rerun-if-changed=assets/32x32.png");
    println!("cargo:rerun-if-changed=assets/128x128.png");
    println!("cargo:rerun-if-changed=assets/256x256.png");
    println!("cargo:rerun-if-changed=Cargo.toml");

    #[cfg(windows)]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "ChromaShift");
        res.set("FileDescription", "ChromaShift");
        res.set("CompanyName", "ChromaShift");
        res.set("LegalCopyright", "Copyright © ChromaShift");
        res.set("OriginalFilename", "chromashift.exe");
        res.set("InternalName", "chromashift");
        let version = env!("CARGO_PKG_VERSION");
        res.set("FileVersion", version);
        res.set("ProductVersion", version);
        if let Err(err) = res.compile() {
            panic!("failed to embed Windows resources: {err}");
        }
    }
}
