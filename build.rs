fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    println!("cargo:rerun-if-changed=res/quotahub.ico");
    let root = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let icon = root
        .join("res/quotahub.ico")
        .display()
        .to_string()
        .replace('\\', "\\\\");
    let rc = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("quotahub.rc");
    std::fs::write(&rc, format!("1 ICON \"{icon}\"\n")).unwrap();
    embed_resource::compile(&rc, embed_resource::NONE)
        .manifest_required()
        .unwrap();
    let key = root.join("release-signing.pub");
    println!("cargo:rerun-if-changed={}", key.display());
    println!("cargo:rerun-if-env-changed=QUOTAHUB_RELEASE_KEY");
    let file_key = std::fs::read_to_string(&key).ok().filter(|value| !value.trim().is_empty());
    let env_key = std::env::var("QUOTAHUB_RELEASE_KEY")
        .ok()
        .filter(|value| !value.trim().is_empty());
    if let Some(hex) = file_key.or(env_key) {
        let hex = hex.trim();
        assert!(
            hex.len() == 128 && hex.chars().all(|c| c.is_ascii_hexdigit()),
            "release-signing.pub must hold 64 bytes (X || Y) as hex"
        );
        println!("cargo:rustc-env=QUOTAHUB_RELEASE_KEY={hex}");
    }
    println!("cargo:rerun-if-env-changed=QUOTAHUB_RELEASE_REPO");
    if let Ok(repo) = std::env::var("QUOTAHUB_RELEASE_REPO") {
        assert!(
            repo.split_once('/')
                .is_some_and(|(owner, name)| !owner.is_empty()
                    && !name.is_empty()
                    && owner
                        .bytes()
                        .chain(name.bytes())
                        .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))),
            "QUOTAHUB_RELEASE_REPO must be an explicit owner/name"
        );
        println!("cargo:rustc-env=QUOTAHUB_RELEASE_REPO={repo}");
    }
    if std::env::var_os("CARGO_FEATURE_EXPERIMENTAL_XAML").is_none() {
        return;
    }
    let p = std::path::PathBuf::from("src/experimental_xaml/vendor/publisher");
    println!("cargo:rerun-if-changed={}", p.display());
    cc::Build::new()
        .cpp(true)
        .std("c++17")
        .flag("/EHsc")
        .include(&p)
        .file(p.join("widget_bridge_publisher.cpp"))
        .file(p.join("publisher_ffi.cpp"))
        .compile("quotahub_xaml_publisher");
    println!("cargo:rustc-link-lib=Advapi32");
    println!("cargo:rustc-link-lib=User32");
}
