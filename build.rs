fn main() {
    let manifest_path = std::path::Path::new("app.manifest")
        .canonicalize()
        .expect("app.manifest must exist");
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!(
        "cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}",
        manifest_path.display()
    );
}
