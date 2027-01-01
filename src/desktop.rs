use crate::{
    platform::{self, Meter, SystemEvent, Tray},
    settings::*,
    usb::{Transport, Update},
};
use gpui::{App, Context, FocusHandle, KeyDownEvent, Window};
use powermate_core::*;
use std::{
    collections::VecDeque,
    fs,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Dial,
    Profiles,
    Light,
    Monitor,
    Hardware,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Popup {
    None,
    Apps,
    Actions(usize),
    Capture(usize),
    Remove,
}
pub struct Desktop {
    pub pending_input: Option<Instant>,
    pub render_delay: Option<Duration>,
    pub breathe_at: Instant,
    pub cfg: Settings,
    pub page: Page,
    pub popup: Popup,
    pub focus: FocusHandle,
    pub editing: String,
    pub active: String,
    pub apps: Vec<String>,
    pub notice: String,
    pub start: bool,
    pub volume: i32,
    pub muted: bool,
    pub backend: String,
    pub info: String,
    pub layout: String,
    pub hid: bool,
    pub led: Option<i32>,
    pub steady: i32,
    pub speed: i32,
    pub table: i32,
    pub asleep: bool,
    pub left: i32,
    pub right: i32,
    pub follow: bool,
    pub pattern: Option<i32>,
    pub awake: bool,
    pub total: i64,
    pub count: u64,
    pub state: State,
    pub last_action: Option<usize>,
    pub last_at: Instant,
    pub rows: VecDeque<String>,
    pub frozen: Option<Vec<String>>,
    pub test: bool,
    pub usb: Transport,
    tray: Tray,
    meter: Meter,
    epoch: Instant,
    last_poll: Instant,
    last_output: Option<(i32, bool)>,
    last_pattern: Instant,
    save_ok: bool,
    auto: bool,
}
impl Desktop {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let test = std::env::args().any(|s| s == "--test");
        let (mut cfg, save_ok, notice) = match Settings::load() {
            Ok(c) => (c, true, String::new()),
            Err(e) => (Settings::default(), false, e.to_string()),
        };
        if test || !save_ok {
            cfg.enabled = false
        }
        let now = Instant::now();
        let (wake, ready) = async_channel::bounded(1);
        cx.spawn(async move |this, cx| {
            while ready.recv().await.is_ok() {
                if this.update(cx, |app, cx| app.tick(cx, false)).is_err() {
                    break;
                }
            }
        })
        .detach();
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(25))
                .await;
            if this.update(cx, |app, cx| app.tick(cx, true)).is_err() {
                break;
            }
        })
        .detach();
        Self {
            breathe_at: now,
            cfg,
            page: Page::Dial,
            popup: Popup::None,
            focus: cx.focus_handle(),
            editing: DEFAULT.into(),
            active: DEFAULT.into(),
            apps: vec![],
            notice,
            start: platform::startup(),
            volume: -1,
            muted: false,
            backend: String::new(),
            info: "Checking USB connection…".into(),
            layout: String::new(),
            hid: false,
            led: None,
            steady: 128,
            speed: 0,
            table: 0,
            asleep: false,
            left: 32,
            right: 255,
            follow: false,
            pattern: None,
            awake: false,
            total: 0,
            count: 0,
            pending_input: None,
            render_delay: None,
            state: State::default(),
            last_action: None,
            last_at: now,
            rows: VecDeque::new(),
            frozen: None,
            test,
            usb: Transport::new(wake),
            tray: Tray::new(),
            meter: Meter::new(),
            epoch: now,
            last_poll: now - Duration::from_secs(1),
            last_output: None,
            last_pattern: now,
            save_ok,
            auto: true,
        }
    }
    pub fn save(&mut self) {
        if self.test || !self.save_ok {
            return;
        }
        if let Err(e) = self.cfg.save() {
            self.notice = e.to_string()
        }
    }
    pub fn page(&mut self, p: Page) {
        self.popup = Popup::None;
        if p == Page::Profiles && self.page != Page::Profiles {
            self.editing = self.active.clone()
        }
        self.page = p;
        if matches!(p, Page::Dial | Page::Profiles) && self.cfg.mode != 3 {
            self.resume()
        }
    }
    pub fn resume(&mut self) {
        self.awake = false;
        self.pattern = None;
        self.follow = false;
        self.auto = true;
        self.last_output = None;
        self.sync()
    }
    pub fn sync(&mut self) {
        if !self.auto
            || self.test
            || !matches!(self.backend.as_str(), "libusbK" | "Redux KMDF")
            || self.cfg.mode == 3
        {
            return;
        }
        let pulse = self.cfg.mode == 0 && self.muted && self.cfg.pulse;
        let level = match self.cfg.mode {
            0 if self.volume < 0 => return,
            0 if pulse => 255,
            0 if self.muted => 0,
            0 => pm_brightness(self.volume),
            1 => 128,
            2 => 0,
            4 => 255,
            _ => return,
        };
        if self.last_output == Some((level, pulse)) {
            return;
        }
        self.last_output = Some((level, pulse));
        self.usb.light(3, 0, 0);
        self.usb.light(1, level, 0);
        if pulse {
            self.usb.light(4, pm_rate(0), 0);
            self.usb.light(3, 1, 0);
        }
    }
    pub fn manual(&mut self) {
        self.auto = false;
        self.pattern = None;
        self.follow = false;
        self.awake = false;
        self.last_output = None;
        self.usb.light(3, 0, 0)
    }
    pub fn set(&mut self, amount: i32) {
        self.manual();
        self.steady = amount.clamp(0, 255);
        self.usb.light(1, self.steady, 0);
    }
    pub fn animate(&mut self, i: i32) {
        self.manual();
        self.pattern = Some(i);
        self.last_pattern = Instant::now();
    }
    pub fn hardware_pulse(&mut self) {
        self.manual();
        self.awake = true;
        self.usb.light(2, self.asleep as i32, 0);
        self.usb.light(1, self.steady, 0);
        self.usb.light(4, pm_rate(self.speed), self.table);
        self.usb.light(3, 1, 0);
    }
    fn input(&mut self, e: Event, payload: String) {
        self.state = e.state;
        self.total += e.delta as i64;
        self.count += 1;
        if self.follow && e.delta != 0 {
            self.usb
                .light(1, if e.delta < 0 { self.left } else { self.right }, 0)
        }
        let kind = ["Motion", "Down", "Turn", "Drag", "Up", "Click", "Hold"][e.kind as usize];
        let line = format!(
            "{}\t{}\t{}\t{}\t{}",
            self.epoch.elapsed().as_millis(),
            kind,
            e.delta,
            self.total,
            payload
        );
        if self.rows.len() == 2000 {
            self.rows.pop_front();
        }
        self.rows.push_back(line);
        if e.action >= 0 {
            let n = e.action as usize;
            self.last_action = Some(n);
            self.last_at = Instant::now();
            if self.cfg.enabled && !matches!(self.popup, Popup::Capture(_)) {
                let app = platform::foreground();
                let key = self.cfg.profile(&app);
                if !platform::send(&self.cfg.profiles[key][n]) {
                    self.notice = "Shortcut blocked or key unsupported".into()
                }
            }
        }
    }
    pub fn export(&mut self) {
        let dir = std::env::var_os("USERPROFILE")
            .map(std::path::PathBuf::from)
            .unwrap_or_default();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let path = dir.join(format!("PowerMate-{now}.tsv"));
        let text = format!(
            "Elapsed ms\tEvent\tDelta\tPosition\tPacket\n{}",
            self.rows.iter().cloned().collect::<Vec<_>>().join("\n")
        );
        self.notice = match fs::write(&path, text) {
            Ok(_) => format!("Saved {}", path.display()),
            Err(e) => e.to_string(),
        }
    }
    fn tick(&mut self, cx: &mut Context<Self>, periodic: bool) {
        let mut redraw = false;
        while let Ok(event) = self.tray.receiver.try_recv() {
            redraw = true;
            match event {
                SystemEvent::Pause => {
                    self.cfg.enabled = !self.cfg.enabled;
                    self.save()
                }
                SystemEvent::Exit => {
                    cx.quit();
                    return;
                }
                SystemEvent::Hid(present) => self.hid = present,
                SystemEvent::Mouse(f, x, y, w) if self.backend.is_empty() => {
                    self.hid = true;
                    let wheel = if f & 3072 != 0 { w / 120 } else { 0 };
                    let d = match self.cfg.axis {
                        1 => x,
                        2 => y,
                        3 => wheel,
                        _ if x != 0 => x,
                        _ if y != 0 => y,
                        _ => wheel,
                    };
                    let event = pm_input(
                        self.state,
                        f,
                        d,
                        self.cfg.reverse as i32,
                        self.epoch.elapsed().as_millis() as u64,
                    );
                    self.input(event, format!("HID {f:04X} X{x} Y{y} W{w}"))
                }
                _ => (),
            }
        }
        while let Ok(event) = self.usb.events.try_recv() {
            redraw = true;
            match event {
                Update::Connected {
                    backend,
                    details,
                    layout,
                } => {
                    self.backend = backend;
                    self.info = details;
                    self.layout = layout;
                    self.state = State::default();
                    self.last_output = None;
                    self.sync()
                }
                Update::Offline(error) => {
                    if !self.backend.is_empty() {
                        self.state = State::default();
                        self.pattern = None;
                        self.follow = false;
                        self.auto = true;
                    }
                    self.backend.clear();
                    self.led = None;
                    self.info = error;
                    self.layout.clear()
                }
                Update::Problem(e) => {
                    self.notice = e;
                    self.pattern = None;
                    self.follow = false
                }
                Update::Led(n) => self.led = Some(n),
                Update::Data(packet, received) => {
                    self.pending_input.get_or_insert(received);
                    let e = pm_usb(
                        self.state,
                        packet[0],
                        packet[1],
                        self.cfg.reverse as i32,
                        self.epoch.elapsed().as_millis() as u64,
                    );
                    self.input(
                        e,
                        packet
                            .iter()
                            .map(|b| format!("{b:02X}"))
                            .collect::<Vec<_>>()
                            .join(" "),
                    )
                }
            }
        }
        if let Some(id) = self.pattern.filter(|_| periodic) {
            let value = pm_pattern(id, self.last_pattern.elapsed().as_millis() as u64);
            if self.led != Some(value) {
                self.usb.light(1, value, 0)
            }
        }
        if periodic && self.last_poll.elapsed() >= Duration::from_millis(75) {
            self.last_poll = Instant::now();
            let (vol, m) = self.meter.read().unwrap_or((-1, false));
            let name = platform::foreground();
            let active = self.cfg.profile(&name).to_owned();
            redraw |= self.volume != vol || self.muted != m || self.active != active;
            self.volume = vol;
            self.muted = m;
            self.active = active;
            if self.last_action.is_some() && self.last_at.elapsed() > Duration::from_millis(700) {
                self.last_action = None;
                redraw = true
            }
            self.sync()
        }
        if redraw || self.awake || (self.muted && self.cfg.pulse) {
            cx.notify()
        }
    }
    pub fn bind(&mut self, index: usize, action: usize, key: String) {
        self.cfg.profiles.get_mut(&self.editing).unwrap()[index] = Binding(action, key);
        self.popup = Popup::None;
        self.save()
    }
    pub fn key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let k = &event.keystroke;
        if k.key == "escape" {
            self.popup = Popup::None;
            cx.notify();
            return;
        }
        if let Popup::Capture(i) = self.popup {
            let mut parts = vec![];
            if k.modifiers.control {
                parts.push("Ctrl")
            }
            if k.modifiers.alt {
                parts.push("Alt")
            }
            if k.modifiers.shift {
                parts.push("Shift")
            }
            if k.modifiers.platform {
                parts.push("Win")
            }
            let key = k.key.to_ascii_uppercase();
            parts.push(if key == "," { "Oemcomma" } else { &key });
            let combo = parts.join("+");
            if platform::chord(&combo).is_some() {
                self.notice.clear();
                self.bind(i, 9, combo)
            } else {
                self.notice = "Try a letter, number, function key or arrow".into()
            }
            cx.stop_propagation();
            cx.notify()
        }
    }
}
