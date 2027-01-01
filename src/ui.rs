use crate::{
    desktop::{Desktop, Page, Popup},
    platform,
    settings::*,
};
use gpui::{prelude::*, *};
use std::{sync::Arc, time::Instant};
const INK: u32 = 0x182335;
const SUB: u32 = 0x53657c;
const BLUE: u32 = 0x175fcb;
const LINE: u32 = 0xdde3ec;
const STAGE: u32 = 0x0c1220;
fn row() -> Div {
    div().flex().flex_row().items_center().gap_2()
}
fn col() -> Div {
    div().flex().flex_col().gap_3()
}
fn card() -> Div {
    col()
        .bg(paint(0xfffffe))
        .border_1()
        .border_color(paint(LINE))
        .rounded_xl()
        .p_5()
}
fn label(s: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(13.))
        .text_color(paint(SUB))
        .child(s.into())
}
fn title(s: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(20.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(s.into())
}
fn btn(
    id: usize,
    text: impl Into<SharedString>,
    on: bool,
    cx: &mut Context<Desktop>,
    f: impl Fn(&mut Desktop) + 'static,
) -> Stateful<Div> {
    div()
        .id(("button", id))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .h(px(34.))
        .px_3()
        .rounded_md()
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .bg(paint(if on { BLUE } else { 0xeef2f8 }))
        .text_color(paint(if on { 0xffffff } else { INK }))
        .hover(move |d| d.bg(paint(if on { 0x124fa9 } else { 0xdbe6f7 })))
        .child(text.into())
        .on_click(cx.listener(move |this, _, _, cx| {
            f(this);
            cx.notify()
        }))
}
fn chip(
    id: usize,
    text: &str,
    enabled: bool,
    cx: &mut Context<Desktop>,
    action: impl Fn(&mut Desktop) + 'static,
) -> Stateful<Div> {
    btn(
        id,
        format!("{}   {}", if enabled { "●" } else { "○" }, text),
        enabled,
        cx,
        action,
    )
}
fn dial_layers(day: bool) -> [Arc<RenderImage>; 2] {
    let mut lit = image::load_from_memory(if day {
        include_bytes!("day.png")
    } else {
        include_bytes!("powermate.png")
    })
    .expect("embedded dial")
    .into_rgba8();
    // GPUI expects BGRA. Separate saturated LED spill from neutral metal once.
    for p in lit.pixels_mut() {
        p.0.swap(0, 2);
    }
    let mut dim = lit.clone();
    for p in dim.pixels_mut() {
        let [b, g, r, _] = p.0;
        let mix = ((b as f32 - r as f32 - 17.) / 45.).clamp(0., 1.);
        let base = if day {
            r as f32 * 0.84 + g as f32 * 0.08 + 12.
        } else {
            10. + r as f32 * 0.42 + g as f32 * 0.16
        };
        for (c, off) in p.0.iter_mut().zip([base + 15., base + 6., base]) {
            *c = (*c as f32 * (1. - mix) + off * mix) as u8;
        }
    }
    [dim, lit].map(|im| Arc::new(RenderImage::new(vec![image::Frame::new(im)])))
}
thread_local! {
static LAYERS:[[Arc<RenderImage>;2];2]=[dial_layers(true),dial_layers(false)];
static DARK: std::cell::Cell<bool>=const {std::cell::Cell::new(false)};
}
fn paint(color: u32) -> Rgba {
    let c = if DARK.get() {
        match color {
            INK => 0xeaf1fc,
            SUB => 0xadc0d6,
            LINE => 0x303e51,
            0xfffffe => 0x182231,
            0xf2f5fa => 0x101724,
            0xeef2f8 => 0x253349,
            0xdbe6f7 => 0x374c69,
            0x067761 => 0x61e7bf,
            BLUE => 0x2064c9,
            other => other,
        }
    } else {
        match color {
            STAGE => 0xeff3f8,
            0xfffffe => 0xffffff,
            0x8edfff | 0x56d6ff => 0x006cc4,
            0xa5b6cc | 0xc2d0df => SUB,
            0x354158 => 0xd4dfed,
            0xffb768 => 0xad5507,
            0xc2e3f5 => INK,
            other => other,
        }
    };
    gpui::rgb(c)
}
impl Desktop {
    fn edit(&mut self, index: usize) {
        if self.page == Page::Dial {
            self.editing = self.active.clone()
        }
        self.popup = Popup::Actions(index)
    }
    fn device(&self, cx: &mut Context<Self>) -> Div {
        let (dim, lit) = LAYERS.with(|layers| {
            let l = &layers[DARK.get() as usize];
            (l[0].clone(), l[1].clone())
        });
        let pulse = self.awake || (self.cfg.mode == 0 && self.cfg.pulse && self.muted);
        let power = self.led.unwrap_or(0) as f32 / 255.;
        let glow = if pulse {
            power * (0.55 + 0.45 * (self.breathe_at.elapsed().as_secs_f32() * 2.1).cos())
        } else {
            power
        };
        let angle = self.total as f32 * std::f32::consts::TAU / 94.;
        let pressed = self.state.pressed != 0;
        let mut knob = div()
            .relative()
            .w(px(480.))
            .h(px(384.))
            .flex_none()
            .child(img(dim).absolute().top_0().left_0().size_full())
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .opacity(glow)
                    .child(img(lit).size_full()),
            )
            .child(
                div()
                    .absolute()
                    .left(px(236. + 103. * angle.sin()))
                    .top(px(76. - 46. * angle.cos()))
                    .size(px(8.))
                    .rounded_full()
                    .bg(paint(0x41516a)),
            );
        // Pins and cards share their gesture index. The image stays centred as the window grows.
        for (i, y, len) in [
            (1, 80., 146.),
            (0, 80., 146.),
            (2, 168., 193.),
            (3, 168., 193.),
            (5, 256., 126.),
            (4, 256., 126.),
        ] {
            let left = matches!(i, 1 | 2 | 5);
            let x = if left { len } else { 480. - len };
            let active = self.last_action == Some(i) || (pressed && i == 2);
            let tint = if active { BLUE } else { SUB };
            knob = knob
                .child(
                    div()
                        .absolute()
                        .top(px(y))
                        .left(px(if left { 0. } else { x }))
                        .w(px(len))
                        .h(px(1.))
                        .bg(paint(tint))
                        .opacity(0.65),
                )
                .child(
                    div()
                        .id(("pin", i))
                        .absolute()
                        .top(px(y - 12.))
                        .left(px(x - 12.))
                        .size(px(24.))
                        .rounded_full()
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .hover(|d| d.bg(rgba(0x47b9ff80)))
                        .child(
                            div()
                                .size(px(if active { 16. } else { 11. }))
                                .rounded_full()
                                .border_1()
                                .border_color(rgb(0xffffff))
                                .bg(paint(if active { BLUE } else { 0x344259 })),
                        )
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.edit(i);
                            cx.notify()
                        })),
                );
        }
        knob.child(
            div()
                .id("ring")
                .absolute()
                .left(px(142.))
                .top(px(290.))
                .w(px(196.))
                .h(px(45.))
                .cursor_pointer()
                .on_click(cx.listener(|s, _, _, cx| {
                    s.page(Page::Light);
                    cx.notify()
                })),
        )
    }
    fn assignments(&self, ids: [usize; 3], cx: &mut Context<Self>) -> Div {
        let mut stack = col().gap_3().pt(px(42.)).w(px(210.)).flex_none();
        for i in ids {
            let action = &self.cfg.profiles[&self.active][i];
            let active = self.last_action == Some(i) || (i == 2 && self.state.pressed != 0);
            let name = if action.0 == 0 {
                "Assign action".to_owned()
            } else {
                action.title()
            };
            stack = stack.child(
                col()
                    .id(("assignment", i))
                    .gap_0()
                    .h(px(76.))
                    .justify_center()
                    .px_4()
                    .rounded_lg()
                    .border_1()
                    .border_color(paint(if active { BLUE } else { LINE }))
                    .bg(paint(if active { BLUE } else { 0xfffffe }))
                    .cursor_pointer()
                    .hover(move |d| d.border_color(paint(BLUE)))
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(paint(if active { 0xffffff } else { SUB }))
                            .child(GESTURES[i]),
                    )
                    .child(
                        row()
                            .justify_between()
                            .text_color(paint(if active {
                                0xffffff
                            } else if action.0 == 0 {
                                SUB
                            } else {
                                INK
                            }))
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(name),
                            )
                            .child("›"),
                    )
                    .on_click(cx.listener(move |s, _, _, cx| {
                        s.edit(i);
                        cx.notify()
                    })),
            );
        }
        stack
    }
    fn bindings(&self, cx: &mut Context<Self>) -> Div {
        let name = if self.page == Page::Profiles {
            &self.editing
        } else {
            &self.active
        };
        let map = &self.cfg.profiles[name];
        let mut panel = card().flex_1().gap_2().child(
            row()
                .justify_between()
                .child(title("Dial controls"))
                .child(label(if name == DEFAULT {
                    "Default".to_owned()
                } else {
                    name.clone()
                })),
        );
        for (i, b) in map.iter().enumerate() {
            panel = panel.child(
                row()
                    .h(px(47.))
                    .justify_between()
                    .border_b_1()
                    .border_color(paint(LINE))
                    .child(GESTURES[i])
                    .child(btn(
                        100 + i,
                        b.title(),
                        self.last_action == Some(i),
                        cx,
                        move |s| s.edit(i),
                    )),
            );
        }
        panel.child(
            row()
                .mt_2()
                .child(chip(110, "Reverse direction", self.cfg.reverse, cx, |s| {
                    s.cfg.reverse = !s.cfg.reverse;
                    s.save()
                })),
        )
    }
    fn dial(&self, cx: &mut Context<Self>) -> Div {
        let volume = if self.muted {
            "Muted".into()
        } else if self.volume < 0 {
            "Unavailable".into()
        } else {
            format!("{}%", self.volume)
        };
        let light = self
            .led
            .map(|v| format!("{} / 255", v))
            .unwrap_or_else(|| "—".into());
        col()
            .items_center()
            .gap_0()
            .child(
                row()
                    .w(px(900.))
                    .justify_between()
                    .child(row().child(label("Profile")).child(btn(
                        115,
                        self.active.clone(),
                        false,
                        cx,
                        |s| s.page(Page::Profiles),
                    )))
                    .child(chip(110, "Reverse direction", self.cfg.reverse, cx, |s| {
                        s.cfg.reverse = !s.cfg.reverse;
                        s.save()
                    })),
            )
            .child(
                row()
                    .gap_0()
                    .items_start()
                    .child(self.assignments([1, 2, 5], cx))
                    .child(self.device(cx))
                    .child(self.assignments([0, 3, 4], cx)),
            )
            .child(
                row()
                    .w(px(900.))
                    .justify_between()
                    .border_t_1()
                    .border_color(paint(LINE))
                    .pt_4()
                    .child(
                        row().child(label("System volume")).child(volume).child(
                            div()
                                .w(px(124.))
                                .h(px(5.))
                                .rounded_full()
                                .bg(paint(LINE))
                                .child(
                                    div()
                                        .rounded_full()
                                        .h_full()
                                        .w(px(self.volume.max(0) as f32 * 1.24))
                                        .bg(paint(BLUE)),
                                ),
                        ),
                    )
                    .child(label("Select a gesture to change its action"))
                    .child(btn(
                        116,
                        format!("Ring light    {light}    ›"),
                        false,
                        cx,
                        |s| s.page(Page::Light),
                    )),
            )
    }
    fn profiles(&self, cx: &mut Context<Self>) -> Div {
        let mut list = card()
            .w(px(310.))
            .child(title("Application profiles"))
            .child(label("Switches with the app in front."));
        let mut names: Vec<_> = self.cfg.profiles.keys().cloned().collect();
        names.sort_by_key(|n| n != DEFAULT);
        for (i, n) in names.into_iter().enumerate() {
            list = list.child(btn(2000 + i, n.clone(), self.editing == n, cx, move |s| {
                s.editing = n.clone()
            }));
        }
        list = list.child(btn(119, "+  Add running app", false, cx, |s| {
            s.apps = platform::running();
            s.popup = Popup::Apps
        }));
        if self.editing != DEFAULT {
            list = list.child(btn(120, "Remove profile", false, cx, |s| {
                s.popup = Popup::Remove
            }));
        }
        row()
            .items_start()
            .gap_4()
            .child(list)
            .child(self.bindings(cx))
    }
    fn lighting(&self, cx: &mut Context<Self>) -> Div {
        let mut modes = row().flex_wrap();
        for i in [0, 4, 1, 2, 3] {
            modes = modes.child(btn(140 + i, MODES[i], self.cfg.mode == i, cx, move |s| {
                s.cfg.mode = i;
                s.resume();
                s.save()
            }))
        }
        let top = card().child(title("Ring light")).child(modes).child(
            row()
                .child(chip(150, "Pulse when muted", self.cfg.pulse, cx, |s| {
                    s.cfg.pulse = !s.cfg.pulse;
                    s.save();
                    s.sync()
                }))
                .child(label("Used with Follow volume")),
        );
        if !matches!(self.backend.as_str(), "libusbK" | "Redux KMDF") {
            return col()
                .child(top)
                .child(card().child("Connect the PowerMate with libusbK for lighting control."));
        }
        let mut presets = row().flex_wrap();
        for (i, text) in ["Breathe", "Heartbeat", "Steps", "Blink"]
            .iter()
            .enumerate()
        {
            presets = presets.child(btn(
                161 + i,
                *text,
                self.pattern == Some(i as i32),
                cx,
                move |s| s.animate(i as i32),
            ))
        }
        let steady = card()
            .gap_2()
            .p_3()
            .flex_1()
            .child(title("Brightness & patterns"))
            .child(label("Use Manual to keep a pattern when you leave."))
            .child(self.stepper(180, "Steady", self.steady, 0, cx))
            .child(
                row()
                    .child(btn(151, "Stop / Off", false, cx, |s| {
                        s.set(0);
                        s.asleep = false;
                        s.usb.light(2, 0, 0)
                    }))
                    .child(btn(152, "Half", false, cx, |s| s.set(128)))
                    .child(btn(153, "Full", false, cx, |s| s.set(255))),
            )
            .child(presets)
            .child(label("Both LEDs share a brightness command."))
            .child(self.stepper(190, "Left", self.left, 1, cx))
            .child(self.stepper(200, "Right", self.right, 2, cx))
            .child(chip(170, "Follow turns", self.follow, cx, |s| {
                let next = !s.follow;
                s.manual();
                s.follow = next;
            }));
        let mut waves = row();
        for i in 0..3 {
            waves = waves.child(btn(
                221 + i,
                format!("Wave {}", i + 1),
                self.table == i as i32,
                cx,
                move |s| s.table = i as i32,
            ));
        }
        let pulse = card()
            .gap_2()
            .p_3()
            .flex_1()
            .child(title("Hardware pulse"))
            .child(label("Zero is normal. Negative slows the pulse."))
            .child(self.stepper(210, "Rate", self.speed, 3, cx))
            .child(waves)
            .child(chip(
                174,
                "Pulse during USB suspend",
                self.asleep,
                cx,
                |s| {
                    s.asleep = !s.asleep;
                    s.usb.light(2, s.asleep as i32, 0)
                },
            ))
            .child(btn(175, "Apply hardware pulse", self.awake, cx, |s| {
                s.hardware_pulse()
            }))
            .child(btn(176, "Return to steady", false, cx, |s| s.set(s.steady)))
            .child(label(format!(
                "Last level sent    {} / 255",
                self.led.unwrap_or_default()
            )));
        col()
            .child(top)
            .child(row().gap_4().items_start().child(steady).child(pulse))
    }
    fn stepper(
        &self,
        id: usize,
        text: &'static str,
        value: i32,
        field: usize,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut r = row().child(div().w(px(58.)).child(text));
        for (i, delta) in [-16, -1, 0, 1, 16].into_iter().enumerate() {
            let caption = if delta == 0 {
                format!("{value}")
            } else {
                format!("{delta:+}")
            };
            r = r.child(btn(id + i, caption, delta == 0, cx, move |s| {
                let v = (value + delta).clamp(if field == 3 { -255 } else { 0 }, 255);
                match field {
                    0 => s.set(v),
                    1 => {
                        s.left = v;
                        if delta == 0 {
                            s.set(v)
                        }
                    }
                    2 => {
                        s.right = v;
                        if delta == 0 {
                            s.set(v)
                        }
                    }
                    _ => s.speed = if delta == 0 { 0 } else { v },
                }
            }));
        }
        r
    }
    fn toolbox(&self, cx: &mut Context<Self>) -> Div {
        let tabs = row()
            .child(btn(
                301,
                "Event monitor",
                self.page == Page::Monitor,
                cx,
                |s| s.page(Page::Monitor),
            ))
            .child(btn(
                302,
                "USB & firmware",
                self.page == Page::Hardware,
                cx,
                |s| s.page(Page::Hardware),
            ));
        if self.page == Page::Hardware {
            let mut panel = card()
                .child(title("Device descriptors"))
                .child(self.info.clone())
                .child(label(
                    "Release is the USB device revision. It does not identify a firmware image.",
                ))
                .child(div().font_family("Consolas").child(self.layout.clone()))
                .child(btn(308, "Reconnect", false, cx, |s| s.usb.reconnect()));
            if self.hid {
                panel = panel.child(btn(
                    309,
                    format!("HID axis   {}", ["Auto", "X", "Y", "Wheel"][self.cfg.axis]),
                    false,
                    cx,
                    |s| {
                        s.cfg.axis = (s.cfg.axis + 1) % 4;
                        s.save()
                    },
                ));
            }
            return col().child(tabs).child(panel);
        }
        let frozen = self.frozen.is_some();
        let rows = self
            .frozen
            .clone()
            .unwrap_or_else(|| self.rows.iter().rev().take(80).cloned().collect());
        let mut log = col()
            .bg(paint(STAGE))
            .rounded_lg()
            .text_color(paint(0xc2e3f5))
            .font_family("Consolas")
            .text_size(px(13.))
            .p_4()
            .gap_1()
            .child("ELAPSED MS    EVENT        DELTA    POSITION     PACKET");
        if rows.is_empty() {
            log = log.child("Turn or press the dial to see events here.");
        }
        for line in rows {
            let f: Vec<_> = line.split('\t').collect();
            log = log.child(format!(
                "{:<14}{:<13}{:<9}{:<13}{}",
                f[0], f[1], f[2], f[3], f[4]
            ))
        }
        col()
            .child(tabs)
            .child(
                row()
                    .justify_between()
                    .child(title(format!(
                        "{} events   ·   {} counts",
                        self.count, self.total
                    )))
                    .child(
                        row()
                            .child(btn(
                                303,
                                if frozen { "Resume" } else { "Freeze" },
                                false,
                                cx,
                                |s| {
                                    s.frozen = if s.frozen.is_some() {
                                        None
                                    } else {
                                        Some(s.rows.iter().rev().take(80).cloned().collect())
                                    }
                                },
                            ))
                            .child(btn(304, "Clear", false, cx, |s| {
                                s.rows.clear();
                                s.count = 0;
                                s.total = 0;
                                s.frozen = None
                            }))
                            .child(btn(305, "Export TSV", false, cx, |s| s.export())),
                    ),
            )
            .child(div().text_sm().child(match self.render_delay {
                Some(delay) => format!(
                    "USB to render start   {:.1} ms",
                    delay.as_secs_f64() * 1000.0
                ),
                None => "USB to render start   —".to_string(),
            }))
            .child(log)
    }
    fn picker(&self, cx: &mut Context<Self>) -> Div {
        let mut c = card().child(
            row()
                .justify_between()
                .child(title(self.editing.clone()))
                .child(btn(310, "Close", false, cx, |s| s.popup = Popup::None)),
        );
        match self.popup {
            Popup::Apps => {
                c = c.child(label(
                    "Choose a running application. Its profile starts with the default controls.",
                ));
                for (i, name) in self.apps.iter().cloned().enumerate() {
                    c = c.child(btn(500 + i, name.clone(), false, cx, move |s| {
                        s.cfg.add(&name);
                        s.editing = s.cfg.profile(&name).to_owned();
                        s.popup = Popup::None;
                        s.save()
                    }))
                }
            }
            Popup::Actions(g) => {
                c = c.child(title(GESTURES[g]));
                let mut group = row().flex_wrap();
                for (i, name) in ACTIONS.iter().enumerate() {
                    group = group.child(btn(
                        320 + i,
                        *name,
                        self.cfg.profiles[&self.editing][g].0 == i,
                        cx,
                        move |s| {
                            if i == 9 {
                                s.popup = Popup::Capture(g)
                            } else {
                                s.bind(g, i, String::new())
                            }
                        },
                    ));
                }
                c = c.child(group)
            }
            Popup::Capture(_) => c = c.child("Press a shortcut now. Escape cancels."),
            Popup::Remove => {
                c = c
                    .child("Use the default controls for this app again?")
                    .child(btn(335, "Remove this profile", true, cx, |s| {
                        s.cfg.profiles.remove(&s.editing);
                        s.active = DEFAULT.into();
                        s.editing = DEFAULT.into();
                        s.popup = Popup::None;
                        s.save()
                    }))
            }
            _ => (),
        }
        c
    }
}
impl Render for Desktop {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(received) = self.pending_input.take() {
            self.render_delay = Some(received.elapsed());
        }
        DARK.set(match self.cfg.theme {
            1 => false,
            2 => true,
            _ => matches!(
                window.appearance(),
                WindowAppearance::Dark | WindowAppearance::VibrantDark
            ),
        });
        let mut nav = row();
        for (i, (page, text)) in [
            (Page::Dial, "My dial"),
            (Page::Profiles, "Profiles"),
            (Page::Light, "Lighting"),
            (Page::Monitor, "Toolbox"),
        ]
        .into_iter()
        .enumerate()
        {
            nav = nav.child(btn(
                i,
                text,
                self.page == page || (self.page == Page::Hardware && i == 3),
                cx,
                move |s| s.page(page),
            ))
        }
        let connected = !self.backend.is_empty() || self.hid;
        let connection = if !self.backend.is_empty() {
            format!("Connected  ·  {}", self.backend)
        } else if self.hid {
            "Mouse mode · native clicks active".into()
        } else {
            "Disconnected".into()
        };
        let top = row()
            .flex_none()
            .px_5()
            .h(px(68.))
            .bg(paint(0xfffffe))
            .justify_between()
            .border_b_1()
            .border_color(paint(LINE))
            .child(
                col().gap_0().child(title("PowerMate Redux")).child(
                    div()
                        .text_size(px(12.))
                        .text_color(paint(if connected { 0x067761 } else { SUB }))
                        .child(format!("●  {connection}")),
                ),
            )
            .child(nav)
            .child(btn(
                10,
                if self.cfg.enabled {
                    "Pause dial"
                } else {
                    "Resume dial"
                },
                false,
                cx,
                |s| {
                    s.cfg.enabled = !s.cfg.enabled;
                    s.save()
                },
            ));
        let body = if self.popup != Popup::None {
            self.picker(cx)
        } else {
            match self.page {
                Page::Dial => self.dial(cx),
                Page::Profiles => self.profiles(cx),
                Page::Light => self.lighting(cx),
                _ => self.toolbox(cx),
            }
        };
        let mut bottom = row()
            .flex_none()
            .px_5()
            .h(px(56.))
            .justify_between()
            .border_t_1()
            .border_color(paint(LINE))
            .bg(paint(0xfffffe));
        if self.notice.is_empty() {
            bottom =
                bottom
                    .child(chip(11, "Start at sign-in", self.start, cx, |s| {
                        match platform::set_startup(!s.start) {
                            Ok(_) => s.start = !s.start,
                            Err(e) => s.notice = e.to_string(),
                        }
                    }))
                    .child(
                        row().children(
                            ["Follow system", "Day", "Night"]
                                .into_iter()
                                .enumerate()
                                .map(|(i, name)| {
                                    btn(400 + i, name, self.cfg.theme == i, cx, move |s| {
                                        s.cfg.theme = i;
                                        s.save()
                                    })
                                }),
                        ),
                    )
                    .child(label(if self.test {
                        "Test mode · changes are temporary"
                    } else {
                        "Settings save automatically"
                    }));
        } else {
            bottom = bottom.child(label(self.notice.clone())).child(btn(
                13,
                "Dismiss",
                false,
                cx,
                |s| s.notice.clear(),
            ));
        }
        col()
            .size_full()
            .gap_0()
            .bg(paint(if self.page == Page::Dial {
                STAGE
            } else {
                0xf2f5fa
            }))
            .font_family("Segoe UI")
            .text_size(px(15.))
            .text_color(paint(INK))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .child(top)
            .child(
                div()
                    .id("page")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_5()
                    .child(body),
            )
            .child(bottom.child(btn(12, "Hide to tray", false, cx, |_| platform::hide())))
    }
}
