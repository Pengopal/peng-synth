//! The shipped engine must have no other source of randomness and no browser code.
use std::process::Command;

#[test]
fn the_engine_depends_on_no_random_or_browser_crate() {
    let out = Command::new(env!("CARGO"))
        .args(["tree", "-p", "peng-synth-engine", "-e", "normal", "--prefix", "none", "--offline"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let tree = String::from_utf8(out.stdout).unwrap();
    assert!(tree.contains("peng-synth-engine"));
    for line in tree.lines() {
        let name = line.split(' ').next().unwrap_or_default();
        assert!(!matches!(name, "rand" | "rand_chacha" | "getrandom" | "wasm-bindgen" | "js-sys"), "found {name}");
    }
}
