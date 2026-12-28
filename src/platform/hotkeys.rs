use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub struct Hotkeys {
    mgr: Option<GlobalHotKeyManager>,
    on: Vec<HotKey>,
    map: Arc<Mutex<HashMap<u32, String>>>,
}

impl Hotkeys {
    pub fn new(fire: impl Fn(String) + Send + Sync + 'static) -> Self {
        let map: Arc<Mutex<HashMap<u32, String>>> = Arc::new(Mutex::new(HashMap::new()));
        let m2 = map.clone();
        GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
            if e.state == HotKeyState::Pressed {
                if let Some(a) = m2.lock().unwrap().get(&e.id).cloned() { fire(a); }
            }
        }));
        Self { mgr: GlobalHotKeyManager::new().ok(), on: vec![], map }
    }
    pub fn set(&mut self, keys: &std::collections::BTreeMap<String, String>) -> Vec<String> {
        let Some(mgr) = &self.mgr else { return keys.keys().cloned().collect() };
        let _ = mgr.unregister_all(&self.on);
        self.on.clear();
        let mut map = self.map.lock().unwrap();
        map.clear();
        let mut failed = vec![];
        for (action, accel) in keys {
            match accel.parse::<HotKey>() {
                Ok(hk) if mgr.register(hk).is_ok() => {
                    map.insert(hk.id(), action.clone());
                    self.on.push(hk);
                }
                _ => failed.push(action.clone()),
            }
        }
        failed
    }
}
