use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-env-changed=DIOMETRA_EMBED_INSPECTOR");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("inspector.js");
    if env::var("DIOMETRA_EMBED_INSPECTOR").as_deref() == Ok("1") {
        let bundle = "../target/diometra-inspector.js";
        println!("cargo:rerun-if-changed={bundle}");
        fs::copy(bundle, out).expect("run python3 -B tools/build_inspector.py first");
    } else {
        fs::write(out, "").unwrap();
    }
}
