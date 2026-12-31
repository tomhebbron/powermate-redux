use libloading::Library;
use std::{
    ffi::c_void,
    io,
    mem::size_of,
    ptr::{null, null_mut},
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::Duration,
};
use windows_sys::{
    core::GUID,
    Win32::{Devices::DeviceAndDriverInstallation::*, Foundation::*, Storage::FileSystem::*},
};
use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};

pub enum Update {
    Connected {
        backend: String,
        details: String,
        layout: String,
    },
    Data(Vec<u8>, std::time::Instant),
    Led(i32),
    Problem(String),
    Offline(String),
}

pub struct Transport {
    pub events: Receiver<Update>,
    out: Sender<u64>,
}
impl Transport {
    pub fn new(wake: async_channel::Sender<()>) -> Self {
        let (tx, events) = mpsc::channel();
        let (out, commands) = mpsc::channel();
        thread::spawn(move || loop {
            match Device::connect() {
                Ok(d) => {
                    if tx
                        .send(Update::Connected {
                            backend: d.backend.into(),
                            details: d.info.clone(),
                            layout: d.layout.clone(),
                        })
                        .is_err()
                    {
                        return;
                    }
                    'read: loop {
                        loop {
                            match commands.try_recv() {
                                Ok(0) => break 'read,
                                Ok(setup) => match d.command(setup) {
                                    Ok(()) => {
                                        if setup.to_le_bytes()[2] == 1 {
                                            let _ =
                                                tx.send(Update::Led(setup.to_le_bytes()[4] as i32));
                                        }
                                    }
                                    Err(e) => {
                                        let _ = tx.send(Update::Problem(format!(
                                            "Lighting request failed: {e}"
                                        )));
                                    }
                                },
                                Err(mpsc::TryRecvError::Empty) => break,
                                Err(_) => return,
                            }
                        }
                        match d.read() {
                            Ok(Some(packet)) => {
                                let sent = tx.send(Update::Data(packet, std::time::Instant::now()));
                                let _ = wake.try_send(());
                                if sent.is_err() {
                                    return;
                                }
                            }
                            Ok(None) => (),
                            Err(e) => {
                                let _ = tx.send(Update::Offline(e.to_string()));
                                break;
                            }
                        }
                    }
                }
                Err(e) => {
                    if tx.send(Update::Offline(e.to_string())).is_err() {
                        return;
                    }
                    match commands.recv_timeout(Duration::from_secs(2)) {
                        Err(mpsc::RecvTimeoutError::Disconnected) => return,
                        _ => while commands.try_recv().is_ok() {},
                    }
                }
            }
        });
        Self { events, out }
    }
    pub fn reconnect(&self) {
        let _ = self.out.send(0);
    }
    pub fn light(&self, cmd: i32, value: i32, table: i32) {
        let setup = powermate_core::pm_setup(cmd, value, table);
        if setup != 0 {
            let _ = self.out.send(setup);
        }
    }
}
type Ptr = *mut c_void;
type Init = unsafe extern "system" fn(HANDLE, *mut Ptr) -> i32;
type Free = unsafe extern "system" fn(Ptr) -> i32;
type Descriptor = unsafe extern "system" fn(Ptr, u8, u8, u16, *mut u8, u32, *mut u32) -> i32;
type Policy = unsafe extern "system" fn(Ptr, u8, u32, u32, *const u32) -> i32;
type ReadPipe = unsafe extern "system" fn(Ptr, u8, *mut u8, u32, *mut u32, Ptr) -> i32;
type Control = unsafe extern "system" fn(Ptr, u64, Ptr, u32, *mut u32, Ptr) -> i32;

struct Device {
    file: HANDLE,
    usb: Ptr,
    free: Free,
    read_pipe: ReadPipe,
    control: Control,
    _lib: Library,
    backend: &'static str,
    size: usize,
    info: String,
    layout: String,
}
impl Drop for Device {
    fn drop(&mut self) {
        unsafe {
            if !self.usb.is_null() {
                (self.free)(self.usb);
            }
            CloseHandle(self.file);
        }
    }
}
fn guid(s: &str) -> Option<GUID> {
    let n = u128::from_str_radix(&s.replace(['{', '}', '-'], ""), 16).ok()?;
    Some(GUID::from_u128(n))
}
fn paths(g: &GUID, instance: &str) -> Vec<Vec<u16>> {
    let id = crate::platform::wide(instance);
    let mut len = 0;
    // The list length is in UTF-16 code units and can change on disconnect.
    unsafe {
        if CM_Get_Device_Interface_List_SizeW(&mut len, g, id.as_ptr(), 0) != 0 || len < 2 {
            return vec![];
        }
        let mut list = vec![0; len as usize];
        if CM_Get_Device_Interface_ListW(g, id.as_ptr(), list.as_mut_ptr(), len, 0) != 0 {
            return vec![];
        }
        list.split(|c| *c == 0)
            .filter(|p| !p.is_empty())
            .map(|p| {
                let mut path = p.to_vec();
                path.push(0);
                path
            })
            .collect()
    }
}
impl Device {
    fn connect() -> Result<Self, String> {
        let root = RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey(r"SYSTEM\CurrentControlSet\Enum\USB\VID_077D&PID_0410")
            .map_err(|_| "Connect your PowerMate".to_string())?;
        let mut last = "No direct USB connection".to_string();
        for name in root.enum_keys().flatten() {
            let Ok(dev) = root.open_subkey(&name) else {
                continue;
            };
            let service: String = dev.get_value("Service").unwrap_or_default();
            let k = service.eq_ignore_ascii_case("libusbK");
            if !k && !service.eq_ignore_ascii_case("WinUSB") {
                continue;
            }
            let mut ids: Vec<String> = dev
                .open_subkey("Device Parameters")
                .and_then(|p| p.get_value("DeviceInterfaceGUIDs"))
                .unwrap_or_default();
            ids.push("a5dcbf10-6530-11d2-901f-00c04fb951ed".into());
            for g in ids.iter().filter_map(|s| guid(s)) {
                for path in paths(&g, &format!(r"USB\VID_077D&PID_0410\{name}")) {
                    match Self::open(&path, k) {
                        Ok(d) => return Ok(d),
                        Err(e) => last = e.to_string(),
                    }
                }
            }
        }
        Err(last)
    }
    fn open(path: &[u16], k: bool) -> Result<Self, Box<dyn std::error::Error>> {
        let (backend, dll, prefix) = if k {
            ("libusbK", "libusbK.dll", "UsbK_")
        } else {
            ("WinUSB", "winusb.dll", "WinUsb_")
        };
        // Both drivers implement the same synchronous, x64 WinUSB-style ABI.
        // Retain the system library until all transfers and handle cleanup have completed.
        unsafe {
            let lib = Library::from(libloading::os::windows::Library::load_with_flags(
                dll, 0x800,
            )?);
            macro_rules! proc {
                ($name:literal,$ty:ty) => {
                    *lib.get::<$ty>(format!("{prefix}{}", $name).as_bytes())?
                };
            }
            let init = proc!("Initialize", Init);
            let free = proc!("Free", Free);
            let descriptor = proc!("GetDescriptor", Descriptor);
            let policy = proc!("SetPipePolicy", Policy);
            let read_pipe = proc!("ReadPipe", ReadPipe);
            let control = proc!("ControlTransfer", Control);
            let file = CreateFileW(
                path.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null(),
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                null_mut(),
            );
            if file == INVALID_HANDLE_VALUE {
                return Err(io::Error::last_os_error().into());
            }
            let mut d = Self {
                file,
                usb: null_mut(),
                free,
                read_pipe,
                control,
                _lib: lib,
                backend,
                size: 0,
                info: String::new(),
                layout: String::new(),
            };
            if init(file, &mut d.usb) == 0 {
                return Err(io::Error::last_os_error().into());
            }
            let mut desc = [0; 18];
            let mut n = 0;
            if descriptor(d.usb, 1, 0, 0, desc.as_mut_ptr(), 18, &mut n) == 0
                || n != 18
                || desc[8..12] != [0x7d, 7, 0x10, 4]
            {
                return Err("Device identification failed".into());
            }
            let mut cfg = [0u8; 512];
            if descriptor(d.usb, 2, 0, 0, cfg.as_mut_ptr(), 512, &mut n) == 0 || n > 512 {
                return Err("Cannot read USB layout".into());
            }
            let mut i = 0;
            while i + 2 <= n as usize {
                let l = cfg[i] as usize;
                if l < 2 || i + l > n as usize {
                    break;
                }
                if l >= 7 && cfg[i + 1] == 5 && cfg[i + 2] == 129 && cfg[i + 3] & 3 == 3 {
                    d.size = u16::from_le_bytes([cfg[i + 4], cfg[i + 5]]) as usize;
                }
                i += l;
            }
            if !(3..=64).contains(&d.size) {
                return Err("Expected interrupt endpoint 81".into());
            }
            let timeout = 40u32;
            if policy(d.usb, 129, 3, size_of::<u32>() as u32, &timeout) == 0 {
                return Err(io::Error::last_os_error().into());
            }
            d.info=format!("USB 077D:0410     /     Release {:02X}.{:02X}     /     {}     /     IN 0x81 · {} bytes",desc[13],desc[12],backend,d.size);
            d.layout = cfg[..n as usize]
                .chunks(16)
                .map(|chunk| {
                    chunk
                        .iter()
                        .map(|b| format!("{b:02X}"))
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .collect::<Vec<_>>()
                .join("\n");
            Ok(d)
        }
    }
    fn read(&self) -> io::Result<Option<Vec<u8>>> {
        let mut bytes = [0; 64];
        let mut n = 0;
        let start = std::time::Instant::now();
        if unsafe {
            (self.read_pipe)(
                self.usb,
                129,
                bytes.as_mut_ptr(),
                self.size as u32,
                &mut n,
                null_mut(),
            )
        } == 0
        {
            let e = io::Error::last_os_error();
            if matches!(e.raw_os_error(), Some(121 | 995 | 1460))
                && start.elapsed() >= Duration::from_millis(20)
            {
                return Ok(None);
            }
            return Err(e);
        }
        Ok((3..=64).contains(&n).then(|| bytes[..n as usize].to_vec()))
    }
    fn command(&self, packet: u64) -> io::Result<()> {
        let mut n = 0;
        if unsafe { (self.control)(self.usb, packet, null_mut(), 0, &mut n, null_mut()) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}
