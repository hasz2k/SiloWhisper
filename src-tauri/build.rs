/// Na MSVC crate `cmake` nadpisuje flagi Release własnymi, bez `/O2`: whisper.cpp powstaje wtedy bez optymalizacji
/// i na procesorze działa około 10× wolniej (tak wyszły wersje do 0.5.0). Poprawne flagi podajemy przez środowisko.
fn require_optimized_whisper() {
    let var = |name: &str| std::env::var(name).unwrap_or_default();
    if var("CARGO_CFG_TARGET_ENV") != "msvc" || var("PROFILE") != "release" {
        return;
    }
    for name in ["CMAKE_C_FLAGS_RELEASE", "CMAKE_CXX_FLAGS_RELEASE"] {
        println!("cargo:rerun-if-env-changed={name}");
        if !var(name).contains("O2") {
            panic!(
                "{name} must be \"-MD -O2 -Ob2 -DNDEBUG\", otherwise whisper.cpp is built without optimization. \
                 Set it, run `cargo clean --release -p whisper-rs-sys` and build again (docs/WINDOWS.md)."
            );
        }
    }
}

fn main() {
    require_optimized_whisper();
    // Wersja z Microsoft Store wyłącza własny updater (`STORE_BUILD` w lib.rs).
    println!("cargo:rerun-if-env-changed=SILOWHISPER_STORE");
    #[cfg(target_os = "macos")]
    {
        println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
        println!("cargo:rustc-link-arg=-Wl,-rpath,/Applications/Xcode.app/Contents/Developer/Toolchains/XcodeDefault.xctoolchain/usr/lib/swift/macosx");

        if let Ok(output) = std::process::Command::new("clang")
            .arg("--print-libgcc-file-name")
            .output()
        {
            if output.status.success() {
                let lib_path = String::from_utf8_lossy(&output.stdout).trim().to_string();
                let path = std::path::Path::new(&lib_path);
                if let (Some(dir), Some(file_stem)) = (path.parent(), path.file_stem()) {
                    let lib_name = file_stem
                        .to_string_lossy()
                        .strip_prefix("lib")
                        .unwrap_or("clang_rt.osx")
                        .to_string();
                    println!("cargo:rustc-link-search=native={}", dir.display());
                    println!("cargo:rustc-link-lib=static={}", lib_name);
                }
            }
        }
    }
    tauri_build::build()
}
