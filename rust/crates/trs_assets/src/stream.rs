//! The asset thread (PLATFORM_ARCHITECTURE.md §7): reads, decodes and pads off the render and simulation threads.
//! Requests go in on a channel and results come back on another, in request order; the caller polls them each frame.
//! Textures come back already extruded by [`atlas::PAD`], ready for the atlas.

use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::{atlas, AssetError, AssetRoot, Font, Sound, Texture};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Returned extruded by `atlas::PAD`.
    Texture,
    Font,
    Sound,
}

#[derive(Clone, Debug)]
pub struct Request {
    /// The caller's own id, returned with the result.
    pub id: u64,
    pub key: String,
    pub kind: Kind,
}

#[derive(Debug)]
pub enum Loaded {
    Texture(Texture),
    Font(Box<Font>),
    Sound(Sound),
}

#[derive(Debug)]
pub struct Response {
    pub id: u64,
    pub key: String,
    pub result: Result<Loaded, AssetError>,
    /// Read and decode time on the asset thread.
    pub took: Duration,
}

pub struct AssetThread {
    requests: Option<Sender<Request>>,
    responses: Receiver<Response>,
    handle: Option<JoinHandle<()>>,
}

impl AssetThread {
    pub fn spawn(root: Arc<AssetRoot>) -> Self {
        let (req_tx, req_rx) = channel::<Request>();
        let (res_tx, res_rx) = channel::<Response>();
        let handle = std::thread::Builder::new()
            .name("assets".into())
            .spawn(move || {
                for req in req_rx {
                    let start = Instant::now();
                    let result = load(&root, &req);
                    let response = Response { id: req.id, key: req.key, result, took: start.elapsed() };
                    if res_tx.send(response).is_err() {
                        break;
                    }
                }
            })
            .expect("spawn the asset thread");
        Self { requests: Some(req_tx), responses: res_rx, handle: Some(handle) }
    }

    pub fn request(&self, id: u64, key: impl Into<String>, kind: Kind) {
        if let Some(tx) = &self.requests {
            // The thread only stops when this side drops, so a send cannot fail while `self` lives.
            let _ = tx.send(Request { id, key: key.into(), kind });
        }
    }

    /// The next finished result, if any; never blocks.
    pub fn poll(&self) -> Option<Response> {
        match self.responses.try_recv() {
            Ok(r) => Some(r),
            Err(TryRecvError::Empty | TryRecvError::Disconnected) => None,
        }
    }

    /// Waits up to `timeout` for the next result (tests and loading screens).
    pub fn wait(&self, timeout: Duration) -> Option<Response> {
        self.responses.recv_timeout(timeout).ok()
    }
}

impl Drop for AssetThread {
    fn drop(&mut self) {
        // Closing the request channel ends the thread's loop after the request it is on.
        self.requests.take();
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn load(root: &AssetRoot, req: &Request) -> Result<Loaded, AssetError> {
    let bytes = root.read(&req.key)?;
    Ok(match req.kind {
        Kind::Texture => Loaded::Texture(atlas::extrude(&Texture::from_xnb(&bytes)?, atlas::PAD)),
        Kind::Font => Loaded::Font(Box::new(Font::from_xnb(&bytes)?)),
        Kind::Sound => Loaded::Sound(Sound::from_xnb(&bytes)?),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::texture::build_color_object;
    use crate::xnb::build_uncompressed;

    #[test]
    fn loads_in_order_and_reports_errors() {
        let d = std::env::temp_dir().join(format!("trs-assets-stream-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("Images")).unwrap();
        let mut obj = vec![1];
        obj.extend(build_color_object(1, 1, &[1, 2, 3, 4]));
        std::fs::write(d.join("Images/One.xnb"), build_uncompressed(&["Texture2DReader"], &obj)).unwrap();
        std::fs::write(d.join("Images/Bad.xnb"), b"XNBw\x05\x00junk").unwrap();
        std::fs::write(d.join("Images/Font.xnb"), crate::font::tests::tiny_font()).unwrap();

        let t = AssetThread::spawn(Arc::new(AssetRoot::new(&d).unwrap()));
        t.request(1, "Images/One", Kind::Texture);
        t.request(2, "Images/Bad", Kind::Texture);
        t.request(3, "Images/Missing", Kind::Texture);
        t.request(4, "Images/Font", Kind::Font);
        let got: Vec<Response> = (0..4).map(|_| t.wait(Duration::from_secs(5)).expect("result")).collect();
        assert_eq!(got.iter().map(|r| r.id).collect::<Vec<_>>(), [1, 2, 3, 4]);
        match &got[0].result {
            Ok(Loaded::Texture(tex)) => {
                assert_eq!((tex.width, tex.height), (1 + 2 * atlas::PAD, 1 + 2 * atlas::PAD));
                assert!(tex.rgba.chunks(4).all(|p| p == [1, 2, 3, 4]));
            }
            other => panic!("{other:?}"),
        }
        assert!(got[1].result.is_err());
        assert!(matches!(got[2].result, Err(AssetError::NotFound(_))));
        assert!(matches!(got[3].result, Ok(Loaded::Font(_))));
        assert!(t.poll().is_none());
        drop(t);
        let _ = std::fs::remove_dir_all(&d);
    }
}
