use crate::SETTINGS;
use crate::release::{self, Asset, Package, Result};
use semver::Version;
use std::{
    fs,
    path::Path,
    sync::mpsc,
    time::{Duration, Instant},
};
const NAME: &str = "USB Ethernet";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
enum Event {
    Progress(u8),
    Finished(std::result::Result<Option<Package>, String>),
}

fn stage(current: &str, folder: &Path, progress: impl FnMut(u8)) -> Result<Option<Package>> {
    let installed = Version::parse(current)?;
    if release::latest("usb-ethernet-rs")? <= installed {
        return Ok(None);
    }
    let asset = Asset::fetch("usb-ethernet-rs", |_| "usb-ethernet.exe".into())?;
    if asset.version <= installed {
        return Ok(None);
    }
    Ok(Some(asset.download(folder, progress)?))
}
fn replace(
    package: Package,
    exe: &Path,
    relaunch: impl FnOnce(&Path) -> std::io::Result<()>,
) -> Result<()> {
    package.verify()?;
    let backup = tempfile::Builder::new()
        .prefix(&format!("{NAME}-previous-"))
        .tempfile_in(exe.parent().ok_or("Missing application folder")?)?
        .into_temp_path();
    fs::rename(exe, &backup)?;
    if let Err(e) = package.file.persist_noclobber(exe) {
        fs::rename(&backup, exe)?;
        return Err(e.error.into());
    }
    if let Err(e) = relaunch(exe) {
        fs::remove_file(exe)?;
        fs::rename(&backup, exe)?;
        return Err(e.into());
    }
    Ok(())
}
pub struct Updater {
    next: Instant,
    last: Option<Instant>,
    focused: bool,
    manual: bool,
    rx: Option<mpsc::Receiver<Event>>,
    package: Option<Package>,
    pub message: String,
}
impl Default for Updater {
    fn default() -> Self {
        Self {
            next: Instant::now() + Duration::from_secs(5),
            last: None,
            focused: false,
            manual: false,
            rx: None,
            package: None,
            message: format!("{NAME} {VERSION}"),
        }
    }
}
impl Updater {
    pub fn ready(&self) -> bool {
        self.package.is_some()
    }
    pub fn busy(&self) -> bool {
        self.rx.is_some()
    }
    pub fn ask(&mut self) {
        if !self.busy() && !self.ready() {
            self.manual = true;
            self.next = Instant::now();
        }
    }
    pub fn poll(&mut self, focused: bool, enabled: bool) {
        if !enabled && !self.manual {
            if self.busy() || self.ready() {
                *self = Self::default()
            }
            return;
        }
        if enabled
            && focused
            && !self.focused
            && self
                .last
                .is_some_and(|t| t.elapsed() > Duration::from_secs(60))
        {
            self.next = Instant::now();
        }
        self.focused = focused;
        while let Some(rx) = &self.rx {
            match rx.try_recv() {
                Ok(Event::Progress(n)) => self.message = format!("Downloading update   {n}%"),
                Ok(Event::Finished(result)) => {
                    self.rx = None;
                    self.last = Some(Instant::now());
                    self.next = Instant::now() + Duration::from_secs(300);
                    self.message = match result {
                        Ok(Some(p)) => {
                            let msg = format!("Version {} is ready", p.asset.version);
                            self.package = Some(p);
                            msg
                        }
                        Ok(None) => format!("{NAME} {VERSION} is up to date"),
                        Err(e) => format!("Update check failed. {e}"),
                    };
                    if !self.ready() {
                        self.manual = false
                    }
                }
                Err(mpsc::TryRecvError::Empty) => return,
                Err(_) => {
                    self.rx = None;
                    self.manual = false;
                    self.message = "Update interrupted".into();
                    self.next = Instant::now() + Duration::from_secs(300);
                }
            }
        }
        if self.ready() || (!enabled && !self.manual) {
            return;
        }
        let wait = self.next.saturating_duration_since(Instant::now());
        if !wait.is_zero() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.message = "Checking for updates".into();
        std::thread::spawn(move || {
            let result = (|| -> Result<Option<Package>> {
                let exe = std::env::current_exe()?;
                stage(
                    VERSION,
                    exe.parent().ok_or("Missing application folder")?,
                    |n| {
                        let _ = tx.send(Event::Progress(n));
                    },
                )
            })();
            let _ = tx.send(Event::Finished(result.map_err(|e| e.to_string())));
        });
    }
    pub fn install(&mut self, reopen: bool, args: &[std::path::PathBuf]) -> Result<()> {
        let exe = std::env::current_exe()?;
        let p = self.package.take().ok_or("No pending update")?;
        let version_text = p.asset.version.to_string();
        let key = SETTINGS;
        let installed = std::env::var_os("LOCALAPPDATA").is_some_and(|d| {
            exe == std::path::PathBuf::from(d)
                .join("UsbEthernetRs")
                .join("usb-ethernet.exe")
        });
        if installed
            && let Ok(v) = windows_registry::CURRENT_USER
                .open(&key)
                .and_then(|k| k.get_string("DisplayVersion"))
            && Version::parse(&v).is_ok_and(|v| v >= p.asset.version)
        {
            return Err("Another instance updated this app".into());
        }
        replace(p, &exe, |path| {
            if reopen {
                let mut cmd = std::process::Command::new(path);

                cmd.args(args).spawn()?;
            }
            Ok(())
        })?;
        if installed && let Ok(k) = windows_registry::CURRENT_USER.create(&key) {
            let _ = k.set_string("DisplayVersion", version_text);
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disabled_waits_for_manual_check() {
        let mut u = Updater {
            next: Instant::now(),
            ..Default::default()
        };
        u.poll(false, false);
        assert!(!u.busy() && !u.ready());
        u.ask();
        assert!(u.manual);
    }
    #[test]
    #[ignore = "uses the public release"]
    fn staged_update_rolls_back() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("test.exe");
        fs::write(&exe, b"old").unwrap();
        let p = Asset::fetch("Folio", |_| "Folio.exe".into())
            .unwrap()
            .download(dir.path(), |_| {})
            .unwrap();
        assert!(replace(p, &exe, |_| Err(std::io::Error::other("test"))).is_err());
        assert_eq!(fs::read(&exe).unwrap(), b"old");
    }
}
