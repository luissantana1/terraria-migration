//! The files a .NET program carries inside itself (its manifest resources; ECMA-335 II.22 and II.24): the game keeps its texts there.
//! Only read, never run.

fn at<const N: usize>(b: &[u8], o: usize) -> Result<[u8; N], String> {
    b.get(o..).and_then(|b| b.get(..N)).map(|s| s.try_into().unwrap()).ok_or_else(|| "the program file ends too early".to_string())
}
fn u16_at(b: &[u8], o: usize) -> Result<usize, String> {
    at(b, o).map(|v| u16::from_le_bytes(v) as usize)
}
fn u32_at(b: &[u8], o: usize) -> Result<usize, String> {
    at(b, o).map(|v| u32::from_le_bytes(v) as usize)
}

/// A column of a metadata table.
enum C {
    /// So many bytes.
    N(usize),
    Str,
    Guid,
    Blob,
    /// The row of a table.
    T(usize),
    /// The row of one of several tables, with so many bits for which.
    Any(u32, &'static [usize]),
}

/// The columns of the tables 0 to 0x28 (II.22).
fn columns(table: usize) -> &'static [C] {
    use C::*;
    const TYPE_DEF_OR_REF: C = Any(2, &[2, 1, 0x1B]);
    match table {
        0x00 => &[N(2), Str, Guid, Guid, Guid],
        0x01 => &[Any(2, &[0, 0x1A, 0x23, 1]), Str, Str],
        0x02 => &[N(4), Str, Str, TYPE_DEF_OR_REF, T(4), T(6)],
        0x03 => &[T(4)],
        0x04 => &[N(2), Str, Blob],
        0x05 => &[T(6)],
        0x06 => &[N(4), N(2), N(2), Str, Blob, T(8)],
        0x07 => &[T(8)],
        0x08 => &[N(2), N(2), Str],
        0x09 => &[T(2), TYPE_DEF_OR_REF],
        0x0A => &[Any(3, &[2, 1, 0x1A, 6, 0x1B]), Str, Blob],
        0x0B => &[N(2), Any(2, &[4, 8, 0x17]), Blob],
        0x0C => &[Any(5, &[6, 4, 1, 2, 8, 9, 0x0A, 0, 0x0E, 0x17, 0x14, 0x11, 0x1A, 0x1B, 0x20, 0x23, 0x26, 0x27, 0x28, 0x2A, 0x2C, 0x2B]), Any(3, &[6, 0x0A]), Blob],
        0x0D => &[Any(1, &[4, 8]), Blob],
        0x0E => &[N(2), Any(2, &[2, 6, 0x20]), Blob],
        0x0F => &[N(2), N(4), T(2)],
        0x10 => &[N(4), T(4)],
        0x11 => &[Blob],
        0x12 => &[T(2), T(0x14)],
        0x13 => &[T(0x14)],
        0x14 => &[N(2), Str, TYPE_DEF_OR_REF],
        0x15 => &[T(2), T(0x17)],
        0x16 => &[T(0x17)],
        0x17 => &[N(2), Str, Blob],
        0x18 => &[N(2), T(6), Any(1, &[0x14, 0x17])],
        0x19 => &[T(2), Any(1, &[6, 0x0A]), Any(1, &[6, 0x0A])],
        0x1A => &[Str],
        0x1B => &[Blob],
        0x1C => &[N(2), Any(1, &[4, 6]), Str, T(0x1A)],
        0x1D => &[N(4), T(4)],
        0x1E => &[N(4), N(4)],
        0x1F => &[N(4)],
        0x20 => &[N(4), N(8), N(4), Blob, Str, Str],
        0x21 => &[N(4)],
        0x22 => &[N(12)],
        0x23 => &[N(8), N(4), Blob, Str, Str, Blob],
        0x24 => &[N(4), T(0x23)],
        0x25 => &[N(12), T(0x23)],
        0x26 => &[N(4), Str, Blob],
        0x27 => &[N(4), N(4), Str, Str, Any(2, &[0x26, 0x23, 0x27])],
        0x28 => &[N(4), N(4), Str, Any(2, &[0x26, 0x23, 0x27])],
        _ => &[],
    }
}

/// The names and contents of the files inside the program `exe`, in its order.
pub fn resources(exe: &[u8]) -> Result<Vec<(String, &[u8])>, String> {
    let pe = u32_at(exe, 0x3C)?;
    if at::<2>(exe, 0)? != *b"MZ" || at::<4>(exe, pe)? != *b"PE\0\0" {
        return Err("not a Windows program file".into());
    }
    let (sections, optional) = (u16_at(exe, pe + 6)?, pe + 24);
    let headers = optional + u16_at(exe, pe + 20)?;
    // The place in the file of an address.
    let place = |address: usize| -> Result<usize, String> {
        for i in 0..sections {
            let s = headers + 40 * i;
            let (size, start, raw) = (u32_at(exe, s + 16)?, u32_at(exe, s + 12)?, u32_at(exe, s + 20)?);
            if (start..start + size).contains(&address) {
                return Ok(raw + address - start);
            }
        }
        Err("an address outside of the program file".into())
    };
    let directories = optional + if u16_at(exe, optional)? == 0x20B { 112 } else { 96 };
    let cli = u32_at(exe, directories + 14 * 8)?;
    if cli == 0 {
        return Err("not a .NET program file".into());
    }
    let cli = place(cli)?;
    let (meta, files) = (place(u32_at(exe, cli + 8)?)?, u32_at(exe, cli + 24)?);
    if files == 0 {
        return Ok(vec![]);
    }
    let files = place(files)?;

    let mut stream = meta + 16 + u32_at(exe, meta + 12)?;
    let (mut tables, mut strings) = (None, None);
    let count = u16_at(exe, stream + 2)?;
    stream += 4;
    for _ in 0..count {
        let start = meta + u32_at(exe, stream)?;
        let name: Vec<u8> = exe.get(stream + 8..).unwrap_or_default().iter().copied().take_while(|b| *b != 0).take(32).collect();
        match &name[..] {
            b"#~" => tables = Some(start),
            b"#Strings" => strings = Some(start),
            _ => {}
        }
        stream += 8 + (name.len() / 4 + 1) * 4;
    }
    let (Some(tables), Some(strings)) = (tables, strings) else { return Err("the program file has no tables".into()) };

    let wide = at::<1>(exe, tables + 6)?[0] as usize;
    let valid = u64::from_le_bytes(at(exe, tables + 8)?);
    let mut rows = [0usize; 64];
    let mut o = tables + 24;
    for (t, n) in rows.iter_mut().enumerate() {
        if valid >> t & 1 == 1 {
            *n = u32_at(exe, o)?;
            o += 4;
        }
    }
    let width = |c: &C| match c {
        C::N(n) => *n,
        C::Str => 2 + 2 * (wide & 1),
        C::Guid => 2 + 2 * (wide >> 1 & 1),
        C::Blob => 2 + 2 * (wide >> 2 & 1),
        C::T(t) => 2 + 2 * (rows[*t] > 0xFFFF) as usize,
        C::Any(bits, of) => 2 + 2 * of.iter().any(|t| rows[*t] >= 1 << (16 - bits)) as usize,
    };
    const MANIFEST: usize = 0x28;
    o += (0..MANIFEST).map(|t| rows[t] * columns(t).iter().map(width).sum::<usize>()).sum::<usize>();
    let c = columns(MANIFEST);
    let (row, name_wide) = (c.iter().map(width).sum::<usize>(), width(&c[2]) == 4);
    let mut found = vec![];
    for i in 0..rows[MANIFEST] {
        let r = o + i * row;
        let (offset, name) = (u32_at(exe, r)?, if name_wide { u32_at(exe, r + 8)? } else { u16_at(exe, r + 8)? });
        let elsewhere = r + 8 + width(&c[2]);
        if (if width(&c[3]) == 4 { u32_at(exe, elsewhere)? } else { u16_at(exe, elsewhere)? }) != 0 {
            continue; // in another file
        }
        let name: Vec<u8> = exe.get(strings + name..).unwrap_or_default().iter().copied().take_while(|b| *b != 0).collect();
        let start = files + offset;
        let data = exe.get(start + 4..).and_then(|d| d.get(..u32_at(exe, start).ok()?)).ok_or("a file inside the program ends too early")?;
        found.push((String::from_utf8_lossy(&name).into_owned(), data));
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn other_files_are_refused() {
        assert!(resources(b"").is_err());
        assert!(resources(&[0; 4096]).is_err());
        let mut b = vec![0; 4096];
        b[..2].copy_from_slice(b"MZ");
        b[0x3C] = 0x80;
        b[0x80..0x84].copy_from_slice(b"PE\0\0");
        assert_eq!(resources(&b), Err("not a .NET program file".into()));
        b[0x3C..0x40].fill(0xFF);
        assert!(resources(&b).is_err());
    }
}
