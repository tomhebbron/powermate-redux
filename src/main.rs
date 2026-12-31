#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)]
mod desktop;
#[cfg(windows)]
mod platform;
mod settings;
#[cfg(windows)]
mod ui;
#[cfg(windows)]
mod usb;

#[cfg(windows)]
fn main() {
    use gpui::{
        prelude::*, px, size, App, Application, Bounds, TitlebarOptions, WindowBounds,
        WindowOptions,
    };
    if !platform::single_instance() {
        return;
    }
    Application::new().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1030.), px(700.)), cx);
        let opts = WindowOptions {
            window_min_size: Some(size(px(960.), px(650.))),
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("PowerMate Redux".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        cx.open_window(opts, |window, cx| {
            window
                .observe_window_appearance(|window, _| window.refresh())
                .detach();
            cx.new(|cx| {
                let model = desktop::Desktop::new(cx);
                window.focus(&model.focus);
                model
            })
        })
        .expect("Open PowerMate window");
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit()
            }
        })
        .detach();
        if std::env::args().any(|a| a == "--tray") {
            platform::hide()
        } else {
            cx.activate(true)
        }
    });
}
#[cfg(not(windows))]
fn main() {
    eprintln!("PowerMate Redux requires Windows x64.")
}
