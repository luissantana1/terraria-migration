//! `LegacySoundPlayer` part B (plan 70, 8h4b). Stub until the part is built.
use crate::backend::{AudioBackend, SoundHandle};
use crate::legacy_player::{ArmResult, LegacySoundPlayer, PlayCtx};

impl LegacySoundPlayer {
    pub(crate) fn arm_b(&mut self, _c: &mut PlayCtx) -> ArmResult {
        Ok(None)
    }

    pub fn stop_ambient_sounds(&mut self, _be: &mut dyn AudioBackend) {}

    pub fn does_sound_scale_with_ambient_volume(sound_type: i32) -> bool {
        matches!(sound_type, 30..=35 | 39 | 43..=46 | 67..=69)
    }

    pub fn get_trackable_sound_by_style_id(&self, id: i32) -> Option<SoundHandle> {
        usize::try_from(id).ok().and_then(|i| self.assets.trackable.get(i).copied().flatten())
    }
}
