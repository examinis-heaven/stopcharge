use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/app.ico");

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let res_obj = out_dir.join("app_res.o");

    let status = Command::new("windres")
        .args([
            "assets/app.rc",
            "-O",
            "coff",
            "-o",
            res_obj.to_str().expect("invalid OUT_DIR path"),
        ])
        .status()
        .expect("Failed to invoke windres");

    assert!(status.success(), "windres failed to compile assets/app.rc");
    println!("cargo:rustc-link-arg={}", res_obj.display());
}
