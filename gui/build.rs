//! Draws the icon of the window, and builds icon and version into the program for Windows.

mod icon;

use std::error::Error;
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn Error>> {
    for file in ["build.rs", "icon.rs", "../docs/images/icon.svg"] {
        println!("cargo:rerun-if-changed={file}");
    }
    let folder = PathBuf::from(std::env::var_os("OUT_DIR").ok_or("cargo sets OUT_DIR")?);

    let picture = icon::draw(256, 1.0)?;
    let pixels = picture.pixels().iter().map(|pixel| pixel.demultiply());
    let rgba: Vec<u8> = pixels.flat_map(|pixel| [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()]).collect();
    std::fs::write(folder.join("icon.rgba"), rgba)?;

    #[cfg(windows)]
    {
        let file = folder.join("openava.ico");
        std::fs::write(&file, icon::ico()?)?;
        winresource::WindowsResource::new()
            .set_icon(file.to_str().ok_or("a path that is not Unicode")?)
            .set("ProductName", "OpenAVA")
            .set("FileDescription", "OpenAVA")
            .compile()?;
    }
    Ok(())
}
