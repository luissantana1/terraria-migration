//! The XACT3 wave bank (`.xwb`) reader (plan 70, 8h1a). Layout as read from the game's `Wave Bank.xwb` (version 46,
//! header version 44), all little endian:
//!
//! ```text
//! 0   "WBND", version u32, header version u32, 5 segments x (offset u32, length u32)
//!     segments: 0 bank data, 1 entry metadata, 2 seek tables, 3 entry names, 4 wave data
//! bank data (96 bytes): flags u32, entry count u32, name [64], metadata element size u32, name element size u32,
//!     alignment u32, compact format u32, build time u64
//! entry metadata (24 bytes each): flags:4 + duration:28 (in sample frames), format u32, play offset u32, play length u32,
//!     loop start u32, loop length u32   (play offset is relative to the wave data segment; loop in sample frames)
//! format u32: tag:2 (0 PCM, 1 XMA, 2 ADPCM, 3 WMA), channels:3, sample rate:18, block align:8, bits per sample:1
//! ```
//!
//! Only streaming, non-compact banks are read (what the game ships); compact banks and in-memory banks are rejected
//! with [`AssetError::Unsupported`]. Entry names (segment 3) and seek tables (segment 2) are not read: the cues name
//! the waves (the sound bank, 8h1b) and the ADPCM block math below replaces the seek table.
//!
//! MS-ADPCM: the format's block-align field is stored without the header: a block is
//! `(field + 22) * channels` bytes (48 gives 70 per channel, 140 for stereo) and holds
//! `(bytes per channel - 7) * 2 + 2` sample frames (128).

use super::ReadAt;
use crate::AssetError;

pub const MAGIC: &[u8; 4] = b"WBND";
const HEADER_LEN: usize = 52;
const BANK_DATA_LEN: usize = 96;
const ENTRY_LEN: usize = 24;
const SEGMENTS: usize = 5;

/// Bank flags (`WAVEBANKDATA.dwFlags`).
pub const FLAG_STREAMING: u32 = 0x1;
pub const FLAG_ENTRY_NAMES: u32 = 0x1_0000;
pub const FLAG_COMPACT: u32 = 0x2_0000;
pub const FLAG_SEEK_TABLES: u32 = 0x8_0000;

/// A hard cap on the entry count, so a corrupt header cannot ask for gigabytes of metadata.
const MAX_ENTRIES: u32 = 1 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codec {
    Pcm,
    Xma,
    Adpcm,
    Wma,
}

/// An entry's `WAVEBANKMINIWAVEFORMAT`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WaveFormat {
    pub codec: Codec,
    pub channels: u8,
    pub sample_rate: u32,
    /// The stored block-align field (for ADPCM, 48 in the game's bank).
    pub block_align_field: u8,
    /// Bits per sample flag: false 8 bit, true 16 bit.
    pub sixteen_bit: bool,
}

impl WaveFormat {
    fn from_bits(v: u32) -> WaveFormat {
        WaveFormat {
            codec: match v & 3 {
                0 => Codec::Pcm,
                1 => Codec::Xma,
                2 => Codec::Adpcm,
                _ => Codec::Wma,
            },
            channels: ((v >> 2) & 7) as u8,
            sample_rate: (v >> 5) & 0x3_ffff,
            block_align_field: ((v >> 23) & 0xff) as u8,
            sixteen_bit: (v >> 31) != 0,
        }
    }

    /// Bytes of one MS-ADPCM block, all channels (`(field + 22) * channels`: 140 for the game's stereo).
    pub fn adpcm_block_bytes(&self) -> u32 {
        (self.block_align_field as u32 + 22) * self.channels as u32
    }

    /// Sample frames in one MS-ADPCM block (`(bytes per channel - 7) * 2 + 2`: 128 for the game's bank).
    /// 0 when the format has no channels or a block too small for its header.
    pub fn adpcm_frames_per_block(&self) -> u32 {
        if self.channels == 0 {
            return 0;
        }
        let per_channel = self.block_align_field as u32 + 22;
        if per_channel < 7 {
            return 0;
        }
        (per_channel - 7) * 2 + 2
    }
}

/// One wave in the bank.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WaveEntry {
    pub format: WaveFormat,
    /// The 4 flag bits of the first metadata word.
    pub flags: u8,
    /// Duration in sample frames (the high 28 bits of the first word).
    pub duration_frames: u32,
    /// Byte offset of the stream inside the wave data segment.
    pub play_offset: u32,
    pub play_length: u32,
    /// Loop region in sample frames; `loop_length == 0` is no loop.
    pub loop_start: u32,
    pub loop_length: u32,
}

impl WaveEntry {
    pub fn has_loop(&self) -> bool {
        self.loop_length > 0
    }

    /// Whole ADPCM blocks in the stream (`play_length / block bytes`; 0 for a non-ADPCM entry).
    pub fn adpcm_blocks(&self) -> u32 {
        let b = self.format.adpcm_block_bytes();
        if self.format.codec != Codec::Adpcm || b == 0 {
            return 0;
        }
        self.play_length / b
    }

    /// Sample frames the whole ADPCM blocks decode to.
    pub fn adpcm_frames(&self) -> u64 {
        self.adpcm_blocks() as u64 * self.format.adpcm_frames_per_block() as u64
    }

    /// Byte range inside the entry (offset, length) of `count` ADPCM blocks from `first_block`, clipped to the stream.
    /// `None` for a non-ADPCM entry or a start past the last block.
    pub fn adpcm_block_range(&self, first_block: u32, count: u32) -> Option<(u32, u32)> {
        let total = self.adpcm_blocks();
        if first_block >= total {
            return None;
        }
        let n = count.min(total - first_block);
        let b = self.format.adpcm_block_bytes();
        Some((first_block * b, n * b))
    }
}

/// A parsed wave bank: the header facts and the entry table. Holds no audio data.
#[derive(Clone, Debug)]
pub struct WaveBank {
    pub version: u32,
    pub header_version: u32,
    pub name: String,
    pub flags: u32,
    pub alignment: u32,
    /// Build time (a Windows FILETIME), as stored.
    pub build_time: u64,
    /// File offset and length of the wave data segment.
    pub wave_data_offset: u64,
    pub wave_data_len: u64,
    pub entries: Vec<WaveEntry>,
}

fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

impl WaveBank {
    /// Read the header, the bank data and the entry metadata (three small reads) from `src`.
    pub fn open(src: &dyn ReadAt) -> Result<WaveBank, AssetError> {
        let file_len = src.len()?;
        let mut h = [0u8; HEADER_LEN];
        src.read_exact_at(0, &mut h)?;
        if &h[0..4] == b"DNBW" {
            return Err(AssetError::Unsupported("big-endian wave bank".into()));
        }
        if &h[0..4] != MAGIC {
            return Err(AssetError::Corrupt("wave bank: bad magic".into()));
        }
        let version = u32_at(&h, 4);
        let header_version = u32_at(&h, 8);
        if header_version != 44 || !(44..=46).contains(&version) {
            return Err(AssetError::Unsupported(format!("wave bank version {version}, header version {header_version}")));
        }
        let mut seg = [(0u64, 0u64); SEGMENTS];
        for (i, s) in seg.iter_mut().enumerate() {
            *s = (u32_at(&h, 12 + 8 * i) as u64, u32_at(&h, 16 + 8 * i) as u64);
            if s.0 + s.1 > file_len {
                return Err(AssetError::Truncated);
            }
        }
        if seg[0].1 != BANK_DATA_LEN as u64 {
            return Err(AssetError::Corrupt(format!("wave bank: bank data is {} bytes, expected {BANK_DATA_LEN}", seg[0].1)));
        }
        let mut bd = [0u8; BANK_DATA_LEN];
        src.read_exact_at(seg[0].0, &mut bd)?;
        let flags = u32_at(&bd, 0);
        let count = u32_at(&bd, 4);
        let name_raw = &bd[8..72];
        let name_end = name_raw.iter().position(|&c| c == 0).unwrap_or(name_raw.len());
        let name = String::from_utf8_lossy(&name_raw[..name_end]).into_owned();
        let meta_size = u32_at(&bd, 72);
        let alignment = u32_at(&bd, 80);
        let build_time = u64::from_le_bytes(bd[88..96].try_into().unwrap());
        if flags & FLAG_COMPACT != 0 || u32_at(&bd, 84) != 0 {
            return Err(AssetError::Unsupported("compact wave bank".into()));
        }
        if flags & FLAG_STREAMING == 0 {
            return Err(AssetError::Unsupported("in-memory wave bank (only streaming banks are read)".into()));
        }
        if meta_size != ENTRY_LEN as u32 {
            return Err(AssetError::Corrupt(format!("wave bank: entry metadata size {meta_size}, expected {ENTRY_LEN}")));
        }
        if count > MAX_ENTRIES {
            return Err(AssetError::Corrupt(format!("wave bank: {count} entries")));
        }
        let need = count as u64 * ENTRY_LEN as u64;
        if seg[1].1 < need {
            return Err(AssetError::Truncated);
        }
        let mut meta = vec![0u8; need as usize];
        src.read_exact_at(seg[1].0, &mut meta)?;
        let mut entries = Vec::with_capacity(count as usize);
        for i in 0..count as usize {
            let m = &meta[i * ENTRY_LEN..(i + 1) * ENTRY_LEN];
            let fd = u32_at(m, 0);
            let e = WaveEntry {
                format: WaveFormat::from_bits(u32_at(m, 4)),
                flags: (fd & 0xf) as u8,
                duration_frames: fd >> 4,
                play_offset: u32_at(m, 8),
                play_length: u32_at(m, 12),
                loop_start: u32_at(m, 16),
                loop_length: u32_at(m, 20),
            };
            if e.play_offset as u64 + e.play_length as u64 > seg[4].1 {
                return Err(AssetError::Corrupt(format!("wave bank: entry {i} lies outside the wave data")));
            }
            entries.push(e);
        }
        Ok(WaveBank {
            version,
            header_version,
            name,
            flags,
            alignment,
            build_time,
            wave_data_offset: seg[4].0,
            wave_data_len: seg[4].1,
            entries,
        })
    }

    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    /// Read `buf.len()` bytes of entry `index`'s stream starting `start` bytes into it (a positioned read of the
    /// range, nothing more).
    pub fn read_range(&self, src: &dyn ReadAt, index: usize, start: u64, buf: &mut [u8]) -> Result<(), AssetError> {
        let e = self.entries.get(index).ok_or_else(|| AssetError::NotFound(format!("wave bank entry {index}")))?;
        let end = start.checked_add(buf.len() as u64).ok_or(AssetError::Truncated)?;
        if end > e.play_length as u64 {
            return Err(AssetError::Corrupt(format!("wave bank: range {start}..{end} outside entry {index} ({} bytes)", e.play_length)));
        }
        src.read_exact_at(self.wave_data_offset + e.play_offset as u64 + start, buf)
    }
}

#[cfg(test)]
mod tests {
    use super::super::MemReadAt;
    use super::*;

    /// One entry of a synthetic bank: `(format bits, duration, play offset, play length, loop start, loop length)`.
    type Row = (u32, u32, u32, u32, u32, u32);

    fn fmt_bits(tag: u32, ch: u32, rate: u32, ba: u32, bits16: u32) -> u32 {
        tag | (ch << 2) | (rate << 5) | (ba << 23) | (bits16 << 31)
    }

    /// A bank with the game's layout: header 52, bank data at 52, metadata at 148, seek segment empty after it, wave data
    /// at `wave_off` filled with `wave` (byte i = i as u8 unless given).
    fn bank(flags: u32, rows: &[Row], wave_off: u32, wave: &[u8]) -> Vec<u8> {
        let meta_off = 148u32;
        let meta_len = rows.len() as u32 * 24;
        let mut v = vec![0u8; wave_off as usize];
        v[0..4].copy_from_slice(b"WBND");
        v[4..8].copy_from_slice(&46u32.to_le_bytes());
        v[8..12].copy_from_slice(&44u32.to_le_bytes());
        let segs: [(u32, u32); 5] = [(52, 96), (meta_off, meta_len), (meta_off + meta_len, 0), (0, 0), (wave_off, wave.len() as u32)];
        for (i, (o, l)) in segs.iter().enumerate() {
            v[12 + 8 * i..16 + 8 * i].copy_from_slice(&o.to_le_bytes());
            v[16 + 8 * i..20 + 8 * i].copy_from_slice(&l.to_le_bytes());
        }
        v[52..56].copy_from_slice(&flags.to_le_bytes());
        v[56..60].copy_from_slice(&(rows.len() as u32).to_le_bytes());
        v[60..60 + 9].copy_from_slice(b"Test Bank");
        v[124..128].copy_from_slice(&24u32.to_le_bytes());
        v[132..136].copy_from_slice(&2048u32.to_le_bytes());
        v[140..148].copy_from_slice(&0x0123_4567_89ab_cdefu64.to_le_bytes());
        for (i, r) in rows.iter().enumerate() {
            let o = meta_off as usize + i * 24;
            let w = [r.1 << 4, r.0, r.2, r.3, r.4, r.5];
            for (k, x) in w.iter().enumerate() {
                v[o + 4 * k..o + 4 * k + 4].copy_from_slice(&x.to_le_bytes());
            }
        }
        v.extend_from_slice(wave);
        v
    }

    fn stereo_adpcm() -> u32 {
        fmt_bits(2, 2, 44100, 48, 0)
    }

    fn two_entries() -> Vec<u8> {
        let wave: Vec<u8> = (0..4096u32).map(|i| (i % 251) as u8).collect();
        let rows = [
            (stereo_adpcm(), 3 * 128, 0, 3 * 140, 0, 3 * 128),
            (fmt_bits(2, 2, 48000, 48, 0), 2 * 128, 2048, 2 * 140 + 7, 128, 128),
        ];
        bank(FLAG_STREAMING | FLAG_SEEK_TABLES, &rows, 4096, &wave)
    }

    #[test]
    fn parses_header_and_entries() {
        let src = MemReadAt(two_entries());
        let b = WaveBank::open(&src).unwrap();
        assert_eq!((b.version, b.header_version, b.name.as_str(), b.alignment), (46, 44, "Test Bank", 2048));
        assert_eq!(b.build_time, 0x0123_4567_89ab_cdef);
        assert_eq!((b.wave_data_offset, b.wave_data_len, b.entry_count()), (4096, 4096, 2));
        let e = &b.entries[0];
        assert_eq!(e.format.codec, Codec::Adpcm);
        assert_eq!((e.format.channels, e.format.sample_rate, e.format.block_align_field), (2, 44100, 48));
        assert!(!e.format.sixteen_bit);
        assert_eq!((e.duration_frames, e.play_offset, e.play_length), (384, 0, 420));
        assert!(e.has_loop());
        assert_eq!((e.loop_start, e.loop_length), (0, 384));
        assert_eq!(b.entries[1].format.sample_rate, 48000);
        assert_eq!((b.entries[1].loop_start, b.entries[1].loop_length), (128, 128));
    }

    #[test]
    fn adpcm_block_math() {
        let src = MemReadAt(two_entries());
        let b = WaveBank::open(&src).unwrap();
        let e = &b.entries[0];
        assert_eq!(e.format.adpcm_block_bytes(), 140);
        assert_eq!(e.format.adpcm_frames_per_block(), 128);
        assert_eq!((e.adpcm_blocks(), e.adpcm_frames()), (3, 384));
        assert_eq!(e.adpcm_frames(), e.duration_frames as u64);
        // a trailing partial block is not counted
        assert_eq!(b.entries[1].adpcm_blocks(), 2);
        assert_eq!(e.adpcm_block_range(1, 1), Some((140, 140)));
        assert_eq!(e.adpcm_block_range(1, 99), Some((140, 280)));
        assert_eq!(e.adpcm_block_range(3, 1), None);
        // the game's real figures (entries 0 and 1 of Wave Bank.xwb)
        let f = WaveFormat { codec: Codec::Adpcm, channels: 2, sample_rate: 44100, block_align_field: 48, sixteen_bit: false };
        assert_eq!(2_797_620 / f.adpcm_block_bytes(), 19_983);
        assert_eq!(19_983 * f.adpcm_frames_per_block(), 2_557_824);
        // mono: 70 bytes, same frames
        let m = WaveFormat { channels: 1, ..f };
        assert_eq!((m.adpcm_block_bytes(), m.adpcm_frames_per_block()), (70, 128));
        assert_eq!(WaveFormat { channels: 0, ..f }.adpcm_frames_per_block(), 0);
    }

    #[test]
    fn read_range_is_positioned_and_bounded() {
        let src = MemReadAt(two_entries());
        let b = WaveBank::open(&src).unwrap();
        let mut buf = [0u8; 5];
        b.read_range(&src, 1, 3, &mut buf).unwrap();
        let first = 2048 + 3;
        let want: Vec<u8> = (first..first + 5).map(|i| (i % 251) as u8).collect();
        assert_eq!(&buf[..], &want[..]);
        // exactly to the end of the stream is fine, one past is not
        let mut tail = [0u8; 7];
        b.read_range(&src, 1, 280, &mut tail).unwrap();
        assert!(matches!(b.read_range(&src, 1, 281, &mut tail), Err(AssetError::Corrupt(_))));
        assert!(matches!(b.read_range(&src, 2, 0, &mut buf), Err(AssetError::NotFound(_))));
        let mut empty = [0u8; 0];
        b.read_range(&src, 0, 420, &mut empty).unwrap();
    }

    #[test]
    fn rejects_bad_headers() {
        let good = two_entries();
        let mut v = good.clone();
        v[0..4].copy_from_slice(b"XXXX");
        assert!(matches!(WaveBank::open(&MemReadAt(v)), Err(AssetError::Corrupt(_))));
        let mut v = good.clone();
        v[0..4].copy_from_slice(b"DNBW");
        assert!(matches!(WaveBank::open(&MemReadAt(v)), Err(AssetError::Unsupported(_))));
        let mut v = good.clone();
        v[4..8].copy_from_slice(&40u32.to_le_bytes());
        assert!(matches!(WaveBank::open(&MemReadAt(v)), Err(AssetError::Unsupported(_))));
        // compact flag and compact format field
        let mut v = good.clone();
        v[52..56].copy_from_slice(&(FLAG_STREAMING | FLAG_COMPACT).to_le_bytes());
        assert!(matches!(WaveBank::open(&MemReadAt(v)), Err(AssetError::Unsupported(m)) if m.contains("compact")));
        let mut v = good.clone();
        v[136..140].copy_from_slice(&1u32.to_le_bytes());
        assert!(matches!(WaveBank::open(&MemReadAt(v)), Err(AssetError::Unsupported(_))));
        // in-memory bank (type 0)
        let mut v = good.clone();
        v[52..56].copy_from_slice(&0u32.to_le_bytes());
        assert!(matches!(WaveBank::open(&MemReadAt(v)), Err(AssetError::Unsupported(m)) if m.contains("in-memory")));
        // metadata element size
        let mut v = good.clone();
        v[124..128].copy_from_slice(&20u32.to_le_bytes());
        assert!(matches!(WaveBank::open(&MemReadAt(v)), Err(AssetError::Corrupt(_))));
        // an entry past the wave data
        let mut v = good.clone();
        v[148 + 12..148 + 16].copy_from_slice(&9999u32.to_le_bytes());
        assert!(matches!(WaveBank::open(&MemReadAt(v)), Err(AssetError::Corrupt(_))));
        // absurd entry count
        let mut v = good.clone();
        v[56..60].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(matches!(WaveBank::open(&MemReadAt(v)), Err(AssetError::Corrupt(_))));
    }

    #[test]
    fn truncation_is_an_error() {
        let good = two_entries();
        assert!(matches!(WaveBank::open(&MemReadAt(good[..10].to_vec())), Err(AssetError::Truncated)));
        // the wave data segment says 4096 bytes but the file stops earlier
        assert!(matches!(WaveBank::open(&MemReadAt(good[..4200].to_vec())), Err(AssetError::Truncated)));
        // more entries than the metadata segment holds
        let mut v = good;
        v[56..60].copy_from_slice(&5u32.to_le_bytes());
        assert!(matches!(WaveBank::open(&MemReadAt(v)), Err(AssetError::Truncated)));
    }

    /// The real bank: header and metadata ranges only (three small reads). Skipped when the file is absent.
    #[test]
    fn real_wave_bank_header() {
        let Ok(root) = crate::AssetRoot::find() else {
            eprintln!("skipped: no Content/ found");
            return;
        };
        let path = root.content_dir().join("Wave Bank.xwb");
        if !path.exists() {
            eprintln!("skipped: no Wave Bank.xwb");
            return;
        }
        let src = super::super::FileReadAt::open(&path).unwrap();
        let b = WaveBank::open(&src).unwrap();
        assert_eq!((b.version, b.header_version), (46, 44));
        assert_eq!((b.name.as_str(), b.flags, b.alignment), ("Wave Bank", 0x80001, 2048));
        assert_eq!((b.wave_data_offset, b.wave_data_len), (4096, 495_769_600));
        assert_eq!(b.entry_count(), 104);
        let (mut r44100, mut r44101, mut r44099, mut r44102, mut r48000) = (0, 0, 0, 0, 0);
        let mut frames = 0u64;
        for e in &b.entries {
            assert_eq!(e.format.codec, Codec::Adpcm);
            assert_eq!((e.format.channels, e.format.block_align_field), (2, 48));
            assert_eq!(e.format.adpcm_block_bytes(), 140);
            assert_eq!((e.loop_start, e.loop_length), (0, e.duration_frames));
            assert_eq!(e.play_length % 140, 0);
            assert_eq!(e.adpcm_frames(), e.duration_frames as u64);
            frames += e.duration_frames as u64;
            match e.format.sample_rate {
                44100 => r44100 += 1,
                44101 => r44101 += 1,
                44099 => r44099 += 1,
                44102 => r44102 += 1,
                48000 => r48000 += 1,
                r => panic!("unexpected rate {r}"),
            }
        }
        assert_eq!((r44100, r44101, r44099, r44102, r48000), (82, 12, 7, 1, 2));
        assert_eq!(frames, 453_188_224);
        assert_eq!((b.entries[0].play_length, b.entries[0].duration_frames), (2_797_620, 2_557_824));
        assert_eq!((b.entries[1].play_length, b.entries[1].duration_frames), (3_704_400, 3_386_880));
        assert_eq!(b.entries[0].adpcm_blocks(), 19_983);
        assert_eq!(b.entries[1].adpcm_blocks(), 26_460);
        // one tiny positioned read: the first block of entry 0 (140 bytes)
        let mut block = [0u8; 140];
        b.read_range(&src, 0, 0, &mut block).unwrap();
        assert!(block[0] < 7, "block predictor index");
    }
}
