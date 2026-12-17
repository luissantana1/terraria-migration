//! XACT3 readers for the game's music (plan 70, step 8h1). Only the music is in XACT: `Wave Bank.xwb` holds 104
//! MS-ADPCM stereo streams, `Sound Bank.xsb` names them as cues; every sound effect is a plain XNB (`sound.rs`).
//!
//! - [`xwb`]: the wave bank (header, bank data, entry metadata, loop region, MS-ADPCM block math) and positioned
//!   reads of an entry range through [`ReadAt`]. The bank is 496 MB: nothing here reads it whole.
//!
//! - [`adpcm`]: the MS-ADPCM block decoder (8h1c).
//! - [`music_source`]: a wave bank entry as a streaming `TrackSource` for `trs_audio` (8h2b).
//!
//! - [`cue_bank`]: the three files opened together, a cue name to its track source (8h9).
//! - [`xsb`] and [`xgs`]: the sound bank (cues, sounds, wave references, volume bytes) and the engine settings
//!   (categories, variables, the `Volume` RPC curve), with the volume math in `trs_audio::xact_math` (8h1b, g2).

pub mod adpcm;
pub mod cue_bank;
pub mod music_source;
pub mod xgs;
pub mod xsb;
pub mod xwb;

mod cursor;

use crate::AssetError;

/// Positioned reads of a file (or any byte source). Shared by `&self` so one source can serve several decoder
/// threads; implementations must not depend on a seek position.
pub trait ReadAt: Send + Sync {
    /// Total length in bytes.
    fn len(&self) -> Result<u64, AssetError>;

    /// Fill `buf` from `offset`. A range past the end is [`AssetError::Truncated`].
    fn read_exact_at(&self, offset: u64, buf: &mut [u8]) -> Result<(), AssetError>;

    fn is_empty(&self) -> Result<bool, AssetError> {
        Ok(self.len()? == 0)
    }
}

/// [`ReadAt`] over an open file.
pub struct FileReadAt {
    file: std::fs::File,
    len: u64,
}

impl FileReadAt {
    pub fn open(path: &std::path::Path) -> Result<FileReadAt, AssetError> {
        let file = std::fs::File::open(path).map_err(|e| AssetError::Io(format!("{}: {e}", path.display())))?;
        let len = file.metadata().map_err(|e| AssetError::Io(e.to_string()))?.len();
        Ok(FileReadAt { file, len })
    }
}

impl ReadAt for FileReadAt {
    fn len(&self) -> Result<u64, AssetError> {
        Ok(self.len)
    }

    fn read_exact_at(&self, offset: u64, buf: &mut [u8]) -> Result<(), AssetError> {
        let end = offset.checked_add(buf.len() as u64).ok_or(AssetError::Truncated)?;
        if end > self.len {
            return Err(AssetError::Truncated);
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::FileExt;
            self.file.read_exact_at(buf, offset).map_err(|e| AssetError::Io(e.to_string()))
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::FileExt;
            let mut done = 0usize;
            while done < buf.len() {
                let n = self
                    .file
                    .seek_read(&mut buf[done..], offset + done as u64)
                    .map_err(|e| AssetError::Io(e.to_string()))?;
                if n == 0 {
                    return Err(AssetError::Truncated);
                }
                done += n;
            }
            Ok(())
        }
    }
}

/// [`ReadAt`] over bytes in memory (tests, small banks).
pub struct MemReadAt(pub Vec<u8>);

impl ReadAt for MemReadAt {
    fn len(&self) -> Result<u64, AssetError> {
        Ok(self.0.len() as u64)
    }

    fn read_exact_at(&self, offset: u64, buf: &mut [u8]) -> Result<(), AssetError> {
        let end = offset.checked_add(buf.len() as u64).ok_or(AssetError::Truncated)?;
        if end > self.0.len() as u64 {
            return Err(AssetError::Truncated);
        }
        buf.copy_from_slice(&self.0[offset as usize..end as usize]);
        Ok(())
    }
}
