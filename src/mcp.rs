use super::*;
use std::io::{BufRead, Read};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use tiny_http::{Header, Method, Request, Response as Reply};
const LIMIT: u64 = 1024 * 1024;
const ADDRESS: &str = "127.0.0.1:47681";

fn tools() -> V {
    let vector = json!({"type":"array","minItems":3,"maxItems":3,"items":{"type":"integer"}});
    let paint = json!({"type":"integer","minimum":0,"maximum":55});
    let build = json!({"type":"object","additionalProperties":false,"required":["name","blocks"],"properties":{
    "name":{"type":"string","minLength":1,"maxLength":64},
    "blocks":{"type":"array","minItems":1,"maxItems":700,"items":{"type":"object","required":["block","position"],"additionalProperties":false,"properties":{
    "block":{"type":"string","description":"Exact catalog name or GUID"},
    "position":vector,"rotation":vector,"primary":paint,"secondary":paint
    }}}}});
    let hints = |read: bool| json!({"readOnlyHint":read,"destructiveHint":false,"idempotentHint":read,"openWorldHint":false});
    json!({"tools":[
    {"name":"search_blocks","description":"Search Trailmakers block names. Returns inclusive local grid bounds, palette and attachment ports [2x,2y,2z,dx,dy,dz] per subpart. Match opposite normals at the same doubled position. Page by 12.","annotations":hints(true),"inputSchema":{"type":"object","properties":{"query":{"type":"string"},"offset":{"type":"integer","minimum":0}},"required":["query"],"additionalProperties":false}},
    {"name":"validate_build","description":"Check a complete design for catalog, complexity, overlapping bounding boxes and connectivity. Zero-based indices. Positions XYZ in studs, Y up, within ±256. Optional XYZ rotations in degrees (multiples of 90), paint by palette index. No files written.","inputSchema":build,"annotations":hints(true)},
    {"name":"create_build","description":"Save one validated design as a new Trailmakers blueprint PNG on this PC. Pass the same complete design as validate_build. Uses template controls. Repeated calls create additional copies.","inputSchema":build,"annotations":hints(false)}
    ]})
}

struct Service {
    cat: Catalog,
    dir: PathBuf,
    active: Option<Arc<AtomicBool>>,
}
impl Service {
    fn call(&self, name: &str, args: &V) -> Result<V> {
        if name == "search_blocks" {
            let q = args["query"].as_str().context("Expected query")?;
            ensure!(q.len() <= 128, "Query too long");
            return Ok(self
                .cat
                .search(q, args["offset"].as_u64().unwrap_or(0) as usize));
        }
        ensure!(
            matches!(name, "validate_build" | "create_build"),
            "Unknown tool"
        );
        let title = args["name"].as_str().context("Expected name")?.trim();
        ensure!(
            (1..=64).contains(&title.chars().count()) && !title.chars().any(char::is_control),
            "Use a printable name of 1–64 characters"
        );
        let blocks = args["blocks"].as_array().context("Expected blocks array")?;
        ensure!(blocks.len() <= 700, "At most 700 blocks");
        let (graph, cost, pixels) = self.cat.assemble(args["blocks"].clone())?;
        let data = FileData::blank(pixels).encode(&graph.raw(), title, None)?;
        let mut result = json!({"valid":true,"blocks":blocks.len(),"complexity":cost,"name":title});
        if name == "create_build" {
            if let Some(active) = &self.active {
                let approved=rfd::MessageDialog::new().set_title("Gridshift MCP")
 .set_description(format!("Save a new Trailmakers blueprint?\n\n{title}\n{} blocks · {cost} complexity",blocks.len()))
 .set_buttons(rfd::MessageButtons::YesNo).show()==rfd::MessageDialogResult::Yes;
                ensure!(approved && active.load(Ordering::Acquire), "Save cancelled");
            }
            fs::create_dir_all(&self.dir)?;
            let path = new_png_path(&self.dir, title)?;
            save(&path, &data)?;
            result["filename"] = json!(path.file_name().unwrap().to_string_lossy());
        }
        Ok(result)
    }
    fn dispatch(&self, r: V) -> Option<V> {
        let id = &r["id"];
        let error = |code, message| {
            Some(json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}}))
        };
        if r["jsonrpc"] != "2.0" || !r["method"].is_string() {
            return error(-32600, "Invalid request");
        }
        if r.get("id").is_none() {
            return None;
        }
        let p = &r["params"];
        let result = match r["method"].as_str()? {
            "initialize" => {
                let version = match p["protocolVersion"].as_str() {
                    Some(v @ ("2024-11-05" | "2025-03-26" | "2025-06-18")) => v,
                    _ => "2025-11-25",
                };
                json!({"protocolVersion":version,"capabilities":{"tools":{}},"serverInfo":{"name":"gridshift","version":env!("CARGO_PKG_VERSION")},"instructions":"Look up block dimensions first, validate the entire design, then create once. Example: Seat at [0,0,0], Block 1x2 at [0,-1,0]."})
            }
            "ping" => json!({}),
            "tools/list" => tools(),
            "tools/call" => {
                let Some(name) = p["name"].as_str() else {
                    return error(-32602, "Missing tool name");
                };
                let (failed, msg) = match self.call(name, &p["arguments"]) {
                    Ok(v) => (false, v.to_string()),
                    Err(e) => (true, format!("{e:#}")),
                };
                json!({"isError":failed,"content":[{"type":"text","text":msg}]})
            }
            _ => return error(-32601, "Method not found"),
        };
        Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
    }
    fn handle(&self, data: &[u8]) -> Option<V> {
        match serde_json::from_slice(data) {
            Ok(v) => self.dispatch(v),
            Err(_) => Some(
                json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}}),
            ),
        }
    }
}

pub fn stdio() -> Result<()> {
    let api = Service {
        cat: Catalog::load(),
        dir: folder(),
        active: None,
    };
    let mut input = std::io::stdin().lock();
    let mut out = std::io::stdout().lock();
    loop {
        let mut line = Vec::new();
        if input
            .by_ref()
            .take(LIMIT + 1)
            .read_until(b'\n', &mut line)?
            == 0
        {
            break;
        }
        ensure!(line.len() <= LIMIT as usize, "Message too large");
        if let Some(v) = api.handle(&line) {
            writeln!(out, "{v}")?;
            out.flush()?
        }
    }
    Ok(())
}

fn http(api: &Service, mut req: Request) -> std::io::Result<()> {
    let header = |key: &str| {
        req.headers()
            .iter()
            .find(|h| h.field.as_str().as_str().eq_ignore_ascii_case(key))
            .map(|h| h.value.as_str())
    };
    if !matches!(header("Host"), Some(ADDRESS | "localhost:47681")) || header("Origin").is_some() {
        return req.respond(Reply::empty(403));
    }
    if req.url() != "/mcp" {
        return req.respond(Reply::empty(404));
    }
    if req.method() != &Method::Post {
        return req.respond(Reply::empty(405));
    }
    if header("Content-Type").and_then(|s| s.split(';').next()) != Some("application/json") {
        return req.respond(Reply::empty(415));
    }
    let mut data = Vec::new();
    req.as_reader().take(LIMIT + 1).read_to_end(&mut data)?;
    if data.len() > LIMIT as usize {
        return req.respond(Reply::empty(413));
    }
    match api.handle(&data) {
        Some(v) => req.respond(
            Reply::from_string(v.to_string())
                .with_header(Header::from_bytes("Content-Type", "application/json").unwrap()),
        ),
        None => req.respond(Reply::empty(202)),
    }
}

pub struct Server(Arc<AtomicBool>);
impl Drop for Server {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release)
    }
}
impl Server {
    fn start() -> Result<Self> {
        let server = tiny_http::Server::http(ADDRESS).map_err(|e| anyhow::anyhow!("{e}"))?;
        let active = Arc::new(AtomicBool::new(true));
        let token = Self(active.clone());
        std::thread::spawn(move || {
            let api = Service {
                cat: Catalog::load(),
                dir: folder(),
                active: Some(active.clone()),
            };
            while active.load(Ordering::Acquire) {
                match server.recv_timeout(std::time::Duration::from_millis(100)) {
                    Ok(Some(r)) if active.load(Ordering::Acquire) => {
                        let _ = http(&api, r);
                    }
                    Ok(_) => continue,
                    Err(_) => break,
                }
            }
        });
        Ok(token)
    }
}
pub fn control(server: &mut Option<Server>, op: &str) -> V {
    let mut error = None;
    match op {
        "mcpStart" if server.is_none() => match Server::start() {
            Ok(s) => *server = Some(s),
            Err(e) => error = Some(e.to_string()),
        },
        "mcpStop" => *server = None,
        _ => {}
    }
    json!({"mcp":{"running":server.is_some(),"error":error}})
}

#[test]
fn build_round_trip() -> Result<()> {
    let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    let api = Service {
        cat: Catalog::load(),
        dir: dir.clone(),
        active: None,
    };
    let mut spec = json!({"name":"Starter","blocks":[{"block":"Seat","position":[0,0,0]},{"block":"Block 1x2","position":[0,-1,0],"primary":5}]});
    api.call("validate_build", &spec)?;
    assert!(!dir.exists());
    let first = api.call("create_build", &spec)?;
    assert_ne!(first, api.call("create_build", &spec)?);
    let (_, msg) = FileData::load(&fs::read(dir.join("Starter.png"))?)?;
    let graph = Graph::parse(msg)?;
    assert_eq!(graph.raw().0.iter().filter(|f| f.0 == 1).count(), 2);
    assert_eq!(graph.raw().nums(2)?.len(), 2);
    for y in [0, -3] {
        spec["blocks"][1]["position"][1] = json!(y);
        assert!(api.call("create_build", &spec).is_err());
    }
    fs::remove_dir_all(dir)?;
    Ok(())
}

#[test]
fn http_discovery() -> Result<()> {
    let listener = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let addr = listener.server_addr().to_ip().unwrap();
    let api = Service {
        cat: Catalog::load(),
        dir: std::env::temp_dir(),
        active: None,
    };
    for (origin, status) in [("", 200), ("Origin: https://example.com\r\n", 403)] {
        let mut client = std::net::TcpStream::connect(addr)?;
        client.set_read_timeout(Some(std::time::Duration::from_secs(5)))?;
        let body = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;
        write!(
            client,
            "POST /mcp HTTP/1.1\r\nHost: {ADDRESS}\r\n{origin}Connection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        )?;
        http(&api, listener.recv()?)?;
        let mut response = String::new();
        client.read_to_string(&mut response)?;
        assert!(response.starts_with(&format!("HTTP/1.1 {status} ")));
        if status == 200 {
            assert!(response.contains("create_build"));
        }
    }
    Ok(())
}
