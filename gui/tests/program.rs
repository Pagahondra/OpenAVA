//! The program as it is started: options, and what the packages rely on.

use std::process::Command;

#[test]
fn options_do_not_open_a_window() {
    let folder = std::env::temp_dir().join(format!("openava-program-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let openava = |argument: &str| {
        Command::new(env!("CARGO_BIN_EXE_openava")).arg(argument).current_dir(&folder).output().unwrap()
    };

    let version = openava("--version");
    assert!(version.status.success());
    assert_eq!(String::from_utf8_lossy(&version.stdout).trim(), format!("OpenAVA {}", env!("CARGO_PKG_VERSION")));
    assert!(String::from_utf8_lossy(&openava("--help").stdout).contains("openava [file]"));

    // A mistyped option is not the name of a new database.
    assert_eq!(openava("--verson").status.code(), Some(2));
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_app_id_is_the_same_everywhere() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let env = std::fs::read_to_string(root.join("packaging/env.sh")).unwrap();
    assert!(env.contains(&format!("APP_ID={}\n", openava_gui::APP_ID)));
}
