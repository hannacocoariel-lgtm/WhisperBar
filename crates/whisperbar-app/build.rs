use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-env-changed=WHISPERBAR_EMBED_ICON");
    println!("cargo:rerun-if-env-changed=WINDRES");
    println!("cargo:rerun-if-changed=../../assets/whisperbar-app-icon.ico");

    let is_windows = env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows");
    let embed_icon = env::var("WHISPERBAR_EMBED_ICON").as_deref() == Ok("1");
    if !is_windows || !embed_icon {
        return;
    }

    let manifest_dir =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("Cargo manifest directory"));
    let icon_path = manifest_dir
        .join("../../assets/whisperbar-app-icon.ico")
        .canonicalize()
        .expect("could not resolve assets/whisperbar-app-icon.ico");
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo output directory"));
    let resource_script = out_dir.join("whisperbar-icon.rc");
    let resource_object = out_dir.join("whisperbar-icon.o");
    let escaped_icon_path = icon_path
        .to_string_lossy()
        .replace('\\', "\\\\")
        .replace('"', "\\\"");
    fs::write(
        &resource_script,
        format!("1 ICON \"{escaped_icon_path}\"\n"),
    )
    .expect("could not write generated Windows resource script");

    let windres = env::var_os("WINDRES").unwrap_or_else(|| "windres".into());
    let status = Command::new(&windres)
        .arg("--input-format=rc")
        .arg("--output-format=coff")
        .arg("--output")
        .arg(&resource_object)
        .arg(&resource_script)
        .status()
        .unwrap_or_else(|error| {
            panic!(
                "failed to run {}: {error}",
                PathBuf::from(&windres).display()
            )
        });
    if !status.success() {
        panic!("windres exited with {status}; the WhisperBar EXE icon was not embedded");
    }

    println!(
        "cargo:rustc-link-arg-bin=whisperbar={}",
        resource_object.display()
    );
}
