//! Compiles the Vulkan loader shim for builds with the feature `vulkan`.

fn main() {
    println!("cargo:rerun-if-changed=src/loader.c");
    println!("cargo:rerun-if-env-changed=VULKAN_SDK");
    let vulkan = std::env::var_os("CARGO_FEATURE_VULKAN").is_some();
    let macos = std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "macos");
    if !vulkan || macos {
        return;
    }
    let sdk = std::env::var("VULKAN_SDK").expect("VULKAN_SDK is set in .cargo/config.toml");
    let sdk = std::path::PathBuf::from(sdk);
    let header = sdk.join("include/vulkan/vulkan_core.h");
    assert!(
        header.is_file(),
        "{} is missing: run scripts/vulkan-sdk.sh first",
        header.display()
    );
    // The stand-in for the loader library, before the system's own one.
    println!(
        "cargo:rustc-link-search=native={}",
        sdk.join("lib").display()
    );
    cc::Build::new()
        .file("src/loader.c")
        .include(sdk.join("include"))
        .warnings(true)
        .compile("sayglyph_vulkan_loader");
}
