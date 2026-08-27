fn main() {
    println!("cargo:rerun-if-changed=ui/main.slint");
    println!("cargo:rerun-if-changed=ui/palette.slint");
    slint_build::compile("ui/main.slint").expect("slint compile failed");
}
