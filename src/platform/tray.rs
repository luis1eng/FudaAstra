#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TrayCmd {
    Toggle,
    Next,
    Prev,
    Show,
    Quit,
}

#[cfg(any(windows, target_os = "linux"))]
mod imp {
    use super::TrayCmd;
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

    pub struct Tray {
        _icon: TrayIcon,
        toggle: MenuItem,
        play: String,
        pause: String,
    }
    impl Tray {
        pub fn new(t: &crate::ui::texts::Texts, send: impl Fn(TrayCmd) + Send + Sync + Clone + 'static) -> Option<Self> {
            let toggle = MenuItem::with_id("toggle", t.get("play1"), true, None);
            let prev = MenuItem::with_id("prev", t.get("prev"), true, None);
            let next = MenuItem::with_id("next", t.get("next"), true, None);
            let show = MenuItem::with_id("show", t.get("trayShow"), true, None);
            let quit = MenuItem::with_id("quit", t.get("trayQuit"), true, None);
            let menu = Menu::new();
            menu.append_items(&[&toggle, &prev, &next, &PredefinedMenuItem::separator(), &show, &PredefinedMenuItem::separator(), &quit]).ok()?;
            let img = image::load_from_memory(include_bytes!("../../assets/icon.png")).ok()?.resize(32, 32, image::imageops::FilterType::Lanczos3).to_rgba8();
            let (w, h) = img.dimensions();
            let icon = tray_icon::Icon::from_rgba(img.into_raw(), w, h).ok()?;
            let s1 = send.clone();
            MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
                let c = match e.id.as_ref() { "toggle" => TrayCmd::Toggle, "next" => TrayCmd::Next, "prev" => TrayCmd::Prev, "show" => TrayCmd::Show, "quit" => TrayCmd::Quit, _ => return };
                s1(c);
            })));
            TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
                if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e { send(TrayCmd::Show); }
            }));
            let icon = TrayIconBuilder::new().with_menu(Box::new(menu)).with_menu_on_left_click(false).with_tooltip(crate::NAME).with_icon(icon).build().ok()?;
            Some(Self { _icon: icon, toggle, play: t.get("play1").into(), pause: t.get("pause1").into() })
        }
        pub fn playing(&self, on: bool) {
            self.toggle.set_text(if on { &self.pause } else { &self.play });
        }
        pub fn tooltip(&self, s: &str) {
            let _ = self._icon.set_tooltip(Some(s));
        }
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod imp {
    use super::TrayCmd;
    pub struct Tray;
    impl Tray {
        pub fn new(_: &crate::ui::texts::Texts, _: impl Fn(TrayCmd) + Send + Sync + Clone + 'static) -> Option<Self> {
            None
        }
        pub fn playing(&self, _: bool) {}
        pub fn tooltip(&self, _: &str) {}
    }
}

pub use imp::Tray;
