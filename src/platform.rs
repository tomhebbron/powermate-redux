use std::{
    collections::BTreeSet,
    io,
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
    sync::mpsc::{self, Receiver, Sender},
    thread,
};
use windows::Win32::{
    Media::Audio::{
        eConsole, eRender, Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator, MMDeviceEnumerator,
    },
    System::Com::*,
};
use windows_sys::Win32::{
    Foundation::*,
    System::{LibraryLoader::*, Threading::*},
    UI::{
        Input::{KeyboardAndMouse::*, *},
        Shell::*,
        WindowsAndMessaging::*,
    },
};
use winreg::{enums::HKEY_CURRENT_USER, RegKey};

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const NAME: &str = "PowerMate Desktop";
const TITLE: &str = "PowerMate Redux";
pub fn startup() -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(RUN)
        .and_then(|k| k.get_value::<String, _>(NAME))
        .is_ok()
}
pub fn set_startup(on: bool) -> io::Result<()> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN)?;
    if on {
        key.set_value(
            NAME,
            &format!("\"{}\" --tray", std::env::current_exe()?.display()),
        )
    } else {
        key.delete_value(NAME)
    }
}
pub fn single_instance() -> bool {
    unsafe {
        let mutex = CreateMutexW(null(), 0, wide(r"Local\GriffinPowerMateDesktop").as_ptr());
        if mutex.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
            restore();
            return false;
        }
        true
    }
}
fn app_name(w: HWND) -> Option<String> {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(w, &mut pid);
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut buf = [0; 1024];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut n);
        CloseHandle(handle);
        if ok == 0 {
            return None;
        }
        Some(
            String::from_utf16_lossy(&buf[..n as usize])
                .rsplit('\\')
                .next()?
                .to_owned(),
        )
    }
}
pub fn foreground() -> String {
    app_name(unsafe { GetForegroundWindow() }).unwrap_or_default()
}
pub fn running() -> Vec<String> {
    unsafe extern "system" fn collect(w: HWND, p: LPARAM) -> i32 {
        if IsWindowVisible(w) != 0 && GetWindowTextLengthW(w) > 0 {
            if let Some(name) = app_name(w) {
                (*(p as *mut BTreeSet<String>)).insert(name);
            }
        }
        1
    }
    let mut set = BTreeSet::<String>::new();
    unsafe {
        EnumWindows(Some(collect), &mut set as *mut _ as isize);
    }
    set.into_iter().collect()
}

pub struct Meter {
    devices: Option<IMMDeviceEnumerator>,
    initialized: bool,
}
impl Meter {
    pub fn new() -> Self {
        unsafe {
            let initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
            let devices = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok();
            Self {
                devices,
                initialized,
            }
        }
    }
    pub fn read(&self) -> Option<(i32, bool)> {
        unsafe {
            let ep = self
                .devices
                .as_ref()?
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .ok()?;
            let volume: IAudioEndpointVolume = ep.Activate(CLSCTX_ALL, None).ok()?;
            Some((
                (volume.GetMasterVolumeLevelScalar().ok()? * 100.).round() as i32,
                volume.GetMute().ok()?.as_bool(),
            ))
        }
    }
}
impl Drop for Meter {
    fn drop(&mut self) {
        self.devices.take();
        if self.initialized {
            unsafe { CoUninitialize() }
        }
    }
}

fn vk(name: &str) -> Option<u16> {
    let s = name.to_ascii_uppercase();
    if s.len() == 1 && s.as_bytes()[0].is_ascii_alphanumeric() {
        return Some(s.as_bytes()[0] as u16);
    }
    if let Some(s) = s.strip_prefix('F') {
        if let Ok(i @ 1..=24) = s.parse::<u16>() {
            return Some(111 + i);
        }
    }
    if let Some(s) = s.strip_prefix('D') {
        if let Ok(i @ 0..=9) = s.parse::<u16>() {
            return Some(48 + i);
        }
    }
    Some(match s.as_str() {
        "CTRL" | "CONTROL" => 17,
        "ALT" => 18,
        "SHIFT" => 16,
        "WIN" | "SUPER" => 91,
        "SPACE" => 32,
        "TAB" => 9,
        "ENTER" | "RETURN" => 13,
        "BACK" | "BACKSPACE" => 8,
        "DELETE" => 46,
        "ESCAPE" => 27,
        "LEFT" => 37,
        "UP" => 38,
        "RIGHT" => 39,
        "DOWN" => 40,
        "HOME" => 36,
        "END" => 35,
        "PAGEUP" | "PRIOR" => 33,
        "PAGEDOWN" | "NEXT" => 34,
        "INSERT" => 45,
        "OEMPLUS" | "=" => 187,
        "OEMMINUS" | "-" => 189,
        "OEMPERIOD" | "." => 190,
        "OEMCOMMA" => 188,
        "OEMQUESTION" | "/" => 191,
        "OEMOPENBRACKETS" | "[" => 219,
        "OEMCLOSEBRACKETS" | "]" => 221,
        "OEM5" | "OEMPIPE" | "\\" => 220,
        _ => return None,
    })
}
pub fn chord(s: &str) -> Option<Vec<u16>> {
    let mut codes = s
        .split([',', '+'])
        .map(|k| vk(k.trim()))
        .collect::<Option<Vec<_>>>()?;
    codes.sort_by_key(|v| !matches!(v, 16 | 17 | 18 | 91));
    Some(codes)
}
pub fn send(binding: &crate::settings::Binding) -> bool {
    let mut inputs = vec![];
    match binding.0 {
        0 => return true,
        7 | 8 => {
            let mut i: INPUT = unsafe { zeroed() };
            i.r#type = INPUT_MOUSE;
            i.Anonymous.mi.dwFlags = MOUSEEVENTF_WHEEL;
            i.Anonymous.mi.mouseData = if binding.0 == 7 {
                120
            } else {
                (-120i32) as u32
            };
            inputs.push(i);
        }
        action => {
            let codes = if action == 9 {
                let Some(keys) = chord(&binding.1) else {
                    return false;
                };
                keys
            } else {
                vec![[0, 175, 174, 173, 179, 177, 176][action]]
            };
            for (code, flags) in codes
                .iter()
                .map(|c| (*c, 0))
                .chain(codes.iter().rev().map(|c| (*c, KEYEVENTF_KEYUP)))
            {
                let mut i: INPUT = unsafe { zeroed() };
                i.r#type = INPUT_KEYBOARD;
                i.Anonymous.ki.wVk = code;
                i.Anonymous.ki.dwFlags = flags;
                inputs.push(i)
            }
        }
    }
    unsafe {
        SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            size_of::<INPUT>() as i32,
        ) == inputs.len() as u32
    }
}

pub enum SystemEvent {
    Pause,
    Exit,
    Mouse(i32, i32, i32, i32),
    Hid(bool),
}
pub fn restore() {
    unsafe {
        let w = FindWindowW(null(), wide(TITLE).as_ptr());
        if !w.is_null() {
            ShowWindow(w, SW_RESTORE);
            SetForegroundWindow(w);
        }
    }
}
pub fn hide() {
    unsafe {
        let w = FindWindowW(null(), wide(TITLE).as_ptr());
        if !w.is_null() {
            ShowWindow(w, SW_HIDE);
        }
    }
}
const TRAY: u32 = WM_APP + 22;
fn matches_knob(handle: HANDLE) -> bool {
    unsafe {
        let mut buf = [0u16; 1024];
        let mut n = 1024;
        let len = GetRawInputDeviceInfoW(handle, RIDI_DEVICENAME, buf.as_mut_ptr().cast(), &mut n);
        len < 1024
            && String::from_utf16_lossy(&buf[..len as usize])
                .to_ascii_lowercase()
                .contains("vid_077d&pid_0410#")
    }
}
fn hid_present() -> bool {
    unsafe {
        let mut list: [RAWINPUTDEVICELIST; 128] = zeroed();
        let mut count = list.len() as u32;
        let len = GetRawInputDeviceList(
            list.as_mut_ptr(),
            &mut count,
            size_of::<RAWINPUTDEVICELIST>() as u32,
        );
        list.iter()
            .take((len as usize).min(128))
            .any(|d| d.dwType == RIM_TYPEMOUSE && matches_knob(d.hDevice))
    }
}
unsafe extern "system" fn handler(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let sender = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Sender<SystemEvent>;
    if !sender.is_null() {
        let tx = &*sender;
        match msg {
            TRAY if l == WM_LBUTTONUP as isize => restore(),
            TRAY if l == WM_RBUTTONUP as isize => {
                let menu = CreatePopupMenu();
                for (i, title) in ["Open PowerMate", "Pause / resume actions", "Exit"]
                    .iter()
                    .enumerate()
                {
                    AppendMenuW(menu, MF_STRING, i + 1, wide(title).as_ptr());
                }
                let mut pt: POINT = zeroed();
                GetCursorPos(&mut pt);
                SetForegroundWindow(hwnd);
                let picked = TrackPopupMenu(
                    menu,
                    TPM_RETURNCMD | TPM_RIGHTBUTTON,
                    pt.x,
                    pt.y,
                    0,
                    hwnd,
                    null(),
                );
                DestroyMenu(menu);
                match picked {
                    1 => restore(),
                    2 => {
                        let _ = tx.send(SystemEvent::Pause);
                    }
                    3 => {
                        let _ = tx.send(SystemEvent::Exit);
                    }
                    _ => (),
                }
            }
            WM_INPUT_DEVICE_CHANGE => {
                let _ = tx.send(SystemEvent::Hid(hid_present()));
            }
            WM_INPUT => {
                let mut raw: RAWINPUT = zeroed();
                let mut n = size_of::<RAWINPUT>() as u32;
                if GetRawInputData(
                    l as _,
                    RID_INPUT,
                    (&mut raw as *mut RAWINPUT).cast(),
                    &mut n,
                    size_of::<RAWINPUTHEADER>() as u32,
                ) != u32::MAX
                    && raw.header.dwType == RIM_TYPEMOUSE
                    && matches_knob(raw.header.hDevice)
                {
                    let m = raw.data.mouse;
                    let buttons = m.Anonymous.Anonymous;
                    let _ = tx.send(SystemEvent::Mouse(
                        buttons.usButtonFlags as i32,
                        m.lLastX,
                        m.lLastY,
                        buttons.usButtonData as i16 as i32,
                    ));
                }
            }
            WM_DESTROY => PostQuitMessage(0),
            _ => (),
        }
    }
    DefWindowProcW(hwnd, msg, w, l)
}
pub struct Tray {
    pub receiver: Receiver<SystemEvent>,
    window: isize,
}
impl Tray {
    pub fn new() -> Self {
        let (tx, receiver) = mpsc::channel();
        let (ready, recv) = mpsc::channel();
        thread::spawn(move || unsafe {
            let class = wide("PowerMateReduxTray");
            let instance = GetModuleHandleW(null());
            let mut wc: WNDCLASSW = zeroed();
            wc.lpfnWndProc = Some(handler);
            wc.hInstance = instance;
            wc.lpszClassName = class.as_ptr();
            RegisterClassW(&wc);
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                null(),
                0,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            let _ = ready.send(hwnd as isize);
            if hwnd.is_null() {
                return;
            }
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, &tx as *const _ as isize);
            let mouse = RAWINPUTDEVICE {
                usUsagePage: 1,
                usUsage: 2,
                dwFlags: RIDEV_INPUTSINK | RIDEV_DEVNOTIFY,
                hwndTarget: hwnd,
            };
            RegisterRawInputDevices(&mouse, 1, size_of::<RAWINPUTDEVICE>() as u32);
            let _ = tx.send(SystemEvent::Hid(hid_present()));
            let mut data: NOTIFYICONDATAW = zeroed();
            data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            data.uID = 1;
            data.hWnd = hwnd;
            data.uCallbackMessage = TRAY;
            data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            let icon = include_bytes!("windows/PowerMate.ico");
            data.hIcon = CreateIconFromResourceEx(
                icon[22..].as_ptr(),
                (icon.len() - 22) as u32,
                1,
                0x30000,
                32,
                32,
                0,
            );
            if data.hIcon.is_null() {
                data.hIcon = LoadIconW(null_mut(), IDI_APPLICATION);
            }
            let tip = wide(TITLE);
            data.szTip[..tip.len()].copy_from_slice(&tip);
            Shell_NotifyIconW(NIM_ADD, &data);
            let mut msg: MSG = zeroed();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            Shell_NotifyIconW(NIM_DELETE, &data);
        });
        Self {
            receiver,
            window: recv.recv().unwrap_or(0),
        }
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        if self.window != 0 {
            unsafe {
                PostMessageW(self.window as HWND, WM_CLOSE, 0, 0);
            }
        }
    }
}
