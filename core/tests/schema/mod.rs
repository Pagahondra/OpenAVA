//! With `OPENAVA_GAEB_SCHEMAS=<folder>`, filled by `scripts/gaeb-schemas.sh`, files are checked with
//! `xmllint` against the official schemas. The Linux runner does so.

use std::path::PathBuf;
use std::process::Command;

pub fn valid(xml: &str, phase: &str, name: &str) {
    if let Some(Err(faults)) = checked(xml, phase, name) {
        panic!("{name}: {faults}");
    }
}

/// What `xmllint` says, or nothing without the schemas.
pub fn checked(xml: &str, phase: &str, name: &str) -> Option<std::result::Result<(), String>> {
    let schemas = std::env::var_os("OPENAVA_GAEB_SCHEMAS").map(PathBuf::from)?;
    let (version, date) = if xml.contains("<Version>3.2<") { ("3.2", "2013-10") } else { ("3.3", "2021-05") };
    let schema = schemas.join(version).join(format!("GAEB_DA_XML_{phase}_{version}_{date}.xsd"));
    let path = std::env::temp_dir().join(format!("openava-{}-{name}.x{phase}", std::process::id()));
    std::fs::write(&path, xml).unwrap();
    let result = Command::new("xmllint").arg("--noout").arg("--schema").args([&schema, &path]).output().unwrap();
    std::fs::remove_file(&path).unwrap();
    let faults = String::from_utf8_lossy(&result.stderr).into_owned();
    Some(if result.status.success() { Ok(()) } else { Err(faults) })
}
