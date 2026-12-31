//! Memory the program no longer needs goes back to the system. Pictures are unpacked by many threads, handed to the graphics card and freed, about a gigabyte
//! with a large mod; the C library keeps what was freed that way for later, and later never comes.

/// So many bytes of pictures have to have gone up since the last time: a few that arrive in play are not worth the work.
const WORTH: u64 = 64 << 20;

#[derive(Default)]
pub struct Spare {
    given_at: u64,
}

impl Spare {
    /// Once a frame: how much has gone up to the card so far, and whether all of it arrived.
    pub fn frame(&mut self, uploaded: u64, all_there: bool) {
        if all_there && uploaded >= self.given_at + WORTH {
            self.given_at = uploaded;
            // Beside the frame: it takes a moment to go through a gigabyte.
            std::thread::spawn(give_back);
        }
    }
}

pub fn give_back() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        extern "C" {
            fn malloc_trim(pad: usize) -> i32;
        }
        let t = std::time::Instant::now();
        // SAFETY: glibc's own, may be called at any time from any thread.
        unsafe { malloc_trim(0) };
        eprintln!("[client] memory no longer needed went back to the system in {:.0} ms", t.elapsed().as_secs_f64() * 1e3);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_after_much_has_gone_up_and_all_is_there() {
        let mut s = Spare::default();
        s.frame(WORTH, false);
        assert_eq!(s.given_at, 0);
        s.frame(WORTH, true);
        assert_eq!(s.given_at, WORTH);
        s.frame(WORTH + 1000, true);
        assert_eq!(s.given_at, WORTH);
    }
}
