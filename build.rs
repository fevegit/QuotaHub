fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") { return; }
    println!("cargo:rerun-if-changed=res/quotahub.ico");
    let root = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let icon = root.join("res/quotahub.ico").display().to_string().replace('\\', "\\\\");
    let rc = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("quotahub.rc");
    std::fs::write(&rc, format!("1 ICON \"{icon}\"\n")).unwrap();
    embed_resource::compile(&rc, embed_resource::NONE).manifest_required().unwrap();
    if std::env::var_os("CARGO_FEATURE_EXPERIMENTAL_XAML").is_none() { return; }
    let p = std::path::PathBuf::from("src/experimental_xaml/vendor/publisher");
    println!("cargo:rerun-if-changed={}", p.display());
    cc::Build::new().cpp(true).std("c++17").flag("/EHsc").include(&p)
        .file(p.join("widget_bridge_publisher.cpp")).file(p.join("publisher_ffi.cpp")).compile("quotahub_xaml_publisher");
    println!("cargo:rustc-link-lib=Advapi32");
    println!("cargo:rustc-link-lib=User32");
}
