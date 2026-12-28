use crate::core::player::{Cmd, Handle};
use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig, SeekDirection};
use std::path::PathBuf;
use std::time::Duration;

pub struct Media {
    mc: Option<MediaControls>,
    last: Option<(String, bool)>,
}

#[derive(Clone, Default, PartialEq)]
pub struct Meta {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub cover: Option<PathBuf>,
    pub duration: f64,
}

impl Media {
    pub fn off() -> Self {
        Self { mc: None, last: None }
    }
    pub fn on(hwnd: Option<*mut std::ffi::c_void>, player: Handle, raise: impl Fn() + Send + 'static) -> Self {
        if cfg!(windows) && hwnd.is_none() { return Self::off(); }
        let cfg = PlatformConfig { display_name: crate::NAME, dbus_name: "fudaastra", hwnd };
        let Ok(mut c) = MediaControls::new(cfg) else { return Self::off() };
        let ok = c.attach(move |e| match e {
            MediaControlEvent::Play => player.send(Cmd::Resume),
            MediaControlEvent::Pause | MediaControlEvent::Stop => player.send(Cmd::Pause),
            MediaControlEvent::Toggle => player.send(Cmd::Toggle),
            MediaControlEvent::Next => player.send(Cmd::Next),
            MediaControlEvent::Previous => player.send(Cmd::Prev),
            MediaControlEvent::Seek(d) => player.send(Cmd::SeekBy(if d == SeekDirection::Forward { 10.0 } else { -10.0 })),
            MediaControlEvent::SeekBy(d, t) => player.send(Cmd::SeekBy(if d == SeekDirection::Forward { t.as_secs_f64() } else { -t.as_secs_f64() })),
            MediaControlEvent::SetPosition(MediaPosition(t)) => player.send(Cmd::Seek(t.as_secs_f64())),
            MediaControlEvent::SetVolume(v) => player.send(Cmd::Volume(v * 100.0)),
            MediaControlEvent::Raise => raise(),
            _ => {}
        });
        if ok.is_err() { return Self::off(); }
        Self { mc: Some(c), last: None }
    }
    pub fn active(&self) -> bool {
        self.mc.is_some()
    }

    pub fn needs(&self, id: Option<&str>, playing: bool) -> bool {
        self.mc.is_some() && self.last.as_ref().map(|(i, p)| (i.as_str(), *p)) != id.map(|i| (i, playing))
    }
    pub fn update(&mut self, meta: Option<&Meta>, playing: bool, pos: f64) {
        let Some(c) = self.mc.as_mut() else { return };
        let key = meta.map(|m| (m.id.clone(), playing));
        if key == self.last { return; }
        let new_song = key.as_ref().map(|k| &k.0) != self.last.as_ref().map(|k| &k.0);
        self.last = key;
        if let (true, Some(m)) = (new_song, meta) {
            let cover = m.cover.as_ref().filter(|p| p.exists()).map(|p| format!("file://{}", p.display()));
            let _ = c.set_metadata(MediaMetadata {
                title: Some(&m.title),
                artist: Some(m.artist.as_str()).filter(|a| !a.is_empty()),
                album: Some(m.album.as_str()).filter(|a| !a.is_empty()),
                cover_url: cover.as_deref(),
                duration: (m.duration > 0.0).then(|| Duration::from_secs_f64(m.duration)),
            });
        }
        let progress = Some(MediaPosition(Duration::from_secs_f64(pos.max(0.0))));
        let _ = c.set_playback(match (meta, playing) {
            (None, _) => MediaPlayback::Stopped,
            (Some(_), true) => MediaPlayback::Playing { progress },
            (Some(_), false) => MediaPlayback::Paused { progress },
        });
    }
}
