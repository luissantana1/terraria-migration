//! Plan 72, "10a vanilla-capture compare": pairs the named frames of a port capture and a vanilla capture (tools/capture-port.sh,
//! tools/capture-vanilla.sh), writes per pair a side-by-side (port | vanilla | diff, half size) and a full-size diff PNG, and an index
//! (index.md, index.html) with the numbers. `cargo run --release -p trs_client --example compare_captures -- <port dir> <vanilla dir> <out dir> [label]`
//! Numbers per pair: mean absolute difference (0..255 over all channels), the share of pixels whose largest channel difference is above 8
//! ("differs"), the same for the world area only (below the hotbar band, left of the minimap column: rows 80..1018, cols 0..1600), and
//! the share of pixels that differ by more than 64 ("strong").
use std::io::Read;

struct Img {
    w: usize,
    h: usize,
    px: Vec<u8>, // RGB
}

fn read_png(path: &str) -> Result<Img, String> {
    let d = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    if d.len() < 8 || &d[..8] != b"\x89PNG\r\n\x1a\n" {
        return Err(format!("{path}: not a PNG"));
    }
    let (mut p, mut idat, mut w, mut h, mut ct, mut bd, mut il) = (8usize, Vec::new(), 0usize, 0usize, 0u8, 0u8, 0u8);
    while p + 8 <= d.len() {
        let n = u32::from_be_bytes(d[p..p + 4].try_into().unwrap()) as usize;
        let kind = &d[p + 4..p + 8];
        let body = &d[p + 8..p + 8 + n];
        match kind {
            b"IHDR" => {
                w = u32::from_be_bytes(body[0..4].try_into().unwrap()) as usize;
                h = u32::from_be_bytes(body[4..8].try_into().unwrap()) as usize;
                bd = body[8];
                ct = body[9];
                il = body[12];
            }
            b"IDAT" => idat.extend_from_slice(body),
            _ => {}
        }
        p += 12 + n;
    }
    if bd != 8 || il != 0 || (ct != 2 && ct != 6) {
        return Err(format!("{path}: unsupported PNG (depth {bd}, colour type {ct}, interlace {il})"));
    }
    let bpp = if ct == 6 { 4 } else { 3 };
    let mut raw = Vec::new();
    flate2::read::ZlibDecoder::new(&idat[..]).read_to_end(&mut raw).map_err(|e| format!("{path}: {e}"))?;
    let stride = w * bpp;
    let mut out = vec![0u8; w * h * 3];
    let mut prev = vec![0u8; stride];
    let mut line = vec![0u8; stride];
    for y in 0..h {
        let o = y * (stride + 1);
        let f = raw[o];
        line.copy_from_slice(&raw[o + 1..o + 1 + stride]);
        for i in 0..stride {
            let a = if i >= bpp { line[i - bpp] as i32 } else { 0 };
            let b = prev[i] as i32;
            let c = if i >= bpp { prev[i - bpp] as i32 } else { 0 };
            let add = match f {
                0 => 0,
                1 => a,
                2 => b,
                3 => (a + b) / 2,
                _ => {
                    let pp = a + b - c;
                    let (pa, pb, pc) = ((pp - a).abs(), (pp - b).abs(), (pp - c).abs());
                    if pa <= pb && pa <= pc { a } else if pb <= pc { b } else { c }
                }
            };
            line[i] = (line[i] as i32 + add) as u8;
        }
        for x in 0..w {
            out[(y * w + x) * 3..(y * w + x) * 3 + 3].copy_from_slice(&line[x * bpp..x * bpp + 3]);
        }
        prev.copy_from_slice(&line);
    }
    Ok(Img { w, h, px: out })
}

fn rgba(img: &Img) -> Vec<u8> {
    img.px.chunks(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect()
}

fn half(img: &Img) -> Img {
    let (w, h) = (img.w / 2, img.h / 2);
    let mut px = vec![0u8; w * h * 3];
    for y in 0..h {
        for x in 0..w {
            for c in 0..3 {
                let s = |dx: usize, dy: usize| img.px[((2 * y + dy) * img.w + 2 * x + dx) * 3 + c] as u32;
                px[(y * w + x) * 3 + c] = ((s(0, 0) + s(1, 0) + s(0, 1) + s(1, 1)) / 4) as u8;
            }
        }
    }
    Img { w, h, px }
}

struct Stats {
    mean: f64,
    differs: f64,
    strong: f64,
    world_differs: f64,
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 4 {
        eprintln!("usage: compare_captures <port dir> <vanilla dir> <out dir> [label]");
        std::process::exit(2);
    }
    let (pd, vd, od) = (&a[1], &a[2], &a[3]);
    let label = a.get(4).cloned().unwrap_or_default();
    std::fs::create_dir_all(od).unwrap();
    let mut names: Vec<String> = std::fs::read_dir(pd)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".png"))
        .collect();
    names.sort();
    let mut rows = Vec::new();
    for n in &names {
        let (pp, vp) = (format!("{pd}/{n}"), format!("{vd}/{n}"));
        let (p, v) = match (read_png(&pp), read_png(&vp)) {
            (Ok(p), Ok(v)) => (p, v),
            (e1, e2) => {
                let why = e1.err().or(e2.err()).unwrap_or_default();
                rows.push((n.clone(), None, why));
                continue;
            }
        };
        if (p.w, p.h) != (v.w, v.h) {
            rows.push((n.clone(), None, format!("sizes differ: port {}x{}, vanilla {}x{}", p.w, p.h, v.w, v.h)));
            continue;
        }
        let (w, h) = (p.w, p.h);
        let mut diff = vec![0u8; w * h * 3];
        let (mut sum, mut cnt, mut strong, mut wcnt, mut wtot) = (0u64, 0u64, 0u64, 0u64, 0u64);
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) * 3;
                let mut mx = 0i32;
                for c in 0..3 {
                    let d = (p.px[i + c] as i32 - v.px[i + c] as i32).abs();
                    sum += d as u64;
                    mx = mx.max(d);
                    diff[i + c] = (d * 3).min(255) as u8;
                }
                let world = y >= 80 && x < 1600;
                if world {
                    wtot += 1;
                }
                if mx > 8 {
                    cnt += 1;
                    if world {
                        wcnt += 1;
                    }
                }
                if mx > 64 {
                    strong += 1;
                }
            }
        }
        let tot = (w * h) as f64;
        let st = Stats { mean: sum as f64 / (tot * 3.0), differs: 100.0 * cnt as f64 / tot, strong: 100.0 * strong as f64 / tot, world_differs: 100.0 * wcnt as f64 / wtot.max(1) as f64 };
        let dimg = Img { w, h, px: diff };
        let stem = n.trim_end_matches(".png");
        trs_client::png::write(&format!("{od}/{stem}_diff.png"), w as u32, h as u32, &rgba(&dimg));
        let (hp, hv, hd) = (half(&p), half(&v), half(&dimg));
        let mut sbs = Img { w: hp.w * 3, h: hp.h, px: vec![0; hp.w * 3 * hp.h * 3] };
        for (k, im) in [&hp, &hv, &hd].iter().enumerate() {
            for y in 0..im.h {
                let dst = (y * sbs.w + k * im.w) * 3;
                sbs.px[dst..dst + im.w * 3].copy_from_slice(&im.px[y * im.w * 3..(y + 1) * im.w * 3]);
            }
        }
        trs_client::png::write(&format!("{od}/{stem}_sbs.png"), sbs.w as u32, sbs.h as u32, &rgba(&sbs));
        rows.push((n.clone(), Some(st), String::new()));
    }
    let mut md = format!("# Capture compare {label}\n\nport: `{pd}`\nvanilla: `{vd}`\n\nEach pair: `<name>_sbs.png` is port | vanilla | diff (half size, diff x3), `<name>_diff.png` the full-size diff. \"differs\" = a pixel whose largest channel difference is above 8; \"world\" = rows 80.. and columns 0..1600 only (no hotbar band, no minimap column); \"strong\" = above 64.\n\n| frame | mean abs diff | differs % | world differs % | strong % | files |\n|---|---|---|---|---|---|\n");
    let mut html = format!("<html><body style=\"background:#222;color:#ddd;font-family:sans-serif\"><h1>Capture compare {label}</h1>\n");
    for (n, st, why) in &rows {
        let stem = n.trim_end_matches(".png");
        match st {
            Some(s) => {
                md.push_str(&format!("| {stem} | {:.3} | {:.2} | {:.2} | {:.2} | [sbs]({stem}_sbs.png) [diff]({stem}_diff.png) |\n", s.mean, s.differs, s.world_differs, s.strong));
                html.push_str(&format!("<h3>{stem}: mean {:.3}, differs {:.2}%, world {:.2}%, strong {:.2}%</h3><img src=\"{stem}_sbs.png\" style=\"max-width:100%\">\n", s.mean, s.differs, s.world_differs, s.strong));
            }
            None => {
                md.push_str(&format!("| {stem} | not compared | | | | {why} |\n"));
                html.push_str(&format!("<h3>{stem}: not compared ({why})</h3>\n"));
            }
        }
    }
    html.push_str("</body></html>\n");
    std::fs::write(format!("{od}/index.md"), md).unwrap();
    std::fs::write(format!("{od}/index.html"), html).unwrap();
    println!("{} pairs written to {od}/index.md", rows.len());
}
