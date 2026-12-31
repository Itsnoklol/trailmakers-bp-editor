use anyhow::{Context, Result, bail, ensure};
use lz4_flex::frame::*;
use std::io::{Cursor, Read, Write};
use uuid::Uuid;
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Msg(pub Vec<(u32, u8, Vec<u8>)>);
fn put(mut n: u64, out: &mut Vec<u8>) {
    while n >= 128 {
        out.push(n as u8 | 128);
        n >>= 7
    }
    out.push(n as u8)
}
fn take(b: &mut &[u8]) -> Result<u64> {
    let mut n = 0;
    for i in 0..10 {
        let (&v, t) = b.split_first().context("Incomplete number")?;
        *b = t;
        n |= ((v & 127) as u64) << (7 * i);
        if v < 128 {
            return Ok(n);
        }
    }
    bail!("Invalid protobuf integer")
}
impl Msg {
    pub fn read(mut b: &[u8]) -> Result<Self> {
        let mut data = vec![];
        while !b.is_empty() {
            let k = take(&mut b)?;
            let w = (k & 7) as u8;
            ensure!(
                k >= 8 && k <= u32::MAX as u64 && data.len() < 500000,
                "Invalid blueprint field"
            );
            let len = match w {
                0 => {
                    let mut t = b;
                    take(&mut t)?;
                    b.len() - t.len()
                }
                1 => 8,
                2 => take(&mut b)? as usize,
                5 => 4,
                _ => bail!("Unknown protobuf field"),
            };
            ensure!(len <= b.len(), "Truncated field");
            data.push(((k >> 3) as u32, w, b[..len].to_vec()));
            b = &b[len..];
        }
        Ok(Self(data))
    }
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = vec![];
        for (k, w, b) in &self.0 {
            put((*k as u64) * 8 + *w as u64, &mut out);
            if *w == 2 {
                put(b.len() as u64, &mut out)
            }
            out.extend(b)
        }
        out
    }
    pub fn raw(&self, k: u32) -> &[u8] {
        self.0
            .iter()
            .find(|f| f.0 == k)
            .map(|f| f.2.as_slice())
            .unwrap_or_default()
    }
    pub fn has(&self, k: u32) -> bool {
        self.0.iter().any(|f| f.0 == k)
    }
    pub fn int(&self, k: u32) -> i32 {
        take(&mut self.raw(k)).unwrap_or_default() as i32
    }
    pub fn nums(&self, k: u32) -> Result<Vec<i32>> {
        let mut v = vec![];
        for f in &self.0 {
            if f.0 == k {
                let mut b = f.2.as_slice();
                while !b.is_empty() {
                    v.push(take(&mut b)? as i32)
                }
            }
        }
        Ok(v)
    }
    pub fn float(&self, k: u32) -> Option<f32> {
        Some(f32::from_le_bytes(self.raw(k).try_into().ok()?)).filter(|n| n.is_finite())
    }
    pub fn sub(&self, k: u32) -> Result<Self> {
        Self::read(self.raw(k))
    }
    pub fn text(&self, k: u32) -> String {
        String::from_utf8_lossy(self.raw(k)).to_string()
    }
    pub fn del(&mut self, k: u32) {
        self.0.retain(|f| f.0 != k)
    }
    pub fn set(&mut self, k: u32, w: u8, b: Vec<u8>) {
        if let Some(f) = self.0.iter_mut().find(|f| f.0 == k) {
            *f = (k, w, b)
        } else {
            let p = self.0.iter().position(|f| f.0 > k).unwrap_or(self.0.len());
            self.0.insert(p, (k, w, b))
        }
    }
    pub fn msg(&mut self, k: u32, b: &Self) {
        self.set(k, 2, b.bytes())
    }
    pub fn num(&mut self, k: u32, n: i32) {
        let mut v = vec![];
        put(n as u64, &mut v);
        self.set(k, 0, v)
    }
    pub fn push_num(&mut self, k: u32, n: i32) {
        let mut v = vec![];
        put(n as u64, &mut v);
        self.0.push((k, 0, v))
    }
    pub fn real(&mut self, k: u32, n: f32) {
        self.set(k, 5, n.to_le_bytes().to_vec())
    }
    pub fn vec(&self, k: u32) -> Result<[i32; 3]> {
        let m = self.sub(k)?;
        Ok([m.int(1), m.int(2), m.int(3)])
    }
    pub fn setvec(&mut self, k: u32, p: [i32; 3]) {
        let mut v = Self::default();
        for (i, n) in p.into_iter().enumerate() {
            if n != 0 {
                v.num(i as u32 + 1, n)
            }
        }
        self.msg(k, &v)
    }
}
fn unsmaz(mut b: &[u8]) -> Result<Vec<u8>> {
    let table: serde_json::Value =
        serde_json::from_str(include_str!("../Data/smaz_codebook.json"))?;
    let mut out = vec![];
    while !b.is_empty() {
        let c = b[0];
        b = &b[1..];
        if c < 254 {
            out.extend(
                table[c.to_string()]
                    .as_str()
                    .context("Missing code")?
                    .chars()
                    .map(|x| x as u8),
            )
        } else {
            let n = if c == 254 {
                1
            } else {
                let (&n, t) = b.split_first().context("Short metadata")?;
                b = t;
                n as usize
            };
            ensure!(n <= b.len(), "Short metadata");
            out.extend(&b[..n]);
            b = &b[n..]
        }
    }
    Ok(out)
}
fn smaz(b: &[u8]) -> Vec<u8> {
    let mut out = vec![];
    for part in b.chunks(250) {
        out.extend([255, part.len() as u8]);
        out.extend(part)
    }
    out
}
pub struct FileData {
    pub w: u32,
    pub h: u32,
    pub pixels: Vec<u8>,
    header: Msg,
    pub ident: Msg,
    pub meta: Msg,
}
fn carriers(px: &[u8], w: usize) -> impl Iterator<Item = usize> + '_ {
    let n = px.len() / 4;
    (0..n - 1)
        .map(move |i| 4 * (n - w - i / w * w + i % w))
        .filter(|i| px[i + 3] == 0)
}
pub fn picture(data: &[u8]) -> Result<(u32, u32, Vec<u8>)> {
    let mut decoder = png::Decoder::new(Cursor::new(data));
    decoder.set_transformations(
        png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
    );
    let mut r = decoder.read_info()?;
    let size = r.output_buffer_size().context("Picture too large")?;
    ensure!(size <= 32 * 1024 * 1024, "Picture too large");
    let mut px = vec![0; size];
    let info = r.next_frame(&mut px)?;
    ensure!(
        info.color_type == png::ColorType::Rgba,
        "Use a Trailmakers RGBA PNG"
    );
    Ok((info.width, info.height, px))
}
fn native_save(dir: &std::path::Path) -> Option<(FileData, Msg)> {
    let autosave = dir.parent()?.join("autosave");
    for (folder, kind) in [(autosave.as_path(), 6), (dir, 2)] {
        let Ok(entries) = std::fs::read_dir(folder) else {
            continue;
        };
        let mut files: Vec<_> = entries
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                let stamp = path.file_stem()?.to_str()?.strip_prefix("Blueprint_")?;
                if stamp.len() != 18
                    || !stamp.bytes().all(|b| b.is_ascii_digit())
                    || path.extension()? != "png"
                    || !entry.file_type().ok()?.is_file()
                {
                    return None;
                }
                Some((stamp.to_owned(), path))
            })
            .collect();
        files.sort_unstable_by(|a, b| b.0.cmp(&a.0));
        for (_, path) in files.into_iter().take(8) {
            if !path.metadata().is_ok_and(|m| m.len() <= 32_000_000) {
                continue;
            }
            let Ok(bytes) = std::fs::read(path) else {
                continue;
            };
            let Ok((file, raw)) = FileData::load(&bytes) else {
                continue;
            };
            if file.ident.int(1) == kind
                && file.header.int(1) == 1
                && raw.int(7) > 0
                && raw.sub(8).is_ok_and(|v| v.int(1) > 0 && v.int(4) > 0)
                && (kind != 6 || (4..=6).all(|k| !file.meta.raw(k).is_empty()))
            {
                return Some((file, raw));
            }
        }
    }
    None
}
impl FileData {
    pub fn blank(pixels: Vec<u8>) -> Self {
        let mut header = Msg::default();
        header.num(1, 1);
        Self {
            w: 512,
            h: 512,
            pixels,
            header,
            ident: Msg::default(),
            meta: Msg::default(),
        }
    }
    pub fn load(data: &[u8]) -> Result<(Self, Msg)> {
        let (w, h, pixels) = picture(data)?;
        let p = w as usize * 4 - 4;
        let len =
            u32::from_le_bytes([pixels[p + 3], pixels[p], pixels[p + 1], pixels[p + 2]]) as usize;
        ensure!(
            (1..=1048576).contains(&len),
            "No Trailmakers data found. Use an original blueprint PNG."
        );
        let stream: Vec<u8> = carriers(&pixels, w as usize)
            .flat_map(|i| pixels[i..i + 3].iter().copied())
            .collect();
        let head = stream.get(..len).context("Short header")?;
        let header = match head[0] {
            8 => Msg::read(&head[1..])?,
            0 => {
                let e = head
                    .iter()
                    .rposition(|v| *v == 11)
                    .context("Legacy header")?;
                ensure!(e >= 12, "Legacy header too short");
                let mut h = Msg::default();
                h.num(1, 1);
                for p in (0..e.saturating_sub(17)).rev() {
                    if head[p] == 6 && p + 6 + head[p + 5] as usize == e - 12 {
                        h.set(2, 2, head[p + 6..e - 12].to_vec());
                        break;
                    }
                }
                for k in 0..3 {
                    let i = e - 12 + k * 4;
                    h.num(k as u32 + 3, i32::from_le_bytes(head[i..i + 4].try_into()?))
                }
                h
            }
            _ => bail!("Unrecognized blueprint version"),
        };
        let mut pos = len.div_ceil(3) * 3;
        let mut next = |k| -> Result<&[u8]> {
            let size = usize::try_from(header.int(k))?;
            let part = stream.get(pos..pos + size).context("Truncated blueprint")?;
            pos += size;
            Ok(part)
        };
        let mut raw = vec![];
        FrameDecoder::new(next(3)?)
            .take(16_777_216)
            .read_to_end(&mut raw)?;
        let ident = Msg::read(next(4)?)?;
        let meta = Msg::read(&unsmaz(next(5)?)?)?;
        let graph = Msg::read(&raw)?;
        Ok((
            Self {
                w,
                h,
                pixels,
                header,
                ident,
                meta,
            },
            graph,
        ))
    }
    // Only seed new and early Gridshift builds. A normal edit retains its original attribution.
    pub fn encode_for_library(
        &self,
        graph: &Msg,
        title: &str,
        image: Option<Vec<u8>>,
        dir: &std::path::Path,
    ) -> Result<Vec<u8>> {
        let incomplete =
            !graph.has(8) && !self.header.has(2) && self.meta.0.iter().all(|f| f.0 == 1);
        if !incomplete {
            return self.encode(graph, title, image);
        }
        let mut structure = graph.clone();
        let mut entry = Self {
            w: self.w,
            h: self.h,
            pixels: self.pixels.clone(),
            header: self.header.clone(),
            ident: self.ident.clone(),
            meta: self.meta.clone(),
        };
        entry.seed_metadata(&mut structure, native_save(dir));
        entry.encode(&structure, title, image)
    }
    fn seed_metadata(&mut self, structure: &mut Msg, sample: Option<(Self, Msg)>) {
        self.header.num(1, 1);
        self.header.set(2, 2, vec![b' '; 12]);
        for field in 2..=6 {
            self.meta.set(field, 2, vec![])
        }
        // Fallback for an empty library: Trailmakers 2.6.2, build 520937.
        let mut version = Msg::default();
        for (i, n) in [2, 6, 2, 520937].into_iter().enumerate() {
            version.num(i as u32 + 1, n)
        }
        structure.num(7, 32);
        structure.msg(8, &version);
        if let Some((sample, raw)) = sample {
            for (key, wire, bytes) in raw.0 {
                if (6..=8).contains(&key) {
                    structure.set(key, wire, bytes)
                }
            }
            // Only a local autosave supplies creator fields. Downloaded builds can belong to anyone.
            if sample.ident.int(1) == 6 {
                for key in 4..=6 {
                    self.meta.set(key, 2, sample.meta.raw(key).to_vec())
                }
            }
        }
    }
    fn encode(&self, graph: &Msg, title: &str, image: Option<Vec<u8>>) -> Result<Vec<u8>> {
        let mut encoder = FrameEncoder::with_frame_info(
            FrameInfo::new()
                .block_size(BlockSize::Max64KB)
                .block_mode(BlockMode::Linked)
                .content_checksum(true),
            Vec::new(),
        );
        encoder.write_all(&graph.bytes())?;
        let structure = encoder.finish()?;
        let mut id = self.ident.clone();
        id.num(1, 2);
        id.set(2, 2, Uuid::new_v4().to_string().into_bytes());
        let mut meta = self.meta.clone();
        meta.set(1, 2, title.as_bytes().to_vec());
        let meta = smaz(&meta.bytes());
        let id = id.bytes();
        let mut head = self.header.clone();
        head.num(3, structure.len() as i32);
        head.num(4, id.len() as i32);
        head.num(5, meta.len() as i32);
        let mut data = vec![8];
        data.extend(head.bytes());
        let len = data.len();
        data.resize(len.div_ceil(3) * 3, 0);
        data.extend(structure);
        data.extend(id);
        data.extend(meta);
        let mut px = image.unwrap_or_else(|| self.pixels.clone());
        ensure!(px.len() == self.pixels.len(), "Thumbnail size mismatch");
        let indexes: Vec<_> = carriers(&px, self.w as usize).collect();
        ensure!(
            data.len() <= indexes.len() * 3,
            "Not enough transparent pixels. Use the original thumbnail."
        );
        data.resize(indexes.len() * 3, 0);
        for (p, chunk) in indexes.into_iter().zip(data.chunks(3)) {
            px[p..p + 3].copy_from_slice(chunk)
        }
        let p = self.w as usize * 4 - 4;
        let [a, r, g, b] = (len as u32).to_le_bytes();
        px[p..p + 4].copy_from_slice(&[r, g, b, a]);
        let mut out = vec![];
        {
            let mut enc = png::Encoder::new(&mut out, self.w, self.h);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header()?.write_image_data(&px)?;
        }
        let (verify, raw) = Self::load(&out)?;
        ensure!(
            raw == *graph
                && verify.meta.text(1) == title
                && verify.meta.0.iter().filter(|f| f.0 != 1).eq(self
                    .meta
                    .0
                    .iter()
                    .filter(|f| f.0 != 1))
                && verify.header == head
                && verify.ident.text(2) != self.ident.text(2),
            "Reopen check failed"
        );
        Ok(out)
    }
}

#[test]
fn new_save_metadata_is_scoped_to_native_fields() -> Result<()> {
    for kind in [2, 6] {
        let mut sample = FileData::blank(vec![]);
        sample.ident.num(1, kind);
        for key in 4..=6 {
            sample.meta.set(key, 2, vec![key as u8])
        }
        sample.meta.set(2, 2, b"old description".to_vec());
        let mut native = Msg::default();
        native.num(7, 42);
        native.set(8, 2, vec![8, 3, 32, 1]);
        native.num(10, 9);
        let mut graph = Msg::default();
        let mut file = FileData::blank(vec![0; 512 * 512 * 4]);
        file.seed_metadata(&mut graph, Some((sample, native)));
        let bytes = file.encode(&graph, "Test", None)?;
        let (out, g) = FileData::load(&bytes)?;
        assert_eq!(out.header.raw(2), b"            ");
        assert_eq!(out.ident.int(1), 2);
        assert!(out.meta.raw(2).is_empty());
        assert!((1..=6).all(|k| out.meta.has(k)));
        for k in 4..=6 {
            assert_eq!(
                out.meta.raw(k),
                if kind == 6 { vec![k as u8] } else { vec![] }
            );
        }
        assert_eq!(g.int(7), 42);
        assert_eq!(g.sub(8)?.int(1), 3);
        assert!(!g.has(10));
    }
    Ok(())
}

#[test]
fn repair_title_only_export_once() -> Result<()> {
    let dir = std::env::temp_dir()
        .join(Uuid::new_v4().to_string())
        .join("Blueprints");
    let file = FileData::blank(vec![0; 512 * 512 * 4]);
    let mut graph = Msg::default();
    graph.num(7, 32);
    let (old, g) = FileData::load(&file.encode(&graph, "Old", None)?)?;
    let (fixed, updated) = FileData::load(&old.encode_for_library(&g, "Repaired", None, &dir)?)?;
    assert_eq!(updated.sub(8)?.int(4), 520937);
    assert_ne!(old.ident.text(2), fixed.ident.text(2));
    assert_eq!(fixed.meta.text(1), "Repaired");
    assert!((1..=6).all(|k| fixed.meta.has(k)));
    let (again, raw) =
        FileData::load(&fixed.encode_for_library(&updated, "Repaired", None, &dir)?)?;
    assert_eq!(raw, updated);
    assert_eq!(again.meta, fixed.meta);
    Ok(())
}

#[test]
fn blueprint_png_round_trip() -> Result<()> {
    let source = FileData {
        w: 512,
        h: 512,
        pixels: vec![0; 512 * 512 * 4],
        header: Msg::default(),
        ident: Msg::default(),
        meta: Msg::default(),
    };
    let mut graph = Msg::default();
    graph.num(4, 17);
    let bytes = source.encode(&graph, "Test Δ", None)?;
    let (copy, decoded) = FileData::load(&bytes)?;
    assert_eq!(decoded, graph);
    assert_eq!(copy.meta.text(1), "Test Δ");
    Ok(())
}
