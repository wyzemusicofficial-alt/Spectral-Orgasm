fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Delegate to the `nih_plug_xtask` library entry point which handles
    // argument parsing and bundling logic. Convert the anyhow::Error into a
    // boxed `std::error::Error` so the return type matches the xtask binary.
    if let Err(e) = nih_plug_xtask::main() {
        // Print the error and exit with a non-zero code rather than trying to
        // convert `anyhow::Error` into a `Box<dyn std::error::Error>`.
        eprintln!("{}", e);
        std::process::exit(1);
    }
    Ok(())
}
