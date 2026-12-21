use std::env;

fn main() {
    let crate_dir = env::var("CARGO_MANIFEST_DIR").unwrap();
    let config = cbindgen::Config::from_file("cbindgen.toml").expect("config file not found");

    println!("cargo:rerun-if-changed=../client/src");
    println!("cargo:rerun-if-changed=../shared/src");
    println!("cargo:rerun-if-changed=./src");

    cbindgen::Builder::new()
        .with_config(config)
        .with_crate(crate_dir)
        .generate()
        .expect("Unable to generate bindings")
        .write_to_file("include/client_ffi.h");
}
