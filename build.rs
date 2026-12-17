fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=packaging/landdive.rc");
        println!("cargo:rerun-if-changed=packaging/landdive.ico");
        let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".to_string());
        let major = std::env::var("CARGO_PKG_VERSION_MAJOR").unwrap_or_else(|_| "0".to_string());
        let minor = std::env::var("CARGO_PKG_VERSION_MINOR").unwrap_or_else(|_| "0".to_string());
        let patch = std::env::var("CARGO_PKG_VERSION_PATCH").unwrap_or_else(|_| "0".to_string());
        let macros = [
            format!("LANDDIVE_VERSION_MAJOR={major}"),
            format!("LANDDIVE_VERSION_MINOR={minor}"),
            format!("LANDDIVE_VERSION_PATCH={patch}"),
            format!("LANDDIVE_VERSION_STRING={version}"),
        ];
        embed_resource::compile_for(
            "packaging/landdive.rc",
            ["landdive"],
            embed_resource::ParamsMacrosAndIncludeDirs(&macros, ["packaging"]),
        )
        .manifest_required()
        .expect("embed Landdive's Windows icon and version metadata");
    }
}
