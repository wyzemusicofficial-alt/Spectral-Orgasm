use std::env;
use std::path::PathBuf;
use std::process::{exit, Command};

fn main() {
    let args: Vec<String> = env::args().collect();

    if args.len() < 2 {
        print_usage();
        exit(1);
    }

    match args[1].as_str() {
        "bundle" => bundle(&args[2..]),
        "bundle-macos" => bundle_macos(&args[2..]),
        "-h" | "--help" | "help" => print_usage(),
        other => {
            eprintln!("Unknown xtask command: {other}");
            print_usage();
            exit(1);
        }
    }
}

fn print_usage() {
    eprintln!("Usage:");
    eprintln!("  cargo xtask bundle [spectral_orgasm] [--release] [--profiling] [--debug]");
    eprintln!("  cargo xtask bundle-macos [--release] [--profiling] [--debug] [--arch universal|arm64|x86_64]");
    eprintln!();
    eprintln!("Examples:");
    eprintln!("  cargo xtask bundle spectral_orgasm --release");
    eprintln!("  cargo xtask bundle --release");
    eprintln!("  cargo xtask bundle-macos --release");
    eprintln!("  cargo xtask bundle-macos --release --arch arm64");
    eprintln!("  cargo xtask bundle");
}

fn bundle_macos(args: &[String]) {
    if env::consts::OS != "macos" {
        eprintln!(
            "The macOS CLAP bundle must be built on macOS with Xcode Command Line Tools installed."
        );
        exit(1);
    }

    let mut profile = "debug";
    let mut arch = "universal";

    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--release" => profile = "release",
            "--profiling" => profile = "profiling",
            "--debug" => profile = "debug",
            "--arch" => match args.next().map(String::as_str) {
                Some("universal") => arch = "universal",
                Some("arm64") => arch = "arm64",
                Some("x86_64") => arch = "x86_64",
                _ => {
                    eprintln!("Expected --arch followed by universal, arm64, or x86_64");
                    exit(1);
                }
            },
            "--arch=universal" => arch = "universal",
            "--arch=arm64" => arch = "arm64",
            "--arch=x86_64" => arch = "x86_64",
            _ => {
                eprintln!("Unknown macOS bundle argument: {arg}");
                exit(1);
            }
        }
    }

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let project_root = manifest_dir.parent().unwrap().to_path_buf();
    let architectures: &[(&str, &str)] = match arch {
        "universal" => &[
            ("aarch64-apple-darwin", "arm64"),
            ("x86_64-apple-darwin", "x86_64"),
        ],
        "arm64" => &[("aarch64-apple-darwin", "arm64")],
        "x86_64" => &[("x86_64-apple-darwin", "x86_64")],
        _ => unreachable!(),
    };

    let profile_dir = if profile == "debug" { "debug" } else { profile };
    let mut dylibs = Vec::new();

    for (target, _) in architectures {
        let mut cargo_args = vec![
            "build".to_string(),
            "--target".to_string(),
            (*target).to_string(),
        ];
        match profile {
            "release" => cargo_args.push("--release".to_string()),
            "profiling" => cargo_args.extend(["--profile".to_string(), "profiling".to_string()]),
            "debug" => {}
            _ => unreachable!(),
        }

        println!("==> cargo {}", cargo_args.join(" "));
        let status = Command::new("cargo")
            .args(&cargo_args)
            .current_dir(&project_root)
            .status()
            .expect("failed to run cargo build");
        if !status.success() {
            eprintln!("cargo build failed for {target} with status: {status}");
            exit(status.code().unwrap_or(1));
        }

        let dylib = project_root
            .join("target")
            .join(target)
            .join(profile_dir)
            .join("libspectral_orgasm.dylib");
        if !dylib.is_file() {
            eprintln!(
                "Expected macOS plugin binary was not produced: {}",
                dylib.display()
            );
            exit(1);
        }
        dylibs.push((dylib, *target));
    }

    let bundle_dir = project_root
        .join("target")
        .join("mac_exports")
        .join("Spectral Orgasm.clap");
    let contents_dir = bundle_dir.join("Contents");
    let executable_dir = contents_dir.join("MacOS");
    if let Err(error) = std::fs::create_dir_all(&executable_dir) {
        eprintln!("Failed to create macOS CLAP bundle directory: {error}");
        exit(1);
    }

    let executable = executable_dir.join("Spectral Orgasm");
    if arch == "universal" {
        let status = Command::new("lipo")
            .arg("-create")
            .args(dylibs.iter().map(|(path, _)| path))
            .arg("-output")
            .arg(&executable)
            .status()
            .expect("failed to run lipo; install Xcode Command Line Tools");
        if !status.success() {
            eprintln!("lipo failed to create the universal macOS plugin binary: {status}");
            exit(status.code().unwrap_or(1));
        }
    } else if let Err(error) = std::fs::copy(&dylibs[0].0, &executable) {
        eprintln!("Failed to copy macOS plugin binary into CLAP bundle: {error}");
        exit(1);
    }

    let plist = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n\
         <dict>\n\
           <key>CFBundleExecutable</key><string>Spectral Orgasm</string>\n\
           <key>CFBundleIdentifier</key><string>com.wyz3music.spectral-orgasm</string>\n\
           <key>CFBundleName</key><string>Spectral Orgasm</string>\n\
           <key>CFBundlePackageType</key><string>BNDL</string>\n\
           <key>CFBundleVersion</key><string>0.1.0</string>\n\
           <key>CFBundleShortVersionString</key><string>0.1.0</string>\n\
         </dict>\n\
         </plist>\n"
    );
    if let Err(error) = std::fs::write(contents_dir.join("Info.plist"), plist) {
        eprintln!("Failed to write CLAP bundle Info.plist: {error}");
        exit(1);
    }

    println!();
    println!("macOS CLAP bundle created: {}", bundle_dir.display());
    println!("Architecture: {arch}; profile: {profile}");
    println!("Copy the entire .clap bundle to ~/Library/Audio/Plug-Ins/CLAP/");
}

fn bundle(args: &[String]) {
    // Parse args: allow optional crate name (ignored, must be spectral_orgasm if present) and profile flags.
    let mut profile = "debug";
    let mut crate_name: Option<String> = None;

    for arg in args {
        match arg.as_str() {
            "--release" => profile = "release",
            "--profiling" => profile = "profiling",
            "--debug" => profile = "debug",
            _ if arg.starts_with("--") => {
                eprintln!("Unknown flag: {arg}");
                exit(1);
            }
            _ => {
                if crate_name.is_none() {
                    crate_name = Some(arg.clone());
                } else {
                    eprintln!("Unexpected argument: {arg}");
                    exit(1);
                }
            }
        }
    }

    if let Some(ref name) = crate_name {
        if name != "spectral_orgasm" {
            eprintln!(
                "Warning: unknown crate '{name}', expected 'spectral_orgasm' — continuing anyway"
            );
        }
    }

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let project_root = manifest_dir.parent().unwrap().to_path_buf(); // spectral_orgasm/

    // Build cargo args
    let mut cargo_args = vec!["build".to_string()];
    match profile {
        "release" => cargo_args.push("--release".to_string()),
        "profiling" => cargo_args.extend(["--profile".to_string(), "profiling".to_string()]),
        "debug" => {} // default
        _ => unreachable!(),
    }

    println!("==> cargo {} (nice-plug)", cargo_args.join(" "));
    println!("    project root: {}", project_root.display());
    println!("    profile: {profile}");

    let status = Command::new("cargo")
        .args(&cargo_args)
        .current_dir(&project_root)
        .status()
        .expect("failed to run cargo build");

    if !status.success() {
        eprintln!("cargo build failed with status: {status}");
        exit(status.code().unwrap_or(1));
    }

    // Post-build: report artifacts and create convenience bundle
    let profile_dir = if profile == "debug" { "debug" } else { profile };
    let target_dir = project_root.join("target").join(profile_dir);

    let main_dll = target_dir.join("spectral_orgasm.dll");

    println!();
    println!("Build succeeded (profile: {profile}). Artifacts:");

    if main_dll.exists() {
        println!(
            "  - main cdylib (used for both CLAP and VST3): {}",
            main_dll.display()
        );
    } else {
        println!("  - main cdylib: {} (NOT FOUND)", main_dll.display());
    }
    // Legacy separate DLL names are no longer produced by `cargo build` with nice-plug 0.3;
    // report them if they exist for debugging but do not use them for bundling.
    for (label, path) in [
        (
            "legacy CLAP DLL (ignored)",
            target_dir.join("spectral_orgasm_clap.dll"),
        ),
        (
            "legacy VST3 DLL (ignored)",
            target_dir.join("spectral_orgasm_vst3.dll"),
        ),
    ] {
        if path.exists() {
            println!(
                "  - {label}: {} (legacy, ignored — bundling from spectral_orgasm.dll)",
                path.display()
            );
        }
    }

    // Create bundled/ convenience output mirroring expected install layout.
    // nice-plug 0.3 exports both CLAP and VST3 from a single cdylib, so copy
    // target/<profile>/spectral_orgasm.dll to both bundle destinations directly.
    let bundled_dir = project_root.join("target").join("bundled");
    if main_dll.exists() {
        if let Err(e) = std::fs::create_dir_all(&bundled_dir) {
            eprintln!("Warning: failed to create bundled dir: {e}");
        } else {
            let dest_clap = bundled_dir.join("Spectral Orgasm.clap");
            if let Err(e) = std::fs::copy(&main_dll, &dest_clap) {
                eprintln!("Warning: failed to copy CLAP to bundled/: {e}");
            } else {
                println!(
                    "  + bundled CLAP: {} (from spectral_orgasm.dll)",
                    dest_clap.display()
                );
            }

            let vst3_bundle = bundled_dir
                .join("Spectral Orgasm.vst3")
                .join("Contents")
                .join("x86_64-win");
            if let Err(e) = std::fs::create_dir_all(&vst3_bundle) {
                eprintln!("Warning: failed to create VST3 bundle dir: {e}");
            } else {
                let dest_vst3 = vst3_bundle.join("Spectral Orgasm.vst3");
                if let Err(e) = std::fs::copy(&main_dll, &dest_vst3) {
                    eprintln!("Warning: failed to copy VST3 to bundled/: {e}");
                } else {
                    println!(
                        "  + bundled VST3: {} (from spectral_orgasm.dll)",
                        dest_vst3.display()
                    );
                }
            }

            println!();
            println!("Bundled output dir: {}", bundled_dir.display());
        }
    } else {
        eprintln!(
            "Warning: main cdylib not found at {}, cannot create bundled output",
            main_dll.display()
        );
    }

    println!();
    println!("Next steps:");
    println!("  CLAP: copy target/{profile_dir}/spectral_orgasm.dll -> C:\\Program Files\\Common Files\\CLAP\\Spectral Orgasm.clap");
    println!("  VST3: copy target/{profile_dir}/spectral_orgasm.dll -> C:\\Program Files\\Common Files\\VST3\\Spectral Orgasm.vst3\\Contents\\x86_64-win\\Spectral Orgasm.vst3");
    if profile == "release" {
        println!("  Installer: open installer.iss in Inno Setup and Build (currently expects spectral_orgasm.dll — update installer.iss when ready)");
    }
}
