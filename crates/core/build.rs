fn main() {
    #[cfg(target_os = "macos")]
    {
        if std::env::var("CARGO_FEATURE_NATIVE_HEIC_MACOS").is_ok()
            && std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos")
        {
            println!("cargo:rustc-link-lib=framework=ImageIO");
            println!("cargo:rustc-link-lib=framework=CoreGraphics");
            println!("cargo:rustc-link-lib=framework=CoreFoundation");
        }
    }
}
