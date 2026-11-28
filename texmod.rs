//! VIctory loading-screen mod: replaces the title's loading-screen layers with
//! your own pictures, as the textures are detiled into their staging buffers.
//!
//! Put pictures in a `loadscreens` folder (next to `victory.exe` or up to four
//! folders above it, or the folder `VICTORY_LOADSCREENS` names), named after
//! the layer they replace: `bridge_character.png`, `motel_sky.png`, ... (see
//! `ELEMENTS`), or after a texture's hash (`3bc89033ae224d8d.png`). Pictures
//! are 8-bit PNGs, transparent where the layer should show what is behind it.
//! A picture of the layer's exact size is used as it is; any other size is
//! fitted to where the original layer's opaque part is (scaled to its height,
//! bottom-aligned, centred on it). A ready-made `.dds` of the game's size and
//! format (with or without mips) is used as it is. `names.txt` in the folder
//! can add names (`my_name = 0123456789abcdef`), for other game builds.
//!
//! `VICTORY_LOADSCREENS=0` turns it off. `VICTORY_TEX_DUMP=<dir>` writes every
//! texture of at least `VICTORY_TEX_DUMP_MIN` texels a side (default 256) as
//! `<hash>_<w>x<h>_<format>.dds`, to find the hashes of other layers.
//!
//! Self-contained (no crates beyond `tracing`), GPL-3.0-or-later like VIctory.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// The loading-screen layers of the game build of November 2026, keyed by
/// the FNV-1a hash of their level 0 (the same in every VIctory fork).
pub(crate) const ELEMENTS: &[(&str, u64)] = &[
    // motel screen
    ("motel_character", 0xe5ba_16d8_092f_ac06),
    ("motel_car", 0xca8b_de59_d950_7a3b),
    ("motel_background", 0x26f4_304a_feef_f98b),
    ("motel_sky", 0xebcc_7502_f1d3_2cdc),
    // stilt-house screen
    ("stilthouse_character", 0xedb8_104c_e564_63f1),
    ("stilthouse_car", 0xa9dc_5d12_e58e_4d85),
    ("stilthouse_tree", 0xe4ff_df62_051d_4bd8),
    ("stilthouse_background", 0x895e_f05c_6521_28fe),
    ("stilthouse_palms", 0xf97d_eccc_1456_9051),
    ("stilthouse_sky", 0x2cfb_9658_b617_38ad),
    // bridge screen
    ("bridge_character", 0x3bc8_9033_ae22_4d8d),
    ("bridge_background", 0x41d3_0a93_5395_2e26),
    ("bridge_water", 0x12d2_9af9_c4db_8232),
    ("bridge_sky", 0x0d07_2d24_13c5_cbbb),
    ("bridge_horizon", 0x42cb_c6d4_0f11_4aab),
    // hangar screen
    ("hangar_character", 0x5090_33fd_4a6a_1ff9),
    ("hangar_background", 0x10d9_ce4b_90fb_4c3c),
    ("hangar_doorway", 0x4b49_7488_cbcc_664d),
    // pier screen
    ("pier_character", 0x1882_230b_03db_0f11),
    ("pier_seaplane", 0x7c64_811c_c175_ecea),
    ("pier_background", 0x56c0_5bbf_02c0_6a69),
    ("pier_horizon", 0x3c92_fee8_9b83_9f2f),
];

/// A replacement's levels, each tightly packed.
pub(crate) type Rep = Arc<Vec<Vec<u8>>>;

struct Mod {
    dump: Option<PathBuf>,
    min: u32,
    replace: HashMap<u64, (String, PathBuf)>,
    seen: Mutex<HashSet<u64>>,
    loaded: Mutex<HashMap<u64, Option<Rep>>>,
}

fn folder() -> Option<PathBuf> {
    for var in ["VICTORY_LOADSCREENS", "VICTORY_TEX_REPLACE"] {
        if let Some(v) = std::env::var_os(var) {
            if v.is_empty() || v == "0" {
                return None;
            }
            return Some(PathBuf::from(v));
        }
    }
    let exe = std::env::current_exe().ok()?;
    exe.ancestors().skip(1).take(5).map(|d| d.join("loadscreens")).find(|d| d.is_dir())
}

fn state() -> Option<&'static Mod> {
    static M: OnceLock<Option<Mod>> = OnceLock::new();
    M.get_or_init(|| {
        let dump = std::env::var_os("VICTORY_TEX_DUMP").filter(|v| !v.is_empty()).map(PathBuf::from);
        let dir = folder();
        if dump.is_none() && dir.is_none() {
            return None;
        }
        if let Some(d) = &dump {
            let _ = std::fs::create_dir_all(d);
        }
        let mut names: HashMap<String, u64> = ELEMENTS.iter().map(|&(n, h)| (n.to_owned(), h)).collect();
        let mut replace = HashMap::new();
        if let Some(dir) = &dir {
            if let Ok(text) = std::fs::read_to_string(dir.join("names.txt")) {
                for line in text.lines().map(|l| l.split('#').next().unwrap_or("").trim()) {
                    if let Some((n, h)) = line.split_once('=')
                        && let Ok(h) = u64::from_str_radix(h.trim().trim_start_matches("0x"), 16)
                    {
                        names.insert(n.trim().to_ascii_lowercase(), h);
                    }
                }
            }
            let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
                .map(|e| e.flatten().map(|e| e.path()).collect())
                .unwrap_or_default();
            // PNGs before DDS files of the same name.
            files.sort_by_key(|p| (p.extension().is_some_and(|e| e.eq_ignore_ascii_case("dds")), p.clone()));
            for p in files {
                let (Some(stem), Some(ext)) = (p.file_stem().and_then(|s| s.to_str()), p.extension().and_then(|s| s.to_str()))
                else {
                    continue;
                };
                if !(ext.eq_ignore_ascii_case("png") || ext.eq_ignore_ascii_case("dds")) {
                    continue;
                }
                let stem = stem.to_ascii_lowercase();
                let hex: String = stem.chars().take_while(|c| c.is_ascii_hexdigit()).collect();
                let hash = names.get(&stem).copied().or_else(|| {
                    (hex.len() == 16).then(|| u64::from_str_radix(&hex, 16).ok()).flatten()
                });
                match hash {
                    Some(h) => {
                        replace.entry(h).or_insert((stem, p));
                    }
                    None => tracing::warn!(file = ?p, "loading-screen mod: no layer of that name"),
                }
            }
        }
        let min = std::env::var("VICTORY_TEX_DUMP_MIN").ok().and_then(|v| v.parse().ok()).unwrap_or(256);
        let mut list: Vec<&str> = replace.values().map(|(n, _)| n.as_str()).collect();
        list.sort_unstable();
        tracing::info!(folder = ?dir, dump = ?dump, layers = ?list, "loading-screen mod on");
        Some(Mod { dump, min, replace, seen: Mutex::default(), loaded: Mutex::default() })
    })
    .as_ref()
}

/// Called after each subresource of a title texture is detiled into `linear`
/// (`pitch` bytes a row). `rep` lives across one texture's subresources.
#[allow(clippy::too_many_arguments)]
pub(crate) fn hook(rep: &mut Option<Rep>, mip: u32, slice: u32, linear: &mut [u8], pitch: usize, width: u32, height: u32, format: u32) {
    if slice != 0 || state().is_none() {
        return;
    }
    if mip == 0 {
        *rep = after_detile(linear, pitch, width, height, format);
    } else if let Some(r) = rep {
        apply_level(r, mip as usize, linear, pitch, width, height, format);
    }
}

fn hash<'a>(rows: impl Iterator<Item = &'a [u8]>) -> u64 {
    // FNV-1a over 8-byte words.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for row in rows {
        let mut chunks = row.chunks_exact(8);
        for c in &mut chunks {
            h ^= u64::from_le_bytes(c.try_into().unwrap());
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        for &b in chunks.remainder() {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    h
}

/// (bytes per element, texels per element side, name) of a DXGI format.
fn format_info(f: u32) -> Option<(usize, usize, &'static str)> {
    Some(match f {
        27..=29 => (4, 1, "rgba8"),
        87 | 88 | 90 | 91 => (4, 1, "bgra8"),
        70..=72 => (8, 4, "bc1"),
        73..=75 => (16, 4, "bc2"),
        76..=78 => (16, 4, "bc3"),
        79..=81 => (8, 4, "bc4"),
        82..=84 => (16, 4, "bc5"),
        94..=96 => (16, 4, "bc6h"),
        97..=99 => (16, 4, "bc7"),
        _ => return None,
    })
}

fn after_detile(linear: &mut [u8], pitch: usize, width: u32, height: u32, format: u32) -> Option<Rep> {
    let m = state()?;
    let (bpe, block, name) = format_info(format)?;
    let row_bytes = (width as usize).div_ceil(block) * bpe;
    let rows = (height as usize).div_ceil(block);
    if rows == 0 || row_bytes > pitch || pitch * (rows - 1) + row_bytes > linear.len() {
        return None;
    }
    let h = hash((0..rows).map(|r| &linear[r * pitch..r * pitch + row_bytes]));

    if let Some((layer, path)) = m.replace.get(&h) {
        let data = {
            let mut loaded = m.loaded.lock().unwrap_or_else(|e| e.into_inner());
            loaded
                .entry(h)
                .or_insert_with(|| {
                    let original: Vec<u8> =
                        (0..rows).flat_map(|r| &linear[r * pitch..r * pitch + row_bytes]).copied().collect();
                    let t = std::time::Instant::now();
                    match build(path, &original, format, width, height) {
                        Ok(d) => {
                            tracing::info!(layer = %layer, ?path, levels = d.len(), ms = t.elapsed().as_millis() as u64, "loading-screen layer replaced");
                            Some(Arc::new(d))
                        }
                        Err(e) => {
                            tracing::warn!(layer = %layer, ?path, e = %e, "loading-screen picture not used");
                            None
                        }
                    }
                })
                .clone()
        };
        if let Some(d) = &data {
            apply_level(d, 0, linear, pitch, width, height, format);
        }
        return data;
    }

    let dir = m.dump.as_ref()?;
    if width.min(height) < m.min || !m.seen.lock().unwrap_or_else(|e| e.into_inner()).insert(h) {
        return None;
    }
    let tight: Vec<u8> = (0..rows).flat_map(|r| &linear[r * pitch..r * pitch + row_bytes]).copied().collect();
    let stem = format!("{h:016x}_{width}x{height}_{name}");
    let _ = std::fs::write(dir.join(format!("{stem}.dds")), dds_bytes(format, width, height, &[tight]));
    tracing::info!(file = %stem, "texture dumped");
    None
}

fn apply_level(rep: &Rep, level: usize, linear: &mut [u8], pitch: usize, width: u32, height: u32, format: u32) {
    let Some((bpe, block, _)) = format_info(format) else { return };
    let Some(d) = rep.get(level) else { return };
    let row_bytes = (width as usize).div_ceil(block) * bpe;
    let rows = (height as usize).div_ceil(block);
    if rows == 0 || row_bytes > pitch || d.len() < row_bytes * rows || pitch * (rows - 1) + row_bytes > linear.len() {
        return;
    }
    for r in 0..rows {
        linear[r * pitch..r * pitch + row_bytes].copy_from_slice(&d[r * row_bytes..(r + 1) * row_bytes]);
    }
}

fn build(path: &Path, original: &[u8], format: u32, width: u32, height: u32) -> Result<Vec<Vec<u8>>, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    if bytes.starts_with(b"DDS ") {
        return read_dds(&bytes, format, width, height);
    }
    let name = format_info(format).ok_or("unknown format")?.2;
    if !matches!(name, "bc7" | "rgba8" | "bgra8") {
        return Err(format!("the layer is {name}: give a .dds of that format instead of a PNG"));
    }
    let (pw, ph, px) = png::decode(&bytes)?;
    let (w, h) = (width as usize, height as usize);
    let mut img = if (pw, ph) == (w, h) {
        px
    } else {
        let bx = opaque_box(original, name, w, h).unwrap_or((0, 0, w, h));
        place(pw, ph, &px, bx, w, h)
    };
    if name == "bc7" {
        for p in img.chunks_exact_mut(4).filter(|p| p[3] == 0) {
            p[..3].fill(0);
        }
    }
    let (mut lw, mut lh) = (w, h);
    let mut levels = Vec::new();
    loop {
        levels.push(match name {
            "bc7" => bc7::encode(lw, lh, &img),
            "bgra8" => img.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect(),
            _ => img.clone(),
        });
        if lw == 1 && lh == 1 {
            break;
        }
        (lw, lh, img) = half(lw, lh, &img);
    }
    Ok(levels)
}

/// Where the original layer is opaque: (x0, y0, x1, y1) in texels.
fn opaque_box(original: &[u8], name: &str, w: usize, h: usize) -> Option<(usize, usize, usize, usize)> {
    let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
    let mut mark = |x: usize, y: usize, s: usize| {
        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + s), y1.max(y + s));
    };
    if name == "bc7" {
        let bw = w.div_ceil(4);
        for (i, b) in original.chunks_exact(16).enumerate() {
            if bc7::block_alpha(b) > 128.0 {
                mark(i % bw * 4, i / bw * 4, 4);
            }
        }
    } else {
        for (i, p) in original.chunks_exact(4).enumerate() {
            if p[3] > 128 {
                mark(i % w, i / w, 1);
            }
        }
    }
    (x1 > x0 && y1 > y0).then(|| (x0, y0, x1.min(w), y1.min(h)))
}

/// The picture cropped to its own opaque part, scaled to fit `bx` (height
/// first), bottom-aligned and centred on it, on a transparent `w` x `h`.
fn place(sw: usize, sh: usize, px: &[u8], bx: (usize, usize, usize, usize), w: usize, h: usize) -> Vec<u8> {
    let (mut cx0, mut cy0, mut cx1, mut cy1) = (sw, sh, 0, 0);
    for y in 0..sh {
        for x in 0..sw {
            if px[(y * sw + x) * 4 + 3] > 16 {
                (cx0, cy0, cx1, cy1) = (cx0.min(x), cy0.min(y), cx1.max(x + 1), cy1.max(y + 1));
            }
        }
    }
    if cx1 <= cx0 || cy1 <= cy0 {
        (cx0, cy0, cx1, cy1) = (0, 0, sw, sh);
    }
    let (bx0, by0, bx1, by1) = bx;
    let s = ((by1 - by0) as f32 / (cy1 - cy0) as f32).min(w as f32 / (cx1 - cx0) as f32);
    let tw = (((cx1 - cx0) as f32 * s) as usize).clamp(1, w);
    let th = (((cy1 - cy0) as f32 * s) as usize).clamp(1, h);
    let ox = ((bx0 + bx1) / 2).saturating_sub(tw / 2).min(w - tw);
    let oy = by1.min(h) - th.min(by1.min(h));
    let mut out = vec![0u8; w * h * 4];
    for y in 0..th {
        let fy = cy0 as f32 + (y as f32 + 0.5) / s - 0.5;
        let y0 = (fy.max(cy0 as f32) as usize).min(cy1 - 1);
        let y1 = (y0 + 1).min(cy1 - 1);
        let ty = (fy - y0 as f32).clamp(0.0, 1.0);
        for x in 0..tw {
            let fx = cx0 as f32 + (x as f32 + 0.5) / s - 0.5;
            let x0 = (fx.max(cx0 as f32) as usize).min(cx1 - 1);
            let x1 = (x0 + 1).min(cx1 - 1);
            let tx = (fx - x0 as f32).clamp(0.0, 1.0);
            let o = ((oy + y) * w + ox + x) * 4;
            for c in 0..4 {
                let g = |xx: usize, yy: usize| f32::from(px[(yy * sw + xx) * 4 + c]);
                let a = g(x0, y0) * (1.0 - tx) + g(x1, y0) * tx;
                let b = g(x0, y1) * (1.0 - tx) + g(x1, y1) * tx;
                out[o + c] = (a * (1.0 - ty) + b * ty + 0.5) as u8;
            }
        }
    }
    out
}

fn half(w: usize, h: usize, px: &[u8]) -> (usize, usize, Vec<u8>) {
    let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
    let mut out = vec![0u8; nw * nh * 4];
    for y in 0..nh {
        for x in 0..nw {
            for c in 0..4 {
                let mut t = 0u32;
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let (sx, sy) = ((2 * x + dx).min(w - 1), (2 * y + dy).min(h - 1));
                    t += u32::from(px[(sy * w + sx) * 4 + c]);
                }
                out[(y * nw + x) * 4 + c] = ((t + 2) / 4) as u8;
            }
        }
    }
    (nw, nh, out)
}

fn dds_bytes(format: u32, width: u32, height: u32, levels: &[Vec<u8>]) -> Vec<u8> {
    let mut v = Vec::new();
    let mut u = |x: u32| v.extend_from_slice(&x.to_le_bytes());
    u(0x2053_4444); // "DDS "
    u(124);
    u(0x1 | 0x2 | 0x4 | 0x1000 | 0x20000 | 0x80000);
    u(height);
    u(width);
    u(levels[0].len() as u32);
    u(0);
    u(levels.len() as u32);
    for _ in 0..11 {
        u(0);
    }
    u(32);
    u(0x4);
    u(0x3031_5844); // "DX10"
    for _ in 0..5 {
        u(0);
    }
    u(0x1000 | 0x40_0008);
    for _ in 0..4 {
        u(0);
    }
    u(format);
    u(3); // 2D
    u(0);
    u(1);
    u(0);
    for l in levels {
        v.extend_from_slice(l);
    }
    v
}

fn read_dds(b: &[u8], format: u32, width: u32, height: u32) -> Result<Vec<Vec<u8>>, String> {
    let word = |o: usize| b.get(o..o + 4).map(|s| u32::from_le_bytes(s.try_into().unwrap()));
    let (h, w) = (word(12).unwrap_or(0), word(16).unwrap_or(0));
    if (w, h) != (width, height) {
        return Err(format!("size {w}x{h}, the layer is {width}x{height}"));
    }
    let mut at = if word(84) == Some(0x3031_5844) {
        let f = word(128).unwrap_or(0);
        if format_info(f).map(|i| i.2) != format_info(format).map(|i| i.2) {
            return Err(format!("DXGI format {f}, the layer is {format}"));
        }
        148
    } else {
        128
    };
    let (bpe, block, _) = format_info(format).ok_or("unknown format")?;
    let mut levels = Vec::new();
    for l in 0..word(28).unwrap_or(1).max(1) {
        let (lw, lh) = ((w >> l).max(1) as usize, (h >> l).max(1) as usize);
        let size = lw.div_ceil(block) * bpe * lh.div_ceil(block);
        let Some(d) = b.get(at..at + size) else { break };
        levels.push(d.to_vec());
        at += size;
    }
    if levels.is_empty() {
        return Err("file too short".into());
    }
    Ok(levels)
}

mod bc7 {
    /// (subsets, partition bits, rotation bits, index-selection bit, colour bits, alpha bits)
    const MODES: [(usize, usize, usize, usize, usize, usize); 8] = [
        (3, 4, 0, 0, 4, 0),
        (2, 6, 0, 0, 6, 0),
        (3, 6, 0, 0, 5, 0),
        (2, 6, 0, 0, 7, 0),
        (1, 0, 2, 1, 5, 6),
        (1, 0, 2, 0, 7, 8),
        (1, 0, 0, 0, 7, 7),
        (2, 6, 0, 0, 5, 5),
    ];

    /// Mean alpha of a block's endpoints (0..255): enough to tell where a layer is opaque.
    pub(super) fn block_alpha(b: &[u8]) -> f32 {
        let v = u128::from_le_bytes(b.try_into().unwrap());
        let Some(mode) = (0..8).find(|m| v >> m & 1 == 1) else { return 0.0 };
        let (ns, pb, rb, isb, cb, ab) = MODES[mode];
        if ab == 0 {
            return 255.0;
        }
        let mut pos = mode + 1 + pb + rb + isb + 3 * cb * ns * 2;
        let n = ns * 2;
        let mut tot = 0u32;
        for _ in 0..n {
            tot += (v >> pos) as u32 & ((1 << ab) - 1);
            pos += ab;
        }
        tot as f32 / n as f32 * 255.0 / ((1u32 << ab) - 1) as f32
    }

    const W4: [u32; 16] = [0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64];

    fn quant(v: [u8; 4]) -> ([u8; 4], u8) {
        let mut best = (u32::MAX, [0; 4], 0);
        for p in 0..2u8 {
            let c = v.map(|x| ((i32::from(x) - i32::from(p) + 1) / 2).clamp(0, 127) as u8);
            let e: u32 = c.iter().zip(v).map(|(&ci, x)| (i32::from(ci << 1 | p) - i32::from(x)).pow(2) as u32).sum();
            if e < best.0 {
                best = (e, c, p);
            }
        }
        (best.1, best.2)
    }

    /// Mode 6 for one block of 16 RGBA texels: the better of the per-channel
    /// bounds and the two texels farthest apart as endpoints.
    fn block(pix: &[[u8; 4]; 16]) -> u128 {
        if pix.iter().all(|p| p[3] == 0) {
            return 1 << 6;
        }
        let lo: [u8; 4] = std::array::from_fn(|c| pix.iter().map(|p| p[c]).min().unwrap());
        let hi: [u8; 4] = std::array::from_fn(|c| pix.iter().map(|p| p[c]).max().unwrap());
        let d = |a: &[u8; 4], b: &[u8; 4]| a.iter().zip(b).map(|(&x, &y)| (i32::from(x) - i32::from(y)).pow(2) as u32).sum::<u32>();
        let (mut fa, mut fb, mut fd) = (0, 0, 0);
        for i in 0..16 {
            for j in i + 1..16 {
                let e = d(&pix[i], &pix[j]);
                if e > fd {
                    (fa, fb, fd) = (i, j, e);
                }
            }
        }
        let mut best: Option<(u32, u128)> = None;
        for (a, b) in [(lo, hi), (pix[fa], pix[fb])] {
            let ((mut c0, mut p0), (mut c1, mut p1)) = (quant(a), quant(b));
            let e0 = c0.map(|c| u32::from(c << 1 | p0));
            let e1 = c1.map(|c| u32::from(c << 1 | p1));
            let pal: [[u8; 4]; 16] = std::array::from_fn(|k| std::array::from_fn(|c| (((64 - W4[k]) * e0[c] + W4[k] * e1[c] + 32) >> 6) as u8));
            let mut err = 0;
            let mut idx = [0u8; 16];
            for (t, p) in pix.iter().enumerate() {
                let (i, e) = pal.iter().enumerate().map(|(i, q)| (i, d(q, p))).min_by_key(|&(_, e)| e).unwrap();
                idx[t] = i as u8;
                err += e;
            }
            if best.is_some_and(|(e, _)| e <= err) {
                continue;
            }
            if idx[0] >= 8 {
                (c0, c1, p0, p1) = (c1, c0, p1, p0);
                idx = idx.map(|i| 15 - i);
            }
            let (mut v, mut pos) = (1u128 << 6, 7);
            for ch in 0..4 {
                for c in [c0[ch], c1[ch]] {
                    v |= u128::from(c) << pos;
                    pos += 7;
                }
            }
            v |= u128::from(p0) << pos;
            v |= u128::from(p1) << (pos + 1);
            pos += 2;
            for (k, &i) in idx.iter().enumerate() {
                v |= u128::from(i) << pos;
                pos += if k == 0 { 3 } else { 4 };
            }
            best = Some((err, v));
        }
        best.unwrap().1
    }

    pub(super) fn encode(w: usize, h: usize, px: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(w.div_ceil(4) * h.div_ceil(4) * 16);
        for by in (0..h).step_by(4) {
            for bx in (0..w).step_by(4) {
                let pix: [[u8; 4]; 16] = std::array::from_fn(|k| {
                    let o = ((by + k / 4).min(h - 1) * w + (bx + k % 4).min(w - 1)) * 4;
                    px[o..o + 4].try_into().unwrap()
                });
                out.extend_from_slice(&block(&pix).to_le_bytes());
            }
        }
        out
    }
}

mod png {
    /// 8-bit RGBA of a PNG: any colour type, 1 to 16 bits, not interlaced.
    pub(super) fn decode(d: &[u8]) -> Result<(usize, usize, Vec<u8>), String> {
        if !d.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Err("not a PNG".into());
        }
        let (mut pos, mut idat, mut plte, mut trns) = (8, Vec::new(), Vec::new(), Vec::new());
        let (mut w, mut h, mut depth, mut ctype) = (0, 0, 0, 0);
        while pos + 8 <= d.len() {
            let n = u32::from_be_bytes(d[pos..pos + 4].try_into().unwrap()) as usize;
            let kind = &d[pos + 4..pos + 8];
            let body = d.get(pos + 8..pos + 8 + n).ok_or("PNG cut short")?;
            match kind {
                b"IHDR" => {
                    w = u32::from_be_bytes(body[0..4].try_into().unwrap()) as usize;
                    h = u32::from_be_bytes(body[4..8].try_into().unwrap()) as usize;
                    (depth, ctype) = (body[8] as usize, body[9]);
                    if body[12] != 0 {
                        return Err("interlaced PNG: save it without interlacing".into());
                    }
                }
                b"PLTE" => plte = body.to_vec(),
                b"tRNS" => trns = body.to_vec(),
                b"IDAT" => idat.extend_from_slice(body),
                b"IEND" => break,
                _ => {}
            }
            pos += 12 + n;
        }
        let channels = match ctype {
            0 | 3 => 1,
            2 => 3,
            4 => 2,
            6 => 4,
            _ => return Err(format!("PNG colour type {ctype}")),
        };
        if w == 0 || h == 0 || w > 16384 || h > 16384 {
            return Err("PNG size".into());
        }
        let raw = super::inflate::zlib(&idat)?;
        let bits = channels * depth;
        let stride = (w * bits).div_ceil(8);
        let bpp = bits.div_ceil(8).max(1);
        if raw.len() < (stride + 1) * h {
            return Err("PNG data cut short".into());
        }
        let mut cur = vec![0u8; stride];
        let mut prev = vec![0u8; stride];
        let mut out = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            let line = &raw[y * (stride + 1)..(y + 1) * (stride + 1)];
            cur.copy_from_slice(&line[1..]);
            for i in 0..stride {
                let a = if i >= bpp { cur[i - bpp] } else { 0 };
                let b = prev[i];
                let c = if i >= bpp { prev[i - bpp] } else { 0 };
                cur[i] = cur[i].wrapping_add(match line[0] {
                    0 => 0,
                    1 => a,
                    2 => b,
                    3 => ((u16::from(a) + u16::from(b)) / 2) as u8,
                    4 => {
                        let p = i16::from(a) + i16::from(b) - i16::from(c);
                        let (pa, pb, pc) = ((p - i16::from(a)).abs(), (p - i16::from(b)).abs(), (p - i16::from(c)).abs());
                        if pa <= pb && pa <= pc { a } else if pb <= pc { b } else { c }
                    }
                    f => return Err(format!("PNG filter {f}")),
                });
            }
            let sample = |x: usize, ch: usize| -> (u16, u8) {
                let bit = (x * channels + ch) * depth;
                let raw = if depth == 16 {
                    u16::from_be_bytes([cur[bit / 8], cur[bit / 8 + 1]])
                } else {
                    u16::from(cur[bit / 8] >> (8 - depth - bit % 8) & ((1u16 << depth) - 1) as u8)
                };
                let v8 = if depth == 16 { (raw >> 8) as u8 } else { (u32::from(raw) * 255 / ((1u32 << depth) - 1)) as u8 };
                (raw, v8)
            };
            for x in 0..w {
                let px = match ctype {
                    0 => {
                        let (r, g) = sample(x, 0);
                        let t = trns.len() >= 2 && u16::from_be_bytes([trns[0], trns[1]]) == r;
                        [g, g, g, if t { 0 } else { 255 }]
                    }
                    2 => {
                        let c: [(u16, u8); 3] = std::array::from_fn(|k| sample(x, k));
                        let t = trns.len() >= 6
                            && (0..3).all(|k| u16::from_be_bytes([trns[2 * k], trns[2 * k + 1]]) == c[k].0);
                        [c[0].1, c[1].1, c[2].1, if t { 0 } else { 255 }]
                    }
                    3 => {
                        let i = sample(x, 0).0 as usize;
                        let rgb = plte.get(i * 3..i * 3 + 3).ok_or("PNG palette index")?;
                        [rgb[0], rgb[1], rgb[2], trns.get(i).copied().unwrap_or(255)]
                    }
                    4 => {
                        let (g, a) = (sample(x, 0).1, sample(x, 1).1);
                        [g, g, g, a]
                    }
                    _ => std::array::from_fn(|k| sample(x, k).1),
                };
                out.extend_from_slice(&px);
            }
            std::mem::swap(&mut cur, &mut prev);
        }
        Ok((w, h, out))
    }
}

mod inflate {
    struct Bits<'a> {
        d: &'a [u8],
        pos: usize,
        buf: u64,
        n: u32,
    }

    impl Bits<'_> {
        fn get(&mut self, k: u32) -> Result<u32, String> {
            while self.n < k {
                let b = *self.d.get(self.pos).ok_or("deflate data cut short")?;
                self.pos += 1;
                self.buf |= u64::from(b) << self.n;
                self.n += 8;
            }
            let v = (self.buf & ((1u64 << k) - 1)) as u32;
            self.buf >>= k;
            self.n -= k;
            Ok(v)
        }
    }

    struct Huff {
        count: [u16; 16],
        sym: Vec<u16>,
    }

    impl Huff {
        fn new(lengths: &[u8]) -> Huff {
            let mut count = [0u16; 16];
            for &l in lengths {
                count[l as usize] += 1;
            }
            count[0] = 0;
            let mut offs = [0u16; 16];
            for i in 1..15 {
                offs[i + 1] = offs[i] + count[i];
            }
            let mut sym = vec![0u16; lengths.len()];
            for (s, &l) in lengths.iter().enumerate() {
                if l != 0 {
                    sym[offs[l as usize] as usize] = s as u16;
                    offs[l as usize] += 1;
                }
            }
            Huff { count, sym }
        }

        fn decode(&self, b: &mut Bits) -> Result<u16, String> {
            let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
            for len in 1..16 {
                code |= b.get(1)? as i32;
                let count = i32::from(self.count[len]);
                if code - count < first {
                    return Ok(self.sym[(index + code - first) as usize]);
                }
                index += count;
                first = (first + count) << 1;
                code <<= 1;
            }
            Err("bad deflate code".into())
        }
    }

    const LBASE: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
    const LEXT: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
    const DBASE: [u16; 30] = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
    const DEXT: [u8; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];
    const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

    pub(super) fn zlib(d: &[u8]) -> Result<Vec<u8>, String> {
        if d.len() < 2 || d[0] & 0x0f != 8 {
            return Err("not zlib data".into());
        }
        let mut b = Bits { d, pos: 2, buf: 0, n: 0 };
        let mut out = Vec::new();
        loop {
            let last = b.get(1)?;
            match b.get(2)? {
                0 => {
                    b.buf = 0;
                    b.n = 0;
                    let p = b.pos;
                    let len = u16::from_le_bytes(d.get(p..p + 2).ok_or("cut short")?.try_into().unwrap()) as usize;
                    out.extend_from_slice(d.get(p + 4..p + 4 + len).ok_or("stored block cut short")?);
                    b.pos = p + 4 + len;
                }
                1 => {
                    let mut l = [8u8; 288];
                    l[144..256].fill(9);
                    l[256..280].fill(7);
                    codes(&mut b, &mut out, &Huff::new(&l), &Huff::new(&[5u8; 30]))?;
                }
                2 => {
                    let nlen = b.get(5)? as usize + 257;
                    let ndist = b.get(5)? as usize + 1;
                    let ncode = b.get(4)? as usize + 4;
                    let mut cl = [0u8; 19];
                    for &o in &ORDER[..ncode] {
                        cl[o] = b.get(3)? as u8;
                    }
                    let ch = Huff::new(&cl);
                    let mut lens = Vec::with_capacity(nlen + ndist);
                    while lens.len() < nlen + ndist {
                        let s = ch.decode(&mut b)?;
                        let (v, rep) = match s {
                            0..=15 => (s as u8, 1),
                            16 => (*lens.last().ok_or("bad lengths")?, 3 + b.get(2)?),
                            17 => (0, 3 + b.get(3)?),
                            _ => (0, 11 + b.get(7)?),
                        };
                        lens.extend(std::iter::repeat_n(v, rep as usize));
                    }
                    lens.truncate(nlen + ndist);
                    codes(&mut b, &mut out, &Huff::new(&lens[..nlen]), &Huff::new(&lens[nlen..]))?;
                }
                _ => return Err("bad deflate block".into()),
            }
            if last == 1 {
                return Ok(out);
            }
        }
    }

    fn codes(b: &mut Bits, out: &mut Vec<u8>, lit: &Huff, dist: &Huff) -> Result<(), String> {
        loop {
            let s = lit.decode(b)? as usize;
            if s < 256 {
                out.push(s as u8);
            } else if s == 256 {
                return Ok(());
            } else {
                let s = s - 257;
                if s >= 29 {
                    return Err("bad length code".into());
                }
                let len = LBASE[s] as usize + b.get(u32::from(LEXT[s]))? as usize;
                let ds = dist.decode(b)? as usize;
                if ds >= 30 {
                    return Err("bad distance code".into());
                }
                let back = DBASE[ds] as usize + b.get(u32::from(DEXT[ds]))? as usize;
                if back > out.len() {
                    return Err("distance too far".into());
                }
                let start = out.len() - back;
                for k in 0..len {
                    out.push(out[start + k]);
                }
            }
        }
    }
}
