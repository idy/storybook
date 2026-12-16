use std::env;
fn main() {
    println!(
        "cargo:rustc-env=STORYBOOK_BUILD_TARGET={}",
        env::var("TARGET").unwrap()
    );
    println!("cargo:rerun-if-env-changed=GIZLET_RAYLIB_LIB");
    if env::var_os("CARGO_FEATURE_GIZLET_OS").is_some() {
        if let Some(dir) = env::var_os("GIZLET_RAYLIB_LIB") {
            println!("cargo:rustc-link-search=native={}", dir.to_string_lossy());
        }
    }
}
