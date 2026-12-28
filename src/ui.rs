use super::*;
use std::ptr::{null, null_mut};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
        UI::WindowsAndMessaging::*,
    },
    core::w,
};

thread_local! {
    static UPDATES: RefCell<update::Updater> = RefCell::new(update::Updater::default());
}
unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_COMMAND if wp == 2 => {
                RUN.fetch_xor(true, Relaxed);
                update(hwnd);
            }
            WM_COMMAND if wp == 4 => {
                if UPDATES.with(|u| u.borrow().ready()) {
                    DestroyWindow(hwnd);
                    PostQuitMessage(1);
                } else {
                    UPDATES.with(|u| u.borrow_mut().ask());
                }
            }
            WM_COMMAND if wp == 5 => {
                let on = SendMessageW(GetDlgItem(hwnd, 5), 0xf0, 0, 0) as u32;
                if let Ok(k) = windows_registry::CURRENT_USER.create(SETTINGS) {
                    let _ = k.set_u32("Updates", on);
                }
            }
            WM_TIMER => update(hwnd),
            WM_DESTROY => PostQuitMessage(0),
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
    0
}
unsafe fn update(hwnd: HWND) {
    unsafe {
        UPDATES.with(|u| {
            let mut u = u.borrow_mut();
            u.poll(
                GetForegroundWindow() == hwnd,
                SendMessageW(GetDlgItem(hwnd, 5), 0xf0, 0, 0) == 1,
            );
            for (id, s) in [
                (6, u.message.as_str()),
                (
                    4,
                    if u.ready() {
                        "Restart To Update"
                    } else {
                        "Check now"
                    },
                ),
            ] {
                let item = GetDlgItem(hwnd, id);
                let mut buf = [0u16; 256];
                let n = GetWindowTextW(item, buf.as_mut_ptr(), 256) as usize;
                if !buf[..n].iter().copied().eq(s.encode_utf16()) {
                    let text: Vec<_> = s.encode_utf16().chain([0]).collect();
                    SetWindowTextW(item, text.as_ptr());
                }
            }
        });
        let message = *STATUS.lock().unwrap();
        let text: Vec<u16> = message.encode_utf16().chain([0]).collect();
        let label = GetDlgItem(hwnd, 1);
        let mut old = [0u16; 128];
        let count = GetWindowTextW(label, old.as_mut_ptr(), 128) as usize;
        if old[..=count] != text {
            SetWindowTextW(label, text.as_ptr());
        }
        let button = GetDlgItem(hwnd, 2);
        let length = GetWindowTextW(button, old.as_mut_ptr(), 128) as usize;
        let run = RUN.load(Relaxed);
        let expected = if run { "Stop" } else { "Start" };
        if !old[..length].iter().copied().eq(expected.encode_utf16()) {
            SetWindowTextW(button, if run { w!("Stop") } else { w!("Start") });
        }
    }
}
pub fn show() {
    unsafe {
        let class = w!("UsbEthernetPanel");
        let lock = CreateMutexW(null(), 0, w!("Local\\UsbEthernet.Rust"));
        if lock.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
            let other = FindWindowW(class, null());
            if !other.is_null() {
                ShowWindow(other, SW_RESTORE);
                SetForegroundWindow(other);
            }
            return;
        }
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            lpszClassName: class,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: (COLOR_WINDOW + 1) as HBRUSH,
            ..std::mem::zeroed()
        };
        if RegisterClassW(&wc) == 0 {
            return;
        }
        let hwnd = CreateWindowExW(
            0,
            class,
            w!("USB Ethernet"),
            WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            430,
            305,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            return;
        }
        let font = CreateFontW(-17, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, w!("Segoe UI"));
        for (id, kind, label, x, y, width, height, style) in [
            (
                3,
                w!("STATIC"),
                w!("Windows    /    Android"),
                10,
                18,
                394,
                26,
                1,
            ),
            (1, w!("STATIC"), w!("Starting..."), 6, 52, 402, 30, 1),
            (
                2,
                w!("BUTTON"),
                w!("Stop"),
                127,
                100,
                160,
                40,
                BS_DEFPUSHBUTTON as u32,
            ),
            (4, w!("BUTTON"), w!("Check now"), 215, 156, 182, 34, 0),
            (
                5,
                w!("BUTTON"),
                w!("Automatic updates"),
                18,
                156,
                190,
                34,
                BS_AUTOCHECKBOX as u32,
            ),
            (6, w!("STATIC"), w!(""), 12, 203, 390, 48, 1),
        ] {
            let item = CreateWindowExW(
                0,
                kind,
                label,
                WS_CHILD | WS_VISIBLE | style,
                x,
                y,
                width,
                height,
                hwnd,
                id as HMENU,
                instance,
                null(),
            );
            SendMessageW(item, WM_SETFONT, font as usize, 1);
        }
        let enabled = windows_registry::CURRENT_USER
            .open(SETTINGS)
            .and_then(|k| k.get_u32("Updates"))
            .unwrap_or(1);
        SendMessageW(GetDlgItem(hwnd, 5), 0xf1, enabled as usize, 0);
        SetTimer(hwnd, 1, 250, None);
        ShowWindow(hwnd, SW_SHOW);
        let task = thread::spawn(worker);
        let mut msg = std::mem::zeroed::<MSG>();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        EXIT.store(true, Relaxed);
        task.join().unwrap();
        DeleteObject(font);
        CloseHandle(lock);
        UPDATES.with(|u| {
            let mut u = u.borrow_mut();
            if u.ready()
                && let Err(e) = u.install(msg.wParam == 1, &[])
            {
                let text: Vec<_> = format!("Update failed. {e}")
                    .encode_utf16()
                    .chain([0])
                    .collect();
                MessageBoxW(null_mut(), text.as_ptr(), w!("USB Ethernet"), MB_ICONERROR);
            }
        });
    }
}
