use crate::core::player::Handle;

pub struct Taskbar {
    #[cfg(windows)]
    inner: Option<imp::Bar>,
}

impl Taskbar {
    pub fn off() -> Self {
        Taskbar {
            #[cfg(windows)]
            inner: None,
        }
    }
    #[allow(unused_variables)]
    pub fn on(hwnd: Option<isize>, player: Handle, tips: [String; 4], repaint: impl Fn() + Send + Sync + 'static) -> Self {
        #[cfg(windows)]
        {
            return Taskbar { inner: hwnd.and_then(|h| imp::Bar::new(h, player, tips, repaint)) };
        }
        #[allow(unreachable_code)]
        Self::off()
    }
    #[allow(unused_variables)]
    pub fn update(&mut self, playing: bool, has: bool) {
        #[cfg(windows)]
        if let Some(b) = self.inner.as_mut() { b.update(playing, has); }
    }
}

#[cfg(windows)]
mod imp {
    use super::Handle;
    use crate::core::player::Cmd;
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
    use std::sync::OnceLock;
    use windows_sys::core::{GUID, HRESULT};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass, TaskbarList, THUMBBUTTON, THBF_DISABLED, THBF_ENABLED, THBN_CLICKED, THB_FLAGS, THB_ICON, THB_TOOLTIP};
    use windows_sys::Win32::UI::WindowsAndMessaging::{CreateIconFromResourceEx, DestroyIcon, RegisterWindowMessageW, HICON, LR_DEFAULTCOLOR, WM_COMMAND};

    const IID_ITASKBARLIST3: GUID = GUID::from_u128(0xea1afb91_9e28_4b86_90e9_9e9f8a5eefaf);
    const ID_PREV: u32 = 1;
    const ID_PLAY: u32 = 2;
    const ID_NEXT: u32 = 3;

    #[repr(C)]
    struct Vtbl {
        query_interface: usize,
        add_ref: usize,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        hr_init: unsafe extern "system" fn(*mut c_void) -> HRESULT,
        add_tab: usize,
        delete_tab: usize,
        activate_tab: usize,
        set_active_alt: usize,
        mark_fullscreen_window: usize,
        set_progress_value: usize,
        set_progress_state: usize,
        register_tab: usize,
        unregister_tab: usize,
        set_tab_order: usize,
        set_tab_active: usize,
        thumb_bar_add_buttons: unsafe extern "system" fn(*mut c_void, HWND, u32, *const THUMBBUTTON) -> HRESULT,
        thumb_bar_update_buttons: unsafe extern "system" fn(*mut c_void, HWND, u32, *const THUMBBUTTON) -> HRESULT,
    }

    struct Shared {
        player: Handle,
        repaint: Box<dyn Fn() + Send + Sync>,
    }
    static SHARED: OnceLock<Shared> = OnceLock::new();
    static CREATED: AtomicBool = AtomicBool::new(true);
    static TBC_MSG: AtomicU32 = AtomicU32::new(0);

    unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
        let tbc = TBC_MSG.load(Ordering::Relaxed);
        if tbc != 0 && msg == tbc {
            CREATED.store(true, Ordering::Relaxed);
            if let Some(s) = SHARED.get() { (s.repaint)(); }
        } else if msg == WM_COMMAND && ((wp >> 16) & 0xffff) as u32 == THBN_CLICKED {
            if let Some(s) = SHARED.get() {
                match (wp & 0xffff) as u32 {
                    ID_PREV => s.player.send(Cmd::Prev),
                    ID_PLAY => s.player.send(Cmd::Toggle),
                    ID_NEXT => s.player.send(Cmd::Next),
                    _ => {}
                }
                (s.repaint)();
            }
            return 0;
        }
        unsafe { DefSubclassProc(hwnd, msg, wp, lp) }
    }

    pub struct Bar {
        hwnd: HWND,
        list: *mut c_void,
        icons: [HICON; 4],
        tips: [Vec<u16>; 4],
        added: bool,
        shown: Option<(bool, bool)>,
    }

    fn icon(name: &str, fill: crate::ui::icons::Fill) -> HICON {
        let Some(png) = crate::ui::icons::png(name, 32, 1.6, fill) else { return std::ptr::null_mut() };
        unsafe { CreateIconFromResourceEx(png.as_ptr(), png.len() as u32, 1, 0x0003_0000, 32, 32, LR_DEFAULTCOLOR) }
    }

    impl Bar {
        pub fn new(hwnd: isize, player: Handle, tips: [String; 4], repaint: impl Fn() + Send + Sync + 'static) -> Option<Self> {
            let hwnd = hwnd as HWND;
            let _ = SHARED.set(Shared { player, repaint: Box::new(repaint) });
            let name: Vec<u16> = "TaskbarButtonCreated".encode_utf16().chain(std::iter::once(0)).collect();
            TBC_MSG.store(unsafe { RegisterWindowMessageW(name.as_ptr()) }, Ordering::Relaxed);
            if unsafe { SetWindowSubclass(hwnd, Some(proc), 0x4641, 0) } == 0 { return None; }
            unsafe { CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32) };
            let mut list: *mut c_void = std::ptr::null_mut();
            let hr = unsafe { CoCreateInstance(&TaskbarList, std::ptr::null_mut(), CLSCTX_INPROC_SERVER, &IID_ITASKBARLIST3, &mut list) };
            if hr < 0 || list.is_null() { return None; }
            let vt = unsafe { &**(list as *mut *const Vtbl) };
            if unsafe { (vt.hr_init)(list) } < 0 { unsafe { (vt.release)(list) }; return None; }
            use crate::ui::icons::Fill;
            let icons = [icon("prev", Fill::Solid), icon("play", Fill::Solid), icon("pause", Fill::Solid), icon("next", Fill::Solid)];
            let tips = tips.map(|t| t.encode_utf16().take(259).collect::<Vec<u16>>());
            Some(Bar { hwnd, list, icons, tips, added: false, shown: None })
        }

        fn buttons(&self, playing: bool, has: bool) -> [THUMBBUTTON; 3] {
            let mk = |id: u32, icon: HICON, tip: &Vec<u16>, on: bool| {
                let mut b: THUMBBUTTON = unsafe { std::mem::zeroed() };
                b.dwMask = THB_ICON | THB_TOOLTIP | THB_FLAGS;
                b.iId = id;
                b.hIcon = icon;
                b.szTip[..tip.len()].copy_from_slice(tip);
                b.dwFlags = if on { THBF_ENABLED } else { THBF_DISABLED };
                b
            };
            let (pi, pt) = if playing { (self.icons[2], &self.tips[2]) } else { (self.icons[1], &self.tips[1]) };
            [mk(ID_PREV, self.icons[0], &self.tips[0], has), mk(ID_PLAY, pi, pt, has), mk(ID_NEXT, self.icons[3], &self.tips[3], has)]
        }

        pub fn update(&mut self, playing: bool, has: bool) {
            let vt = unsafe { &**(self.list as *mut *const Vtbl) };
            if CREATED.swap(false, Ordering::Relaxed) {
                let b = self.buttons(playing, has);
                let hr = unsafe { (vt.thumb_bar_add_buttons)(self.list, self.hwnd, 3, b.as_ptr()) };
                self.added = hr >= 0 || self.added;
                if self.added { self.shown = Some((playing, has)); }
                return;
            }
            if self.added && self.shown != Some((playing, has)) {
                let b = self.buttons(playing, has);
                if unsafe { (vt.thumb_bar_update_buttons)(self.list, self.hwnd, 3, b.as_ptr()) } >= 0 { self.shown = Some((playing, has)); }
            }
        }
    }

    impl Drop for Bar {
        fn drop(&mut self) {
            unsafe {
                let vt = &**(self.list as *mut *const Vtbl);
                (vt.release)(self.list);
                for i in self.icons { if !i.is_null() { DestroyIcon(i); } }
            }
        }
    }
}
