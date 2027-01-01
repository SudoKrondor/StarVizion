//! Gives StarVizion's program file on Windows its icon, and its name and version in the file's properties.

use std::error::Error;

const ICON: &str = "../../assets/icon/starvizion.ico";

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed={ICON}");
    if std::env::var("CARGO_CFG_TARGET_OS")? != "windows" {
        return Ok(());
    }
    winresource::WindowsResource::new()
        .set_icon(ICON)
        // WHY: the task manager and Windows' own questions show the description as the program's name.
        .set("FileDescription", "StarVizion")
        .set("ProductName", "StarVizion")
        .compile()?;
    Ok(())
}
