//! Where the database lives. Desktop application and MCP server must agree on it.

use std::env;
use std::ffi::OsString;
use std::path::PathBuf;

/// `OPENAVA_DB` if set, else `openava.db` in the user's data folder.
pub fn database_path() -> PathBuf {
    path_from(|name| env::var_os(name).filter(|value| !value.is_empty()))
}

fn path_from(variable: impl Fn(&str) -> Option<OsString>) -> PathBuf {
    if let Some(file) = variable("OPENAVA_DB") {
        return file.into();
    }
    let home = |rest: &str| variable("HOME").map(|home| PathBuf::from(home).join(rest));
    let folder = if cfg!(windows) {
        variable("APPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        home("Library/Application Support")
    } else {
        // The XDG rules: a relative path is to be ignored.
        variable("XDG_DATA_HOME").map(PathBuf::from).filter(|path| path.is_absolute()).or_else(|| home(".local/share"))
    };
    folder.unwrap_or_default().join("openava").join("openava.db")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_variable_wins() {
        let path = path_from(|name| (name == "OPENAVA_DB").then(|| "elsewhere.db".into()));
        assert_eq!(path, PathBuf::from("elsewhere.db"));
    }

    #[test]
    #[cfg(all(unix, not(target_os = "macos")))]
    fn linux_follows_xdg() {
        let with = |xdg: Option<&'static str>| {
            path_from(move |name| match name {
                "HOME" => Some("/users/test".into()),
                "XDG_DATA_HOME" => xdg.map(Into::into),
                _ => None,
            })
        };
        assert_eq!(with(None), PathBuf::from("/users/test/.local/share/openava/openava.db"));
        assert_eq!(with(Some("/data")), PathBuf::from("/data/openava/openava.db"));
        assert_eq!(with(Some("relative")), with(None));
    }

    #[test]
    #[cfg(windows)]
    fn windows_uses_appdata() {
        let path = path_from(|name| (name == "APPDATA").then(|| r"C:\Data".into()));
        assert_eq!(path, PathBuf::from(r"C:\Data\openava\openava.db"));
    }
}
