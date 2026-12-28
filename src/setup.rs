use std::{env, fs, io, path::PathBuf, process::Command};

pub fn run() -> io::Result<()> {
    let source = env::current_exe()?;
    let shell = PathBuf::from(env::var_os("SystemRoot").ok_or(io::ErrorKind::NotFound)?)
        .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let result = Command::new(shell)
        .current_dir(env::temp_dir())
        .env("USB_ETHERNET_SETUP", source)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("../install.ps1"),
        ])
        .status()?;
    if result.code() == Some(2) {
        return Ok(());
    }
    if !result.success() {
        std::process::exit(1)
    }
    let dest = PathBuf::from(env::var_os("LOCALAPPDATA").ok_or(io::ErrorKind::NotFound)?)
        .join("UsbEthernetRs");
    if dest.join("usb-ethernet.exe").is_file() {
        windows_registry::CURRENT_USER
            .create(crate::SETTINGS)
            .map_err(io::Error::other)?
            .set_string("DisplayVersion", env!("CARGO_PKG_VERSION"))
            .map_err(io::Error::other)?;
        fs::write(dest.join("LICENSE"), include_str!("../LICENSE"))?;
        fs::write(
            dest.join("THIRD-PARTY.txt"),
            include_str!("../THIRD-PARTY.txt"),
        )?;
    }
    Ok(())
}
