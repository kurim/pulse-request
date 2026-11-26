// Embeds the app exe (env PULSE_PAYLOAD) compressed into the setup. Without it the payload is empty
// (cargo check / CI) and the setup refuses to install.
use flate2::{write::ZlibEncoder, Compression};
use std::{env, fs, io::Write, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-env-changed=PULSE_PAYLOAD");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join("payload.bin");
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::best());
    if let Ok(p) = env::var("PULSE_PAYLOAD") {
        println!("cargo:rerun-if-changed={p}");
        enc.write_all(&fs::read(&p).expect("PULSE_PAYLOAD nicht lesbar"))
            .unwrap();
    }
    fs::write(out, enc.finish().unwrap()).unwrap();

    println!("cargo:rerun-if-changed=setup.rc");
    println!("cargo:rerun-if-changed=setup.manifest");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("setup.rc", embed_resource::NONE)
            .manifest_required()
            .unwrap();
    }
}
