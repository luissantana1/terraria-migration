//! Plan 72, 10a.12: the profile actions, a typed up-frame (kind 0x92, fixed 1024 bytes, `csharp/common/PortDiag/ProfileActions.cs`).
//! The managed host keeps the `.plr` and `.wld` writers until step 15 (decision Q5); the client asks it to do what vanilla's menu
//! screens do to the files, naming the file by the path of the host's own 0x8C list. No snapshot field, no command kind, no input bit.
//!
//! Layout: kind u8 0x92; action u8; path (u16 length, UTF-8); text (u16 length, UTF-8); zero padding to 1024 bytes.

/// The frame kind.
pub const PROFILE_KIND: u8 = 0x92;
/// The fixed payload length (never the 80-byte input frame or the tile request).
pub const PROFILE_BYTES: usize = 1024;

/// What the client asks of the host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProfileAction {
    /// `Main.SelectPlayer`: the file's character becomes the linked player.
    SelectCharacter(String),
    /// `PlayerFileData.ToggleFavorite`.
    FavoriteCharacter(String),
    /// `PlayerFileData.Rename` (the name, then the `.plr` save).
    RenameCharacter(String, String),
    /// `Main.ErasePlayer` (the `.plr`, its `.bak` and the map directory).
    DeleteCharacter(String),
    /// `Player.SavePlayer(ActivePlayerFileData)`: the autosave, the save on Save and Quit and on exit.
    SaveCharacter,
    /// `WorldFileData.ToggleFavorite`.
    FavoriteWorld(String),
    /// `Main.EraseWorld` (to the recycle bin, with the `.bak` files).
    DeleteWorld(String),
}

impl ProfileAction {
    fn parts(&self) -> (u8, &str, &str) {
        match self {
            ProfileAction::SelectCharacter(p) => (1, p, ""),
            ProfileAction::FavoriteCharacter(p) => (2, p, ""),
            ProfileAction::RenameCharacter(p, t) => (3, p, t),
            ProfileAction::DeleteCharacter(p) => (4, p, ""),
            ProfileAction::SaveCharacter => (5, "", ""),
            ProfileAction::FavoriteWorld(p) => (6, p, ""),
            ProfileAction::DeleteWorld(p) => (8, p, ""),
        }
    }
}

/// The payload of `a`. A path or text that does not fit is an error (a path of a real profile is far shorter).
pub fn encode_profile(a: &ProfileAction) -> Result<Vec<u8>, String> {
    let (action, path, text) = a.parts();
    let mut b = vec![PROFILE_KIND, action];
    for s in [path, text] {
        let n = s.len();
        if b.len() + 2 + n > PROFILE_BYTES {
            return Err(format!("profile action {action}: the text does not fit ({n} bytes)"));
        }
        b.extend_from_slice(&(n as u16).to_le_bytes());
        b.extend_from_slice(s.as_bytes());
    }
    b.resize(PROFILE_BYTES, 0);
    Ok(b)
}

/// The inverse of [`encode_profile`] (the tests and the host's reader agree).
pub fn decode_profile(b: &[u8]) -> Result<ProfileAction, String> {
    if b.len() != PROFILE_BYTES || b[0] != PROFILE_KIND {
        return Err("not a profile frame".into());
    }
    let mut at = 2;
    let mut next = || -> Result<String, String> {
        let n = u16::from_le_bytes([b[at], b[at + 1]]) as usize;
        let s = b.get(at + 2..at + 2 + n).ok_or("profile frame text is cut")?;
        at += 2 + n;
        Ok(String::from_utf8_lossy(s).into_owned())
    };
    let path = next()?;
    let text = next()?;
    Ok(match b[1] {
        1 => ProfileAction::SelectCharacter(path),
        2 => ProfileAction::FavoriteCharacter(path),
        3 => ProfileAction::RenameCharacter(path, text),
        4 => ProfileAction::DeleteCharacter(path),
        5 => ProfileAction::SaveCharacter,
        6 => ProfileAction::FavoriteWorld(path),
        8 => ProfileAction::DeleteWorld(path),
        n => return Err(format!("profile action {n} is unknown")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_action_round_trips_in_a_1024_byte_frame() {
        for a in [
            ProfileAction::SelectCharacter("/p/Players/a.plr".into()),
            ProfileAction::FavoriteCharacter("/p/b.plr".into()),
            ProfileAction::RenameCharacter("/p/c.plr".into(), "Nüwe".into()),
            ProfileAction::DeleteCharacter("/p/d.plr".into()),
            ProfileAction::SaveCharacter,
            ProfileAction::FavoriteWorld("/p/W.wld".into()),
            ProfileAction::DeleteWorld("/p/X.wld".into()),
        ] {
            let b = encode_profile(&a).unwrap();
            assert_eq!(b.len(), PROFILE_BYTES);
            assert_eq!(decode_profile(&b).unwrap(), a);
        }
    }

    #[test]
    fn a_text_that_does_not_fit_is_refused() {
        assert!(encode_profile(&ProfileAction::RenameCharacter("p".into(), "x".repeat(2000))).is_err());
    }
}
