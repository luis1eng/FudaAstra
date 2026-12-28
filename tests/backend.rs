use fudaastra::core::library::{self, Library};
use fudaastra::core::lyrics::{self, Fetch, Lyrics, Query};
use fudaastra::core::player::{self, Cmd, Out};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn music() -> Option<PathBuf> {
    let p = PathBuf::from(std::env::var("MELO_FIXTURES").unwrap_or_else(|_| "/tmp/melo-fix/musica".into()));
    if p.join(".listo").exists() { Some(p) } else { eprintln!("sin biblioteca de prueba en {}", p.display()); None }
}

fn scanned(dir: &Path, m: &Path) -> (Arc<Library>, Value) {
    let lib = Library::open(dir);
    lib.scan(vec![library::path_str(m)], |_, _, _| {}, || {});
    let s = lib.snapshot();
    (lib, s)
}
fn album<'a>(s: &'a Value, title: &str) -> &'a Value {
    s["albums"].as_array().unwrap().iter().find(|a| a["title"] == title).unwrap_or_else(|| panic!("álbum {title}"))
}
fn track<'a>(s: &'a Value, id: &str) -> &'a Value {
    s["tracks"].as_array().unwrap().iter().find(|t| t["id"] == id).unwrap()
}

#[test]
fn biblioteca_formatos_grupos_y_portadas() {
    let Some(m) = music() else { return };
    let dir = tempfile::tempdir().unwrap();
    let t0 = Instant::now();
    let (lib, s) = scanned(dir.path(), &m);
    eprintln!("primera lectura: {:?}", t0.elapsed());
    assert_eq!(s["tracks"].as_array().unwrap().len(), 22, "canciones");
    let uno = album(&s, "Prueba Uno");
    assert_eq!(uno["year"], 2001);
    assert_eq!(uno["artist"], "Artista Uno");
    let titles: Vec<&str> = uno["tracks"].as_array().unwrap().iter().map(|id| track(&s, id.as_str().unwrap())["title"].as_str().unwrap()).collect();
    assert_eq!(titles, ["Mañana", "Río abajo", "Luz de agosto", "Final"]);
    let flac = s["tracks"].as_array().unwrap().iter().find(|t| t["title"] == "Mañana").unwrap();
    assert_eq!(flac["codec"], "FLAC");
    assert_eq!(flac["rate"], 96000);
    assert_eq!(flac["lossless"], true);
    assert!((flac["duration"].as_f64().unwrap() - 4.0).abs() < 0.1);
    let mp3 = s["tracks"].as_array().unwrap().iter().find(|t| t["title"] == "Uno").unwrap();
    assert_eq!(mp3["codec"], "MP3");
    assert!(mp3["bitrate"].as_u64().unwrap() >= 300);
    let alac = s["tracks"].as_array().unwrap().iter().find(|t| t["title"] == "Niebla").unwrap();
    assert_eq!(alac["codec"], "ALAC");
    let aac = s["tracks"].as_array().unwrap().iter().find(|t| t["title"] == "Alfa").unwrap();
    assert_eq!(aac["codec"], "AAC");
    let wma = s["tracks"].as_array().unwrap().iter().find(|t| t["title"] == "Prueba WMA").expect("wma con etiquetas");
    assert_eq!(wma["album"], "Todos los formatos");
    assert_eq!(wma["rate"], 44100);
    assert!(wma["duration"].as_f64().unwrap() > 3.5, "duración wma");
    for name in ["Prueba Uno", "Segundo disco", "Tercero", "Gris"] {
        let c = album(&s, name)["cover"].as_str().unwrap().to_string();
        assert_eq!(c.len(), 20, "portada de {name}");
        assert!(lib.cover_dir.join(format!("{c}.jpg")).exists());
        let small = image::open(lib.cover_dir.join(format!("{c}_s.jpg"))).unwrap();
        assert_eq!((small.width(), small.height()), (160, 160));
    }
    assert!(album(&s, "Todos los formatos")["tracks"].as_array().unwrap().len() >= 6);
    assert!(s["tracks"].as_array().unwrap().iter().all(|t| !t["title"].as_str().unwrap().is_empty()));
    assert!(s["tracks"].as_array().unwrap().iter().any(|t| t["title"] == "dañado"));
    let dos = s["artists"].as_array().unwrap().iter().find(|r| r["name"] == "Artista Dos").unwrap();
    assert_eq!(dos["albums"].as_array().unwrap().len(), 2);
    assert!(!s.to_string().contains(&library::path_str(&m)));
    let total = Arc::new(Mutex::new(usize::MAX));
    let t2 = total.clone();
    let t1 = Instant::now();
    lib.scan(vec![library::path_str(&m)], move |_, t, _| *t2.lock().unwrap() = t, || {});
    eprintln!("segunda lectura: {:?}", t1.elapsed());
    assert_eq!(*total.lock().unwrap(), 0);
    let lib2 = Library::open(dir.path());
    assert_eq!(lib2.snapshot()["tracks"].as_array().unwrap().len(), 22);
    assert!(lib2.path_of(flac["id"].as_str().unwrap()).unwrap().ends_with("01 Mañana.flac"));
}

#[test]
fn biblioteca_recopilaciones_y_carpetas() {
    let t = |p: &str, album: &str, artist: &str| library::Track {
        path: p.into(), title: "x".into(), album: album.into(), artist: artist.into(), artists: if artist.is_empty() { vec![] } else { vec![artist.into()] },
        folder: Path::new(p).parent().unwrap().file_name().unwrap().to_string_lossy().into(), mtime: 1.0, ..Default::default()
    };
    let mut tr = vec![t("/m/Mix/1.mp3", "Mix", "A"), t("/m/Mix/2.mp3", "Mix", "B"), t("/m/Suelto/x.mp3", "", ""), t("/m/Suelto/y.mp3", "", "")];
    let (albums, artists) = library::group(&mut tr);
    assert_eq!(albums.iter().filter(|a| a.title == "Mix").count(), 2);
    assert_eq!(albums.iter().find(|a| a.title == "Suelto").unwrap().tracks.len(), 2);
    assert_eq!(artists.len(), 2);
}

const LRC: &str = "[00:01.00]Hola\n[00:03.00]Mundo";
const YAML: &str = "- start_ms: 1000\n  end_ms: 2500\n  words:\n  - text: 'Ho'\n    start_ms: 1000\n  - text: \"la\"\n    start_ms: 1600\n";

fn fake(routes: impl Fn(&url::Url) -> (u16, Value) + Send + Sync + 'static, log: Arc<Mutex<Vec<String>>>) -> Fetch {
    let routes = Arc::new(routes);
    Arc::new(move |u: String| {
        let (routes, log) = (routes.clone(), log.clone());
        Box::pin(async move {
            let url = url::Url::parse(&u).unwrap();
            log.lock().unwrap().push(format!("{}?{}", url.path(), url.query().unwrap_or("")));
            let (code, body) = routes(&url);
            tokio::time::sleep(Duration::from_millis(30)).await;
            Ok((code, body.to_string()))
        })
    })
}
fn q(title: &str, artist: &str, album: &str, d: f64) -> Query {
    Query { title: title.into(), artist: artist.into(), album: album.into(), duration: d }
}

#[test]
fn letras_lrc_junto_a_la_cancion() {
    let Some(m) = music() else { return };
    let v = lyrics::from_file(&m.join("Artista Uno/Prueba Uno (2001)/01 Mañana.flac")).unwrap();
    assert_eq!(v["src"], "lrc-file");
    assert!(v["synced"].as_str().unwrap().contains("Primera línea"));
    assert!(lyrics::from_file(&m.join("Artista Dos/Tercero/01 Alfa.m4a")).is_none());
}

#[tokio::test]
async fn letras_lrclib_exacta_busqueda_y_reintento() {
    let log = Arc::new(Mutex::new(vec![]));
    let f = fake(|u| if u.path().ends_with("/get") { (200, json!({ "syncedLyrics": LRC, "plainLyrics": "Hola\nMundo", "hasWordSync": true, "lyricsfile": YAML })) } else { (200, json!([])) }, log.clone());
    let v = lyrics::lrclib(&f, &q("Canción (Remastered 2011)", "Grupo & Otro", "Disco", 200.0)).await.unwrap().unwrap();
    assert_eq!(v["synced"], LRC);
    assert_eq!(v["words"][0]["w"], json!([[1000, "Ho"], [1600, "la"]]));
    let first = log.lock().unwrap()[0].clone();
    assert!(first.contains("track_name=Canci%C3%B3n&") && first.contains("artist_name=Grupo&"), "{first}");

    let log = Arc::new(Mutex::new(vec![]));
    let results = json!([
        { "trackName": "Canción", "artistName": "Grupo", "duration": 230, "syncedLyrics": "[00:01.00]corrida" },
        { "trackName": "Canción", "artistName": "Grupo", "duration": 201, "syncedLyrics": "[00:01.00]buena" },
        { "trackName": "Otra", "artistName": "Grupo", "duration": 200, "syncedLyrics": "[00:01.00]otra" }
    ]);
    let f = fake(move |u| if u.path().ends_with("/get") { (404, Value::Null) } else { (200, results.clone()) }, log.clone());
    let v = lyrics::lrclib(&f, &q("Canción", "Grupo", "Disco", 200.0)).await.unwrap().unwrap();
    assert_eq!(v["synced"], "[00:01.00]buena");
    assert_eq!(log.lock().unwrap().len(), 2);
    let f = fake(|_| (200, json!([])), Arc::new(Mutex::new(vec![])));
    assert!(lyrics::lrclib(&f, &q("X", "Y", "", 0.0)).await.unwrap().is_none());

    let n = Arc::new(Mutex::new(0));
    let n2 = n.clone();
    let f = fake(move |_| { let mut n = n2.lock().unwrap(); *n += 1; if *n == 1 { (503, Value::Null) } else { (200, json!({ "syncedLyrics": LRC })) } }, Arc::new(Mutex::new(vec![])));
    let v = lyrics::lrclib(&f, &q("a", "b", "c", 10.0)).await.unwrap().unwrap();
    assert_eq!(v["synced"], LRC);
    let f = fake(|_| (500, Value::Null), Arc::new(Mutex::new(vec![])));
    assert!(lyrics::lrclib(&f, &q("a", "b", "c", 10.0)).await.is_err());
    assert!(lyrics::word_times("nada").is_none());
}

#[tokio::test]
async fn letras_cache_sin_internet_y_desfase() {
    let Some(m) = music() else { return };
    let dir = tempfile::tempdir().unwrap();
    let calls = Arc::new(Mutex::new(0));
    let c2 = calls.clone();
    let f = fake(move |_| { *c2.lock().unwrap() += 1; (200, json!({ "syncedLyrics": LRC })) }, Arc::new(Mutex::new(vec![])));
    let lyr = Lyrics::open(dir.path(), f);
    let t = library::Track { path: library::path_str(&m.join("Artista Dos/Tercero/01 Alfa.m4a")), title: "Alfa".into(), artist: "Artista Dos".into(), album: "Tercero".into(), duration: 4.0, ..Default::default() };
    let a = "a".repeat(20);
    assert_eq!(lyr.get(&a, t.clone(), true).await["synced"], LRC);
    let first = *calls.lock().unwrap();
    lyr.get(&a, t.clone(), true).await;
    assert_eq!(*calls.lock().unwrap(), first, "segunda vez desde la caché");
    lyr.set_offset(&a, 1.5);
    assert_eq!(lyr.get(&a, t.clone(), true).await["off"], 1.5);
    let v2 = lyr.get(&"b".repeat(20), t.clone(), false).await;
    assert_eq!(v2["none"], true);
    assert_eq!(*calls.lock().unwrap(), first, "sin internet no consulta");
    let mut own = t.clone();
    own.path = library::path_str(&m.join("Artista Uno/Prueba Uno (2001)/01 Mañana.flac"));
    assert_eq!(lyr.get(&"c".repeat(20), own, true).await["src"], "lrc-file");
    let d = "d".repeat(20);
    let (x, y) = tokio::join!(lyr.get(&d, t.clone(), true), lyr.get(&d, t.clone(), true));
    assert_eq!(x, y);
    assert_eq!(*calls.lock().unwrap(), first * 2, "una sola búsqueda (get y search)");
    lyr.flush();
    let again = Lyrics::open(dir.path(), fake(|_| (500, Value::Null), Arc::new(Mutex::new(vec![]))));
    assert_eq!(again.get(&a, t, true).await["synced"], LRC, "guardada en disco");
}

#[derive(Default)]
struct Seen {
    state: Value,
    queue: Vec<String>,
    pos: f64,
    duration: f64,
    started: Vec<String>,
    errors: Vec<Value>,
    ready: bool,
}

async fn until(seen: &Arc<Mutex<Seen>>, what: &str, ms: u64, f: impl Fn(&Seen) -> bool) {
    let t = Instant::now();
    while t.elapsed() < Duration::from_millis(ms) {
        if f(&seen.lock().unwrap()) { return; }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let s = seen.lock().unwrap();
    panic!("no pasó: {what} (estado {}, pos {})", s.state, s.pos);
}

fn mpv_bin() -> Option<String> {
    let bin = std::env::var("MELO_MPV").unwrap_or_else(|_| "mpv".into());
    std::process::Command::new(&bin).arg("--version").output().ok().filter(|o| o.status.success()).map(|_| bin)
}

#[tokio::test(flavor = "multi_thread")]
async fn reproduccion_real_con_mpv() {
    let (Some(m), Some(bin)) = (music(), mpv_bin()) else { eprintln!("sin mpv o sin biblioteca"); return };
    let dir = tempfile::tempdir().unwrap();
    let (lib, s) = scanned(dir.path(), &m);
    let seen = Arc::new(Mutex::new(Seen::default()));
    let sn = seen.clone();
    let l2 = lib.clone();
    let p = player::spawn(
        Arc::new(move |id: &str| l2.path_of(id)),
        Arc::new(move || bin.clone()),
        Arc::new(|| vec!["--ao=null".to_string()]),
        Arc::new(move |o| {
            let mut s = sn.lock().unwrap();
            match o {
                Out::State(v) => {
                    if let Some(q) = v["queue"].as_array() { s.queue = q.iter().map(|x| x.as_str().unwrap().to_string()).collect(); }
                    s.state = v;
                }
                Out::Time(t) => { s.pos = t["pos"].as_f64().unwrap(); s.duration = t["duration"].as_f64().unwrap(); }
                Out::Started(id) => s.started.push(id),
                Out::Error(e) => s.errors.push(e),
                Out::Ready(_) => s.ready = true,
                _ => {}
            }
        }),
        player::Init { volume: 80.0, muted: false, repeat: "NONE".into(), eq: None, xfade: 0.0 },
    );
    assert!(p.boot().await, "mpv arranca");
    let ids = |name: &str| -> Vec<String> { album(&s, name)["tracks"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect() };
    let title = |id: &str| track(&s, id)["title"].as_str().unwrap().to_string();
    let index = |s: &Seen| s.state["index"].as_i64().unwrap_or(-1);

    let mut fmts: Vec<String> = ids("Todos los formatos");
    fmts.extend(ids("Formatos"));
    fmts.retain(|id| title(id) != "dañado");
    assert_eq!(fmts.len(), 10);
    for id in &fmts {
        seen.lock().unwrap().started.clear();
        p.send(Cmd::Play(vec![id.clone()], 0));
        until(&seen, &format!("carga {}", title(id)), 8000, |s| s.started.contains(id)).await;
        until(&seen, &format!("avanza {}", title(id)), 6000, |s| s.pos > 0.3).await;
        let d = seen.lock().unwrap().duration;
        assert!((d - 4.0).abs() < 0.2, "duración {} {d}", title(id));
    }
    for name in ["Prueba Uno", "Segundo disco", "Tercero", "Gris"] {
        let id = ids(name)[0].clone();
        seen.lock().unwrap().started.clear();
        p.send(Cmd::Play(vec![id.clone()], 0));
        until(&seen, name, 8000, |s| s.started.contains(&id) && s.pos > 0.3).await;
    }

    let two = ids("Tercero");
    seen.lock().unwrap().started.clear();
    p.send(Cmd::Play(two.clone(), 0));
    until(&seen, "primera", 8000, |s| s.started.len() == 1 && s.pos > 0.2).await;
    p.send(Cmd::Seek(3.2));
    until(&seen, "paso a la segunda", 8000, |s| s.started.len() == 2).await;
    assert_eq!(index(&seen.lock().unwrap()), 1);
    assert_eq!(seen.lock().unwrap().started[1], two[1]);
    until(&seen, "fin de la cola", 9000, |s| s.state["ended"] == true).await;
    assert_eq!(seen.lock().unwrap().state["paused"], true);

    let bad = s["tracks"].as_array().unwrap().iter().find(|t| t["title"] == "dañado").unwrap()["id"].as_str().unwrap().to_string();
    let good = ids("Gris")[0].clone();
    { let mut x = seen.lock().unwrap(); x.errors.clear(); x.started.clear(); }
    p.send(Cmd::Play(vec![bad.clone(), good.clone()], 0));
    until(&seen, "salta el dañado", 8000, |s| s.started.contains(&good)).await;
    assert_eq!(seen.lock().unwrap().errors[0]["id"], bad);

    p.send(Cmd::Toggle);
    until(&seen, "pausa", 3000, |s| s.state["paused"] == true).await;
    let at = seen.lock().unwrap().pos;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!((seen.lock().unwrap().pos - at).abs() < 0.05, "en pausa no avanza");
    p.send(Cmd::Volume(35.0));
    until(&seen, "volumen", 3000, |s| s.state["volume"] == 35.0).await;
    p.send(Cmd::VolumeBy(5.0));
    until(&seen, "subir volumen", 3000, |s| s.state["volume"] == 40.0).await;
    p.send(Cmd::ToggleMute);
    until(&seen, "silencio", 3000, |s| s.state["muted"] == true).await;
    p.send(Cmd::ToggleMute);
    p.send(Cmd::Resume);
    until(&seen, "sigue", 3000, |s| s.state["paused"] == false && s.state["muted"] == false).await;
    p.send(Cmd::Pause);
    until(&seen, "pausa con la tecla multimedia", 3000, |s| s.state["paused"] == true).await;
    p.send(Cmd::Resume);

    let alb = ids("Prueba Uno");
    p.send(Cmd::Play(alb.clone(), 1));
    until(&seen, "antes del cierre", 8000, |s| index(s) == 1 && s.pos > 1.0).await;
    let before = seen.lock().unwrap().pos;
    seen.lock().unwrap().ready = false;
    p.send(Cmd::KillForTest);
    until(&seen, "recuperación", 10000, |s| s.ready && s.pos >= before - 0.3 && s.state["paused"] == false).await;
    assert_eq!(index(&seen.lock().unwrap()), 1);
    assert_eq!(seen.lock().unwrap().queue[1], alb[1]);

    p.send(Cmd::Repeat("ONE".into()));
    p.send(Cmd::Seek(3.5));
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(index(&seen.lock().unwrap()), 1, "repite la misma");
    p.send(Cmd::CycleRepeat);
    until(&seen, "repetir ninguna", 2000, |s| s.state["repeat"] == "NONE").await;
    p.send(Cmd::ToggleShuffle);
    until(&seen, "aleatorio", 2000, |s| s.state["shuffle"] == true && s.state["index"] == 0).await;
    assert_eq!(seen.lock().unwrap().queue[0], alb[1], "la actual queda primera");
    p.send(Cmd::SeekBy(-10.0));
    until(&seen, "retrocede", 3000, |s| s.pos < 1.0).await;

    let sess = p.session().await;
    p.send(Cmd::Restore(json!({ "queue": alb, "index": 2, "pos": 2.0, "shuffle": false })));
    until(&seen, "restaurada", 2000, |s| s.state["index"] == 2 && s.state["paused"] == true).await;
    assert!(sess["queue"].as_array().unwrap().len() == 4);
    seen.lock().unwrap().started.clear();
    p.send(Cmd::Toggle);
    until(&seen, "sigue desde donde iba", 5000, |s| !s.started.is_empty() && s.pos >= 2.0).await;
    p.quit().await;
}

#[test]
fn archivo_de_la_carpeta_de_datos() {
    use fudaastra::core::engine::read_data_file;
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("datos.txt");
    let ruta = if cfg!(windows) { r"D:\Música\FudaAstra datos" } else { "/tmp/Música/FudaAstra datos" };
    let mut b = vec![0xFF, 0xFE];
    for u in ruta.encode_utf16() { b.extend(u.to_le_bytes()); }
    std::fs::write(&f, &b).unwrap();
    assert_eq!(read_data_file(&f).unwrap(), PathBuf::from(ruta));
    std::fs::write(&f, format!("\u{feff}{ruta}\r\n")).unwrap();
    assert_eq!(read_data_file(&f).unwrap(), PathBuf::from(ruta));
    std::fs::write(&f, "datos").unwrap();
    assert!(read_data_file(&f).is_none());
    std::fs::write(&f, "").unwrap();
    assert!(read_data_file(&f).is_none());
    std::fs::write(&f, [0xFF, 0xFE, 0x00, 0xD8]).unwrap();
    assert!(read_data_file(&f).is_none());
}

#[test]
fn editar_etiquetas_y_portada_sin_danar_el_archivo() {
    use fudaastra::core::tags::{self, Edit};
    let Some(m) = music() else { return };
    let dir = std::env::temp_dir().join(format!("fa-tags-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let png = dir.join("tapa.png");
    image::RgbImage::from_fn(64, 48, |x, _| image::Rgb([x as u8 * 4, 90, 200])).save(&png).unwrap();
    let cover = tags::cover_jpeg(&png).unwrap();
    assert!(tags::cover_jpeg(&dir.join("no-existe.png")).is_err());
    for src in ["Artista Uno/Prueba Uno (2001)/01 Mañana.flac", "Artista Dos/Segundo disco/03 Tres.mp3", "Artista Dos/Tercero/01 Alfa.m4a", "Formatos/ogg.ogg", "Formatos/opus.opus"] {
        let f = dir.join(Path::new(src).file_name().unwrap());
        std::fs::copy(m.join(src), &f).unwrap();
        let before = library::read_track(&f, 0, 0.0);
        let e = Edit { title: Some("Título nuevo".into()), album: Some("Álbum nuevo".into()), year: Some(1999), track: Some(7), cover: Some(Some(cover.clone())), ..Default::default() };
        tags::apply(&f, &e).unwrap_or_else(|x| panic!("{src}: {x}"));
        let t = library::read_track(&f, 0, 0.0);
        assert_eq!((t.title.as_str(), t.album.as_str(), t.year, t.track), ("Título nuevo", "Álbum nuevo", 1999, 7), "{src}");
        assert_eq!(t.artist, before.artist, "{src}: lo que no se cambia queda igual");
        assert!((t.duration - before.duration).abs() < 0.05, "{src}: el audio sigue entero");
        assert!(library::embedded_cover(&f).is_some(), "{src}: portada");
        tags::apply(&f, &Edit { year: Some(0), cover: Some(None), ..Default::default() }).unwrap();
        assert!(library::embedded_cover(&f).is_none(), "{src}: sin portada");
        assert_eq!(library::read_track(&f, 0, 0.0).year, 0, "{src}");
    }
    let bad = dir.join("malo.mp3");
    std::fs::write(&bad, b"esto no es audio").unwrap();
    assert!(tags::apply(&bad, &Edit { title: Some("x".into()), ..Default::default() }).is_err());
    assert_eq!(std::fs::read(&bad).unwrap(), b"esto no es audio");
    assert!(!tags::can_edit("a.wma"));
    assert_eq!(std::fs::read_dir(&dir).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().ends_with("fudaastra-tmp")).count(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}
