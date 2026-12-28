use lofty::config::WriteOptions;
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::picture::{MimeType, Picture, PictureType};
use lofty::prelude::{Accessor, ItemKey};
use lofty::probe::Probe;
use lofty::tag::{items::Timestamp, Tag};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default)]
pub struct Edit {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub genre: Option<String>,
    pub year: Option<u32>,
    pub track: Option<u32>,
    pub cover: Option<Option<Vec<u8>>>,
}

pub fn can_edit(path: &str) -> bool {
    let ext = Path::new(path).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    !matches!(ext.as_str(), "wma" | "asf" | "mka" | "webm")
}

pub fn cover_jpeg(file: &Path) -> Result<Vec<u8>, String> {
    let m = fs::metadata(file).map_err(|e| e.to_string())?;
    if m.len() > 30_000_000 { return Err("too big".into()); }
    let buf = fs::read(file).map_err(|e| e.to_string())?;
    super::library::make_cover(&buf).map(|(big, _)| big).ok_or_else(|| "not an image".into())
}

/// Writes the tags to a copy next to the file; the copy replaces the original only if every step worked
pub fn apply(path: &Path, e: &Edit) -> Result<(), String> {
    if !can_edit(&path.to_string_lossy()) { return Err("unsupported".into()); }
    let name = path.file_name().ok_or("no name")?.to_string_lossy().into_owned();
    let tmp: PathBuf = path.with_file_name(format!(".{name}.fudaastra-tmp"));
    fs::copy(path, &tmp).map_err(|e| e.to_string())?;
    let done = write(&tmp, e).and_then(|_| fs::rename(&tmp, path).map_err(|e| e.to_string()));
    if done.is_err() { let _ = fs::remove_file(&tmp); }
    done
}

fn write(file: &Path, e: &Edit) -> Result<(), String> {
    let mut f = Probe::open(file).map_err(|x| x.to_string())?.guess_file_type().map_err(|x| x.to_string())?.read().map_err(|x| x.to_string())?;
    if f.primary_tag().is_none() {
        let kind = f.primary_tag_type();
        f.insert_tag(Tag::new(kind));
    }
    let tag = f.primary_tag_mut().ok_or("no tag")?;
    let text = |tag: &mut Tag, key: ItemKey, v: &Option<String>| if let Some(v) = v {
        let v = v.trim();
        if v.is_empty() { tag.remove_key(key); } else { tag.insert_text(key, v.to_string()); }
    };
    text(tag, ItemKey::TrackTitle, &e.title);
    text(tag, ItemKey::TrackArtist, &e.artist);
    text(tag, ItemKey::AlbumTitle, &e.album);
    text(tag, ItemKey::AlbumArtist, &e.album_artist);
    text(tag, ItemKey::Genre, &e.genre);
    if let Some(y) = e.year {
        tag.remove_date();
        tag.remove_key(ItemKey::Year);
        if y > 0 { tag.set_date(Timestamp { year: y as u16, ..Default::default() }); }
    }
    if let Some(n) = e.track { if n > 0 { tag.set_track(n); } else { tag.remove_track(); } }
    if let Some(c) = &e.cover {
        let kinds: Vec<_> = f.tags().iter().map(|t| t.tag_type()).collect();
        for k in kinds {
            let Some(t) = f.tag_mut(k) else { continue };
            if c.is_some() { t.remove_picture_type(PictureType::CoverFront); } else { while t.picture_count() > 0 { t.remove_picture(0); } }
        }
        if let (Some(data), Some(tag)) = (c, f.primary_tag_mut()) {
            tag.push_picture(Picture::unchecked(data.clone()).pic_type(PictureType::CoverFront).mime_type(MimeType::Jpeg).build());
        }
    }
    f.save_to_path(file, WriteOptions::default()).map_err(|x| x.to_string())
}
