use std::env;
use std::path::PathBuf;

const CBLITE_VERSION: &str = "4.1.3";

fn main() {
    napi_build::setup();
    println!("cargo:rerun-if-env-changed=CBLITE_DIR");

    let os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let platform = match (os.as_str(), arch.as_str()) {
        ("macos", _) => "macos".to_string(),
        ("linux", "x86_64") => "linux-x86_64".to_string(),
        ("linux", "aarch64") => "linux-arm64".to_string(),
        ("windows", "x86_64") => "windows-x86_64".to_string(),
        ("windows", "aarch64") => "windows-arm64".to_string(),
        _ => format!("{os}-{arch}"),
    };

    // build.sh downloads Couchbase Lite C to target/cblite/<platform>/libcblite-<version>.
    let root = env::var_os("CBLITE_DIR").map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap())
            .join("target/cblite")
            .join(&platform)
            .join(format!("libcblite-{CBLITE_VERSION}"))
    });
    let lib_dir = match os.as_str() {
        "linux" => {
            let triple = if arch == "aarch64" { "aarch64-linux-gnu" } else { "x86_64-linux-gnu" };
            root.join("lib").join(triple)
        }
        _ => root.join("lib"),
    };
    if !lib_dir.is_dir() {
        println!(
            "cargo:warning=Couchbase Lite C not found at {}; run build.sh or set CBLITE_DIR",
            root.display()
        );
    }
    println!("cargo:rustc-link-search=native={}", lib_dir.display());
    println!("cargo:rustc-link-lib=dylib=cblite");

    match os.as_str() {
        "linux" => {
            println!("cargo:rustc-cdylib-link-arg=-Wl,-rpath,$ORIGIN");
        }
        "macos" => {
            println!("cargo:rustc-cdylib-link-arg=-Wl,-rpath,@loader_path");
            println!("cargo:rustc-cdylib-link-arg=-Wl,-rpath,{}", lib_dir.display());
        }
        _ => {}
    }
}
