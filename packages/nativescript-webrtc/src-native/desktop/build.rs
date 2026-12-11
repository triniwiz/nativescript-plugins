fn main() {
    napi_build::setup();

    // libwebrtc references glib/gio for the desktop capture portal but webrtc-sys leaves them unlinked.
    // --no-as-needed: these precede libwebrtc.a on the link line, so --as-needed would drop them.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        println!("cargo:rustc-cdylib-link-arg=-Wl,--push-state,--no-as-needed");
        for lib in ["glib-2.0", "gobject-2.0", "gio-2.0"] {
            println!("cargo:rustc-cdylib-link-arg=-l{lib}");
        }
        println!("cargo:rustc-cdylib-link-arg=-Wl,--pop-state");
    }
}
