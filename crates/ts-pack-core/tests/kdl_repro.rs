#![allow(clippy::print_stdout, clippy::print_stderr, clippy::dbg_macro)] // ~keep: test/bench code prints by design
#[test]
fn kdl_process_via_download() {
    let cfg = tree_sitter_language_pack::ProcessConfig::new("kdl");
    let r = tree_sitter_language_pack::Pack::new().process("host \"localhost\"\nport 8080\n", &cfg);
    println!("result: {:?}", r);
    assert!(r.is_ok(), "kdl process failed: {:?}", r);
}
