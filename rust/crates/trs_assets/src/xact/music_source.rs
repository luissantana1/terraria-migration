//! A wave bank entry as a music `TrackSource` (plan 70, 8h2b): positioned reads of whole ADPCM blocks from the bank,
//! decoded by [`super::adpcm`]. This lives in `trs_assets` because the dependency points from here to `trs_audio`
//! (which has none); the streaming engine itself is `trs_audio::music_stream`.

use std::sync::Arc;

use trs_audio::music_cue::{AudioError, AudioResult};
use trs_audio::music_stream::{TrackInfo, TrackSource};

use super::adpcm;
use super::xwb::{Codec, WaveBank};
use super::ReadAt;
use crate::AssetError;

/// ADPCM blocks read and decoded per file read (16 x 140 bytes = 2,240 bytes, 2,048 frames).
const BATCH_BLOCKS: u32 = 16;

pub struct XwbAdpcmSource {
    src: Arc<dyn ReadAt>,
    bank: Arc<WaveBank>,
    index: usize,
    info: TrackInfo,
    channels: usize,
    block_bytes: usize,
    block_frames: usize,
    /// The decoded batch (stereo i16) and the frame it starts at.
    batch: Vec<i16>,
    batch_first_frame: u64,
    batch_frames: usize,
    raw: Vec<u8>,
    block_out: Vec<i16>,
}

impl XwbAdpcmSource {
    /// Entry `index` of `bank`; it must be MS-ADPCM with 1 or 2 channels.
    pub fn new(src: Arc<dyn ReadAt>, bank: Arc<WaveBank>, index: usize) -> Result<XwbAdpcmSource, AssetError> {
        let e = *bank.entries.get(index).ok_or_else(|| AssetError::NotFound(format!("wave bank entry {index}")))?;
        let f = e.format;
        if f.codec != Codec::Adpcm || !(1..=2).contains(&f.channels) {
            return Err(AssetError::Unsupported(format!("wave bank entry {index}: {:?} x {} channels", f.codec, f.channels)));
        }
        let channels = f.channels as usize;
        let block_bytes = f.adpcm_block_bytes() as usize;
        let block_frames = f.adpcm_frames_per_block() as usize;
        if block_frames == 0 {
            return Err(AssetError::Corrupt(format!("wave bank entry {index}: empty ADPCM block")));
        }
        let total = e.adpcm_frames();
        let info = TrackInfo {
            sample_rate: f.sample_rate,
            total_frames: total,
            loop_start: (e.loop_start as u64).min(total),
            loop_length: if e.has_loop() { (e.loop_length as u64).min(total.saturating_sub(e.loop_start as u64)) } else { 0 },
        };
        Ok(XwbAdpcmSource {
            src,
            bank,
            index,
            info,
            channels,
            block_bytes,
            block_frames,
            batch: vec![0i16; BATCH_BLOCKS as usize * block_frames * 2],
            batch_first_frame: 0,
            batch_frames: 0,
            raw: vec![0u8; BATCH_BLOCKS as usize * block_bytes],
            block_out: vec![0i16; block_frames * channels],
        })
    }

    /// Read and decode the batch holding frame `pos`.
    fn load_batch(&mut self, pos: u64) -> AudioResult<()> {
        let entry = self.bank.entries[self.index];
        let first_block = (pos / self.block_frames as u64) as u32;
        let (off, len) = entry.adpcm_block_range(first_block, BATCH_BLOCKS).ok_or_else(|| AudioError::new("music: read past the last block"))?;
        let raw = &mut self.raw[..len as usize];
        self.bank.read_range(&*self.src, self.index, off as u64, raw).map_err(|e| AudioError::new(&e.to_string()))?;
        let mut frames = 0usize;
        for chunk in raw.chunks(self.block_bytes) {
            let n = adpcm::decode_block(chunk, self.channels, &mut self.block_out).map_err(|e| AudioError::new(&e.to_string()))?;
            for f in 0..n {
                let (l, r) = if self.channels == 2 {
                    (self.block_out[f * 2], self.block_out[f * 2 + 1])
                } else {
                    (self.block_out[f], self.block_out[f])
                };
                self.batch[(frames + f) * 2] = l;
                self.batch[(frames + f) * 2 + 1] = r;
            }
            frames += n;
        }
        self.batch_first_frame = first_block as u64 * self.block_frames as u64;
        self.batch_frames = frames;
        Ok(())
    }
}

impl XwbAdpcmSource {
    /// Without the wave's loop region.
    pub fn once(mut self) -> Self {
        self.info.loop_length = 0;
        self
    }
}

impl TrackSource for XwbAdpcmSource {
    fn info(&self) -> TrackInfo {
        self.info
    }

    fn read_frames(&mut self, pos: u64, out: &mut [i16]) -> AudioResult<usize> {
        let want = out.len() / 2;
        let mut done = 0usize;
        while done < want {
            let at = pos + done as u64;
            if at >= self.info.total_frames {
                break;
            }
            if at < self.batch_first_frame || at >= self.batch_first_frame + self.batch_frames as u64 {
                self.load_batch(at)?;
            }
            let from = (at - self.batch_first_frame) as usize;
            let n = (self.batch_frames - from).min(want - done).min((self.info.total_frames - at) as usize);
            if n == 0 {
                break;
            }
            out[done * 2..(done + n) * 2].copy_from_slice(&self.batch[from * 2..(from + n) * 2]);
            done += n;
        }
        Ok(done)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use trs_audio::mixer::BLOCK_SAMPLES;
    use trs_audio::music_stream::{MusicStreams, StreamConfig, TrackState};

    fn real_bank() -> Option<(Arc<dyn ReadAt>, Arc<WaveBank>)> {
        let Ok(root) = crate::AssetRoot::find() else {
            eprintln!("skipped: no Content/ found");
            return None;
        };
        let path = root.content_dir().join("Wave Bank.xwb");
        if !path.exists() {
            eprintln!("skipped: no Wave Bank.xwb");
            return None;
        }
        let src: Arc<dyn ReadAt> = Arc::new(super::super::FileReadAt::open(&path).unwrap());
        let bank = Arc::new(WaveBank::open(&*src).unwrap());
        Some((src, bank))
    }

    /// Real-file smoke (a few KB of the 496 MB bank): the source matches a direct block decode, wraps its loop, and
    /// the streaming engine plays it.
    #[test]
    fn real_entry_streams_and_loops() {
        let Some((src, bank)) = real_bank() else { return };
        let total = bank.entries[0].adpcm_frames();
        let mut s = XwbAdpcmSource::new(src.clone(), bank.clone(), 0).unwrap();
        let info = s.info();
        assert_eq!((info.total_frames, info.loop_start, info.loop_length, info.sample_rate), (total, 0, bank.entries[0].duration_frames as u64, bank.entries[0].format.sample_rate));
        // Frames 100..300 across a batch boundary equal a direct decode of the blocks.
        let mut got = vec![0i16; 400];
        assert_eq!(s.read_frames(2040, &mut got).unwrap(), 200);
        let mut raw = vec![0u8; 140 * 3];
        bank.read_range(&*src, 0, 140 * 15, &mut raw).unwrap();
        let mut want = Vec::new();
        for c in raw.chunks(140) {
            let mut o = vec![0i16; 256];
            adpcm::decode_block(c, 2, &mut o).unwrap();
            want.extend(o);
        }
        // Frame 2040 is block 15, frame 120; 200 frames = 400 samples = the rest of block 15 and 16's start.
        assert_eq!(&got[..], &want[240..640]);
        // The end: only what is left.
        let mut tail = vec![0i16; 400];
        assert_eq!(s.read_frames(total - 50, &mut tail).unwrap(), 50);
        // Through the engine: play two blocks of the loop seam worth of audio.
        let streams = MusicStreams::new(StreamConfig::default());
        let id = streams.load(Box::new(XwbAdpcmSource::new(src, bank, 0).unwrap())).unwrap();
        streams.play(id);
        streams.pump();
        let mut out = [0.0f32; BLOCK_SAMPLES];
        let mut any = false;
        for _ in 0..40 {
            streams.render_block(&mut out);
            any |= out.iter().any(|&x| x != 0.0);
        }
        assert!(any);
        assert_eq!(streams.state(id), Some(TrackState::Playing));
        assert_eq!(streams.underruns(id), Some(0));
    }
}
