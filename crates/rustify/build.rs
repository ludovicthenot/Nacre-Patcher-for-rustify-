fn main() {
    println!("cargo:rerun-if-changed=src/connect/wire.proto");
    protobuf_codegen::Codegen::new()
        .pure()
        .include("src/connect")
        .input("src/connect/wire.proto")
        .cargo_out_dir("connect")
        .run_from_script();
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir");
    let icon = std::path::Path::new(&manifest)
        .join("../../assets/rustify.ico")
        .canonicalize()
        .expect("assets/rustify.ico");
    println!("cargo:rerun-if-changed={}", icon.display());

    let mut res = winresource::WindowsResource::new();
    res.set_language(0x0409);
    res.set_icon(icon.to_str().expect("icon path"));
    res.set("ProductName", "Rustify");
    res.set("FileDescription", "Rustify");
    res.set("OriginalFilename", "Rustify.exe");
    res.set("InternalName", "Rustify");
    res.set("CompanyName", "Rustify");
    res.set("LegalCopyright", "Copyright (c) 2026 Rustify");
    res.set("Comments", "Rustify - independent Spotify client");
    // The launcher of Nacre Patcher tells patched and original files apart.
    let nacre = std::fs::read_to_string("src/nacre.rs").expect("src/nacre.rs");
    println!("cargo:rerun-if-changed=src/nacre.rs");
    let version = nacre
        .split_once("VERSION: &str = \"")
        .and_then(|(_, rest)| rest.split_once('"'))
        .expect("nacre::VERSION");
    res.set("NacrePatcher", version.0);
    res.compile().expect("compile Windows resources");
}
