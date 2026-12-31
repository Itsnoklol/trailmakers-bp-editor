#![windows_subsystem = "windows"]
mod codec;
mod mcp;
mod model;
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use codec::*;
use model::*;
use serde_json::{Value as V, json};
use std::{
    borrow::Cow,
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use tao::{
    dpi::LogicalSize,
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder},
    window::{Theme, WindowBuilder},
};
use wry::{WebContext, WebViewBuilder, http::Response};
fn local() -> PathBuf {
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("Gridshift")
}
fn folder() -> PathBuf {
    PathBuf::from(std::env::var_os("USERPROFILE").unwrap())
        .join("Documents")
        .join("TrailMakers")
        .join("Blueprints")
}
fn library(path: &Path, files: &mut Vec<PathBuf>, dirs: &mut Vec<PathBuf>) {
    if let Ok(entries) = fs::read_dir(path) {
        for f in entries.flatten() {
            let p = f.path();
            if p.is_symlink() {
                continue;
            }
            if p.is_dir() {
                dirs.push(p.clone());
                library(&p, files, dirs)
            } else if p.extension().is_some_and(|s| s.eq_ignore_ascii_case("png")) {
                files.push(p)
            }
        }
    }
}
fn scan() -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut dirs = vec![];
    let mut files = vec![];
    library(&folder(), &mut files, &mut dirs);
    files.sort_by_cached_key(|f| {
        std::cmp::Reverse(f.metadata().ok().and_then(|m| m.modified().ok()))
    });
    dirs.sort_by_cached_key(|d| d.to_string_lossy().to_lowercase());
    (files, dirs)
}
struct Doc {
    file: FileData,
    graph: Graph,
    path: PathBuf,
    undo: Vec<Graph>,
    redo: Vec<Graph>,
    dirty: bool,
}
impl Doc {
    fn open(p: PathBuf) -> Result<Self> {
        ensure!(p.metadata()?.len() < 32_000_000, "File is too large");
        let (file, g) = FileData::load(&fs::read(&p)?)?;
        Ok(Self {
            graph: Graph::parse(g)?,
            file,
            path: p,
            undo: vec![],
            redo: vec![],
            dirty: false,
        })
    }
    fn view(&self, c: &Catalog, fresh: bool) -> Result<V> {
        let mut v = self.graph.view(c)?;
        v["fresh"] = json!(fresh);
        v["dirty"] = json!(self.dirty);
        v["undo"] = json!(self.undo.len());
        v["redo"] = json!(self.redo.len());
        if fresh {
            v["title"] = json!(self.file.meta.text(1));
            v["filename"] = json!(self.path.file_name().unwrap_or_default().to_string_lossy());
            v["width"] = json!(self.file.w);
            v["height"] = json!(self.file.h)
        }
        Ok(v)
    }
    fn export(&self, title: &str, image: Option<Vec<u8>>, dir: &Path) -> Result<Vec<u8>> {
        self.file
            .encode_for_library(&self.graph.raw(), title, image, dir)
    }
}
fn save(path: &Path, data: &[u8]) -> Result<()> {
    ensure!(
        path.extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("png")),
        "Choose a .png file"
    );
    let mut out = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .context("Choose a new file name. Existing files are never overwritten.")?;
    out.write_all(data)?;
    out.sync_all()?;
    Ok(())
}
fn new_png_path(dir: &Path, title: &str) -> Result<PathBuf> {
    let filtered: String = title
        .chars()
        .filter(|c| c.is_alphanumeric() || " -_#".contains(*c))
        .take(80)
        .collect();
    let mut stem = filtered.trim().to_owned();
    if stem.is_empty() {
        stem = "Blueprint".into()
    }
    let upper = stem.to_ascii_uppercase();
    if matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((upper.starts_with("COM") || upper.starts_with("LPT")) && upper.len() == 4)
    {
        stem.insert_str(0, "Blueprint - ")
    }
    for i in 1..=99999 {
        let file = if i == 1 {
            format!("{stem}.png")
        } else {
            format!("{stem} ({i}).png")
        };
        let path = dir.join(file);
        if !path.try_exists()? {
            return Ok(path);
        }
    }
    anyhow::bail!("Choose a different blueprint name")
}
fn discard() -> bool {
    rfd::MessageDialog::new()
        .set_title("Gridshift")
        .set_description("Discard unsaved blueprint edits?")
        .set_buttons(rfd::MessageButtons::YesNo)
        .show()
        == rfd::MessageDialogResult::Yes
}
struct App {
    doc: Option<Doc>,
    cat: Catalog,
    files: Vec<PathBuf>,
    epoch: usize,
    arg: Option<PathBuf>,
    dirty: bool,
}
impl App {
    fn unsaved(&self) -> bool {
        self.dirty || self.doc.as_ref().is_some_and(|d| d.dirty)
    }
    fn open(&mut self, p: PathBuf) -> Result<V> {
        if self.unsaved() && !discard() {
            return Ok(V::Null);
        }
        let doc = Doc::open(p)?;
        let v = doc.view(&self.cat, true)?;

        self.doc = Some(doc);
        self.dirty = false;
        Ok(v)
    }
    fn command(&mut self, v: V) -> Result<V> {
        let op = v["op"].as_str().context("Missing command")?;
        match op {
            "ready" => {
                let data = json!({"weapons":serde_json::from_str::<V>(model::volley::PROFILES)?,"choices":self.cat.choices(),"palette":self.cat.palette,"actions":self.cat.actions,"folder":folder().to_string_lossy()});
                return Ok(data);
            }
            "start" => {
                if let Some(p) = self.arg.take() {
                    return self.open(p);
                }
                return self.command(json!({"op":"library"}));
            }
            "library" => {
                let (list, dirs) = scan();
                self.files = list;
                self.epoch += 1;
                let root = folder();
                let folders: Vec<_> = dirs
                    .iter()
                    .map(|p| p.strip_prefix(&root).unwrap_or(p).to_string_lossy())
                    .collect();
                let files: Vec<_> = self
                    .files
                    .iter()
                    .map(|p| {
                        p.strip_prefix(&root)
                            .unwrap_or(p)
                            .to_string_lossy()
                            .to_string()
                    })
                    .collect();
                return Ok(json!({"files":files,"folders":folders,"epoch":self.epoch}));
            }
            "thumb" => {
                let epoch = v["epoch"].as_u64().unwrap_or_default() as usize;
                if epoch != self.epoch {
                    return Ok(V::Null);
                }
                let mut thumbs = vec![];
                for idx in v["indexes"]
                    .as_array()
                    .context("Expected indexes")?
                    .iter()
                    .take(10)
                {
                    if let Some(p) = idx.as_u64().and_then(|i| self.files.get(i as usize)) {
                        let data = if p.metadata().is_ok_and(|m| m.len() <= 8_000_000) {
                            fs::read(p).ok().map(|d| B64.encode(d))
                        } else {
                            None
                        };
                        thumbs.push(json!([idx, data]));
                    }
                }
                return Ok(json!({"thumbs":thumbs,"epoch":epoch}));
            }

            "open" => {
                let p = if let Some(i) = v["index"].as_u64() {
                    self.files
                        .get(i as usize)
                        .context("Refresh the library")?
                        .clone()
                } else {
                    let Some(p) = rfd::FileDialog::new()
                        .set_directory(folder())
                        .add_filter("Trailmakers PNG", &["png"])
                        .pick_file()
                    else {
                        return Ok(V::Null);
                    };
                    p
                };
                return self.open(p);
            }
            "newBuild" => {
                if self.unsaved() && !discard() {
                    return Ok(V::Null);
                }
                let (graph, _, px) = self.cat.assemble(json!([v["part"]]))?;
                let doc = Doc {
                    graph,
                    file: FileData::blank(px),
                    path: "Untitled.png".into(),
                    undo: vec![],
                    redo: vec![],
                    dirty: true,
                };
                let view = doc.view(&self.cat, true)?;
                self.doc = Some(doc);
                self.dirty = false;
                return Ok(view);
            }
            "pending" => {
                self.dirty = v["value"] == true;
                return Ok(V::Null);
            }
            _ => {}
        }
        let doc = self.doc.as_mut().context("Open a blueprint first")?;
        match op {
            "previewPlace" => {
                return Ok(
                    json!({"placement":self.cat.placement_preview(&doc.graph,&v).unwrap_or_else(|e|json!({"error":e.to_string()})),"request":v["request"]}),
                );
            }
            "previewDrag" => {
                let plan = doc
                    .graph
                    .clone()
                    .drag(&self.cat, &v)
                    .unwrap_or_else(|e| json!({"error":e.to_string()}));
                return Ok(json!({"dragPlan":plan,"request":v["request"]}));
            }
            "previewVolley" => {
                return Ok(
                    json!({"request":v["request"],"plan":doc.graph.volley(&v).unwrap_or_else(|e|json!({"error":e.to_string()}))}),
                );
            }
            "export" | "helper" => {
                let helper = op == "helper";
                let title = v["title"].as_str().unwrap_or("").trim();
                ensure!(
                    !title.is_empty() && title.len() < 512,
                    "Enter a blueprint name"
                );
                let dir = folder();
                fs::create_dir_all(&dir)
                    .context("Could not open the Trailmakers Blueprints folder")?;
                let suggested = new_png_path(&dir, title)?;
                let p = if v["saveAs"] == true {
                    let Some(path) = rfd::FileDialog::new()
                        .set_directory(&dir)
                        .add_filter("Trailmakers PNG", &["png"])
                        .set_file_name(suggested.file_name().unwrap().to_string_lossy())
                        .save_file()
                    else {
                        return Ok(V::Null);
                    };
                    path
                } else {
                    suggested
                };
                let image = if let Some(s) = v["image"].as_str() {
                    let (w, h, px) = picture(&B64.decode(s)?)?;
                    ensure!(
                        w == doc.file.w && h == doc.file.h,
                        "Thumbnail size mismatch"
                    );
                    Some(px)
                } else {
                    None
                };
                let out = if helper {
                    let n = v["hinges"].as_u64().unwrap_or(1);
                    let g = doc.graph.seat(&self.cat, n as usize)?;
                    doc.file.encode_for_library(
                        &g.raw(),
                        title,
                        Some(vec![0; doc.file.pixels.len()]),
                        &dir,
                    )?
                } else {
                    let image = match image {
                        None if doc.path.is_relative() => Some(self.cat.thumbnail(&doc.graph)?),
                        other => other,
                    };
                    doc.export(title, image, &dir)?
                };
                save(&p, &out)?;
                if !helper {
                    doc.dirty = false;
                    self.dirty = false
                }
                return Ok(json!({"saved":p.to_string_lossy(),"helper":helper,"title":title}));
            }
            "undo" => {
                let old = doc.undo.pop().context("No earlier change")?;
                doc.redo.push(std::mem::replace(&mut doc.graph, old))
            }
            "redo" => {
                let old = doc.redo.pop().context("No later change")?;
                doc.undo.push(std::mem::replace(&mut doc.graph, old))
            }
            _ => {
                let mut next = doc.graph.clone();
                next.edit(&self.cat, &v)?;
                doc.undo.push(std::mem::replace(&mut doc.graph, next));
                doc.redo.clear();
                if doc.undo.len() > 60 {
                    doc.undo.remove(0);
                }
            }
        }
        doc.dirty = true;
        let mut result = doc.view(&self.cat, false)?;
        result["operation"] = json!(op);
        Ok(result)
    }
}
fn resource(path: &str) -> (&'static str, Cow<'static, [u8]>) {
    macro_rules! asset {
        ($mime:expr,$file:literal) => {
            (
                $mime,
                Cow::Borrowed(&include_bytes!(concat!("../ui/", $file))[..]),
            )
        };
    }
    match path {
        "/" | "/index.html" => asset!("text/html; charset=utf-8", "index.html"),
        "/style.css" => asset!("text/css", "style.css"),
        "/app.js" => asset!("text/javascript", "app.js"),
        "/scene.js" => asset!("text/javascript", "scene.js"),
        "/three.module.min.js" => asset!("text/javascript", "three.module.min.js"),
        "/OrbitControls.js" => asset!("text/javascript", "OrbitControls.js"),
        "/RoomEnvironment.js" => asset!("text/javascript", "RoomEnvironment.js"),
        _ => {
            if let Some(k) = path.strip_prefix("/models/") {
                if k == "index.json"
                    || (k.ends_with(".bin")
                        && k.len() < 80
                        && k.bytes()
                            .all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c)))
                {
                    if let Ok(bytes) = fs::read(local().join("models").join(k)) {
                        return ("application/octet-stream", Cow::Owned(bytes));
                    }
                }
            }
            ("text/plain", Cow::Borrowed(&[]))
        }
    }
}
enum Command {
    Input(String),
    Drop(PathBuf),
    Metadata(usize, Vec<V>),
}
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.first().is_some_and(|s| s == "--mcp") {
        return mcp::stdio();
    }
    let mut server = None;
    let mut app = App {
        doc: None,
        epoch: 0,
        files: vec![],
        cat: Catalog::load(),
        arg: args.first().map(PathBuf::from),
        dirty: false,
    };
    let event_loop = EventLoopBuilder::<Command>::with_user_event().build();
    let ipc = event_loop.create_proxy();
    let drag = ipc.clone();
    let result = ipc.clone();
    let epoch = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let window = WindowBuilder::new()
        .with_title("Gridshift   /   Trailmakers Blueprint Editor")
        .with_theme(Some(Theme::Dark))
        .with_inner_size(LogicalSize::new(1440., 900.))
        .with_min_inner_size(LogicalSize::new(1000., 650.))
        .with_maximized(true)
        .build(&event_loop)?;
    let mut ctx = WebContext::new(Some(local().join("RustView")));
    let view = WebViewBuilder::new_with_web_context(&mut ctx)
        .with_background_color((18, 18, 19, 255))
        .with_custom_protocol("gridshift".into(), move |_, req| {
            let (mime, data) = resource(req.uri().path());
            Response::builder()
                .header("Content-Type", mime)
                .header("Cache-Control", "no-store")
                .status(if data.is_empty() { 404 } else { 200 })
                .body(data)
                .unwrap()
        })
        .with_ipc_handler(move |req| {
            let _ = ipc.send_event(Command::Input(req.body().clone()));
        })
        .with_drag_drop_handler(move |e| {
            if let wry::DragDropEvent::Drop { paths, .. } = e {
                if let Some(p) = paths.first() {
                    let _ = drag.send_event(Command::Drop(p.clone()));
                }
            }
            true
        })
        .with_url("gridshift://localhost/index.html")
        .build(&window)?;
    event_loop.run(move |ev, _, flow| {
        *flow = ControlFlow::Wait;
        match ev {
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                if !app.unsaved() || discard() {
                    *flow = ControlFlow::Exit
                }
            }
            Event::UserEvent(cmd) => {
                let r = match cmd {
                    Command::Metadata(seq, items) => {
                        if seq != app.epoch {
                            return;
                        }
                        Ok(json!({"details":items,"epoch":seq}))
                    }
                    Command::Drop(path) => app.open(path),
                    Command::Input(s) => serde_json::from_str::<V>(&s)
                        .map_err(Into::into)
                        .and_then(|v| match v["op"].as_str() {
                            Some(op @ ("mcpStart" | "mcpStop" | "mcpStatus")) => {
                                Ok(mcp::control(&mut server, op))
                            }
                            _ => app.command(v),
                        }),
                };
                let out = r.unwrap_or_else(|e| json!({"error":format!("{e:#}")}));
                if out.get("files").is_some() {
                    use std::sync::atomic::Ordering;
                    let seq = app.epoch;
                    epoch.store(seq, Ordering::Relaxed);
                    let guard = epoch.clone();
                    let proxy = result.clone();
                    let files = app.files.clone();
                    std::thread::spawn(move || {
                        let mut batch = vec![];
                        for (i, p) in files.iter().enumerate() {
                            if guard.load(Ordering::Relaxed) != seq {
                                return;
                            }
                            let item = std::panic::catch_unwind(|| {
                                if p.metadata().is_ok_and(|m| m.len() < 32_000_000) {
                                    if let Ok((file, raw)) = fs::read(p)
                                        .map_err(anyhow::Error::from)
                                        .and_then(|b| FileData::load(&b))
                                    {
                                        let name = file.meta.text(1);
                                        let count = raw
                                            .0
                                            .iter()
                                            .filter(|f| f.0 == 1)
                                            .enumerate()
                                            .filter(|(i, f)| {
                                                Msg::read(&f.2).is_ok_and(|n| {
                                                    n.int(4) == -1 || n.int(4) == *i as i32
                                                })
                                            })
                                            .count();
                                        return json!([i, name, count]);
                                    }
                                }
                                json!([i, null, 0])
                            })
                            .unwrap_or_else(|_| json!([i, null, 0]));
                            batch.push(item);
                            if batch.len() >= 12 || i + 1 == files.len() {
                                if proxy
                                    .send_event(Command::Metadata(seq, std::mem::take(&mut batch)))
                                    .is_err()
                                {
                                    return;
                                }
                            }
                        }
                    });
                }

                let _ = view.evaluate_script(&format!("window.receive({out})"));
            }
            _ => {}
        }
    })
}
