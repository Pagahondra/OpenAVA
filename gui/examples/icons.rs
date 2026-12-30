//! Writes the icons the packages need into a folder: `cargo run -p openava-gui --example icons -- <folder>`

#[path = "../icon.rs"]
mod icon;

use std::error::Error;
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn Error>> {
    let folder = PathBuf::from(std::env::args_os().nth(1).ok_or("usage: icons <folder>")?);
    let mac = folder.join("openava.iconset");
    std::fs::create_dir_all(&mac)?;
    for size in [16, 24, 32, 48, 64, 128, 256, 512] {
        icon::draw(size, 1.0)?.save_png(folder.join(format!("{size}.png")))?;
    }
    std::fs::write(folder.join("openava.ico"), icon::ico()?)?;
    // The other icons in the Dock fill 824 of 1024 pixels. `iconutil` makes the .icns from these names.
    for size in [16, 32, 128, 256, 512] {
        icon::draw(size, 824.0 / 1024.0)?.save_png(mac.join(format!("icon_{size}x{size}.png")))?;
        icon::draw(size * 2, 824.0 / 1024.0)?.save_png(mac.join(format!("icon_{size}x{size}@2x.png")))?;
    }
    Ok(())
}
