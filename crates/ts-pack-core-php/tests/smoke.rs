// The generated PHP build script emits `cargo:rustc-link-arg-tests`; Cargo requires a test
// target to accept it. Keep one so the crate builds without the extension loaded. ~keep
#[test]
fn crate_builds_without_the_php_extension() {}
