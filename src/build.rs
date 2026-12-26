fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=src/presets/preset.proto");

    // protox compiles the schema in Rust, so building needs no `protoc` install.
    let descriptors = protox::compile(["preset.proto"], ["src/presets"])?;
    prost_build::Config::new()
        // Ordered maps, so that saving the same preset again writes the same bytes.
        .btree_map(["."])
        .compile_fds(descriptors)?;
    Ok(())
}
