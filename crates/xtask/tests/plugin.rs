use std::fs;
use std::path::Path;

#[test]
fn generated_plugin_is_up_to_date() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let expected = xtask::build(&root.join("plugin")).unwrap();
    let actual = fs::read_to_string(root.join("yamato.plugin.zsh")).unwrap();
    assert!(
        actual == expected,
        "yamato.plugin.zsh is out of date. Run cargo xtask build-plugin."
    );
}
