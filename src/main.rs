#![windows_subsystem = "windows"]
mod release;
mod setup;
mod update;
const SETTINGS: &str = r"Software\UsbEthernetRs";
mod ui;
use std::{
    cell::RefCell,
    io::{BufRead, BufReader},
    os::windows::process::CommandExt,
    process::{Child, Command, Stdio},
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    NetworkManagement::IpHelper::{GetBestInterface, GetIfEntry, MIB_IFROW},
    System::Power::*,
};

static RUN: AtomicBool = AtomicBool::new(true);
static EXIT: AtomicBool = AtomicBool::new(false);
static STATUS: Mutex<&str> = Mutex::new("Starting...");
const SOCKET: &str = "localabstract:gnirehtet";
const PACKAGE: &str = "com.genymobile.gnirehtet";
const COMPONENT: &str = "com.genymobile.gnirehtet/.GnirehtetActivity";

thread_local! { static SERIAL: RefCell<Option<String>> = const { RefCell::new(None) }; }

fn status(message: &'static str) {
    *STATUS.lock().unwrap() = message;
}
fn ethernet() -> bool {
    let mut index = 0;
    unsafe {
        if GetBestInterface(u32::from_ne_bytes([1, 1, 1, 1]), &mut index) != 0 {
            return false;
        }
        let mut row: MIB_IFROW = std::mem::zeroed();
        row.dwIndex = index;
        GetIfEntry(&mut row) == 0 && row.dwType == 6
    }
}
fn command(program: &str) -> Command {
    let mut cmd = Command::new(std::env::current_exe().unwrap().with_file_name(program));
    cmd.creation_flags(0x08000000).stdin(Stdio::null());
    cmd
}
fn adb(args: &[&str]) -> Option<String> {
    let mut cmd = command("adb.exe");
    if let Some(serial) = SERIAL.with_borrow(Clone::clone) {
        cmd.args(["-s", &serial]);
    } else {
        cmd.arg("-d");
    }
    let mut child = cmd
        .current_dir(std::env::current_exe().ok()?.parent()?)
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let timeout = match args.first().copied() {
        Some("install") => 120,
        Some("get-serialno") => 20,
        _ => 5,
    };
    let limit = Instant::now() + Duration::from_secs(timeout);
    while child.try_wait().ok()?.is_none() {
        if Instant::now() >= limit {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        thread::sleep(Duration::from_millis(25));
    }
    let out = child.wait_with_output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}
fn attached() -> bool {
    let Some(serial) = adb(&["get-serialno"]) else {
        return false;
    };
    if serial.is_empty() || serial == "unknown" || adb(&["get-state"]).as_deref() != Some("device")
    {
        return false;
    }
    SERIAL.set(Some(serial));
    true
}
fn map_usb() -> bool {
    adb(&["reverse", SOCKET, "tcp:31416"]).is_some()
}
fn stop_phone() {
    if attached() {
        if adb(&["shell", "am", "force-stop", PACKAGE]).is_none() {
            status("Disconnect Gnirehtet on your phone.");
        }
        adb(&["reverse", "--remove", SOCKET]);
    } else {
        status("USB missing. Stop Gnirehtet on your phone.");
    }
}
enum Event {
    Ready,
    Connected,
    Lost,
}
fn event(line: &str) -> Option<Event> {
    if line.contains("Relay: Relay server started") {
        Some(Event::Ready)
    } else if line.contains("TunnelServer: Client #") && line.ends_with(" connected") {
        Some(Event::Connected)
    } else if line.contains("TunnelServer: Client #") && line.ends_with(" disconnected") {
        Some(Event::Lost)
    } else {
        None
    }
}
struct Relay(Child);
impl Drop for Relay {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn session() -> Result<(), &'static str> {
    let mut relay = Relay(
        command("gnirehtet.exe")
            .arg("relay")
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "Missing gnirehtet.exe")?,
    );
    let mut log = BufReader::new(relay.0.stdout.take().unwrap());
    let (tx, rx) = std::sync::mpsc::channel();
    thread::spawn(move || {
        let mut line = String::new();
        loop {
            line.clear();
            if !matches!(log.read_line(&mut line), Ok(n) if n > 0) {
                break;
            }
            if let Some(e) = event(line.trim_end())
                && tx.send(e).is_err()
            {
                break;
            }
        }
    });
    if !matches!(rx.recv_timeout(Duration::from_secs(3)), Ok(Event::Ready)) {
        return Err("Relay unavailable. Close other Gnirehtet apps.");
    }
    unsafe {
        SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED);
    }
    let mut connected = false;
    let mut started = false;
    let mut next = Instant::now();
    let mut launch = Instant::now();
    let mut result = Ok(());
    SERIAL.set(None);
    let mut checked = false;
    while RUN.load(Relaxed) && !EXIT.load(Relaxed) {
        match rx.recv_timeout(Duration::from_millis(150)) {
            Ok(Event::Connected) => {
                connected = true;
                status("Connected   /   Ethernet via USB");
            }
            Ok(Event::Lost) => {
                connected = false;
                next = Instant::now();
                status("Reconnecting...");
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                result = Err("Relay exited. Press Start to retry.");
                break;
            }
            _ => {}
        }
        if Instant::now() < next {
            continue;
        }
        next = Instant::now() + Duration::from_secs(1);
        if !ethernet() {
            if started {
                stop_phone();
                started = false;
                connected = false;
            }
            status("Waiting for Ethernet...");
            continue;
        }
        if connected {
            continue;
        }
        if !attached() {
            status("Connect one USB device and allow debugging.");
            continue;
        }
        if !checked {
            if !adb(&["shell", "pm", "path", PACKAGE]).is_some_and(|s| s.starts_with("package:")) {
                status("Approve installation on Android if asked.");
                if !adb(&["install", "-r", "gnirehtet.apk"]).is_some_and(|s| s.contains("Success"))
                {
                    result = Err("Install failed. Check phone, then press Start.");
                    break;
                }
            }
            checked = true;
        }
        if !map_usb() {
            status("USB setup failed. Retrying...");
            continue;
        }
        if started && Instant::now() < launch {
            continue;
        }
        if started && adb(&["shell", "pidof", PACKAGE]).is_some() {
            status("Waiting for VPN. Check your phone.");
            continue;
        }
        status("Connecting... Allow VPN if prompted.");
        started = true;
        launch = Instant::now() + Duration::from_secs(6);
        if adb(&[
            "shell",
            "am",
            "start",
            "-a",
            "com.genymobile.gnirehtet.START",
            "-n",
            COMPONENT,
        ])
        .is_none()
        {
            status("Could not start receiver. Retrying...");
        }
    }
    status("Stopped");
    if started {
        stop_phone()
    }
    unsafe {
        SetThreadExecutionState(ES_CONTINUOUS);
    }
    result
}
fn worker() {
    while !EXIT.load(Relaxed) {
        if RUN.load(Relaxed) {
            status("Starting...");
            if let Err(message) = session() {
                status(message);
                RUN.store(false, Relaxed);
            }
        }
        thread::sleep(Duration::from_millis(100));
    }
}
fn main() {
    if std::env::current_exe()
        .ok()
        .and_then(|p| {
            p.file_name()
                .map(|n| n.eq_ignore_ascii_case("usb-ethernet.exe"))
        })
        .unwrap_or(false)
    {
        ui::show()
    } else if let Err(error) = setup::run() {
        let message: Vec<u16> = error.to_string().encode_utf16().chain([0]).collect();
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(
                std::ptr::null_mut(),
                message.as_ptr(),
                windows_sys::core::w!("Setup failed"),
                16,
            );
        }
        std::process::exit(1);
    }
}

#[test]
fn distinguishes_disconnect() {
    assert!(matches!(
        event("INFO TunnelServer: Client #0 connected"),
        Some(Event::Connected)
    ));
    assert!(matches!(
        event("INFO TunnelServer: Client #0 disconnected"),
        Some(Event::Lost)
    ));
    assert!(event("INFO TcpConnection: Close").is_none());
}
