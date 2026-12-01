fn main() {
    // Debug info in the generated code lets `i-slint-backend-testing` find an element by its id
    // or accessible label in UI tests. Enabled for dev/test builds and off for release.
    let config = slint_build::CompilerConfiguration::new().with_debug_info(cfg!(debug_assertions));
    slint_build::compile_with_config("../stremio-lightning/ui/main.slint", config)
        .expect("failed to compile Slint UI");
    println!("cargo:rerun-if-changed=../stremio-lightning/ui");
}
