//! `TRS_TICK_LOG=path`: one CSV row per script tick of the held-item facts as the host reports them and as the client draws them
//! (plan 72, "10a vanilla-capture compare", item 4). Host side: the snapshot's `selected_item` (the hotbar index), `hold_type`
//! (`inventory[selectedItem].type`), the entity row's `held_type` and `itemAnimation`. Client side: what the draw is given from the same
//! snapshot: `visual_type` (`lastVisualizedSelectedItem`, the item the hand draws), its use style, and the body frame row. The `sent`
//! column is the hotbar record this frame's input carried (-1 for none).
use std::io::Write;

use terraria_rs::sim::snapshot::Snapshot;

pub struct TickLog {
    out: std::io::BufWriter<std::fs::File>,
    pub base: u64,
    sent: i32,
}

impl TickLog {
    pub fn from_env() -> Option<Self> {
        let p = std::env::var("TRS_TICK_LOG").ok().filter(|p| !p.is_empty())?;
        let f = trs_saveguard::create_file(std::path::Path::new(&p)).ok()?;
        let mut out = std::io::BufWriter::new(f);
        let _ = writeln!(out, "tick,loop_frame,host_tick,sent_hotbar,host_selected,host_hold_type,host_row_held_type,host_item_anim,host_item_anim_max,host_hold_use_style,client_visual_type,client_visual_use_style,client_visual_hold_style,client_item_anim,client_body_frame_y,x,y,controls,front_arm_enabled,front_arm_stretch,front_arm_rotation,item_loc_x,item_loc_y,item_rotation,gfx_off_y,camera_x,camera_y");
        Some(TickLog { out, base: 0, sent: -1 })
    }

    pub fn note_hotbar(&mut self, slot: Option<i32>) {
        self.sent = slot.unwrap_or(-1);
    }

    /// `camera` is the middle of the view in the frame before.
    pub fn row(&mut self, loop_frame: u64, snap: &Snapshot, controls: u32, camera: [f32; 2]) {
        let Some((p, r)) = crate::hud_inputs::local_player(&snap.players, &snap.entities) else { return };
        let _ = writeln!(
            self.out,
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{:.1},{:.1},0x{:x},{},{},{:.3},{:.1},{:.1},{:.3},{:.2},{:.2},{:.2}",
            loop_frame.saturating_sub(self.base),
            loop_frame,
            {snap.world.tick},
            self.sent,
            {p.selected_item},
            {p.hold_type},
            {r.held_type},
            {p.item_animation},
            {p.item_animation_max},
            {p.held_use_style},
            {p.visual_type},
            {p.visual_use_style},
            {p.visual_hold_style},
            {p.item_animation},
            {r.frame},
            {r.x},
            {r.y},
            controls,
            {p.front_arm_enabled},
            {p.front_arm_stretch},
            {p.front_arm_rotation},
            { p.item_location }[0],
            { p.item_location }[1],
            {p.item_rotation},
            { p.gfx_off_y },
            camera[0],
            camera[1]
        );
        let _ = self.out.flush();
        self.sent = -1;
    }
}
