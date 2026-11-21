//! Single-threaded ownership of Terraria's liquid scheduler state.
//!
//! The C# host still stores the fixed-size queue arrays for snapshot/save compatibility.  Rust
//! decides queue admission, cycle ranges, panic progression and merge selection. Rust-live executes
//! selected entries through the resumable tile-grid pump; the caller applies ordered host effects.

#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SchedulerState {
    pub skip_count: i32,
    pub stuck_count: i32,
    pub stuck_amount: i32,
    pub cycles: i32,
    pub cur_max_liquid: i32,
    pub num_liquid: i32,
    pub num_buffer: i32,
    pub wet_counter: i32,
    pub panic_counter: i32,
    pub panic_y: i32,
    pub stuck: u8,
    pub quick_fall: u8,
    pub quick_settle: u8,
    pub panic_mode: u8,
}

#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TickInput {
    pub active_players: i32,
    pub max_tiles_y: i32,
    pub net_mode: i32,
    pub generating_or_loading: u8,
    pub reduced_max_liquids: u8,
    pub reserved: [u8; 2],
}

#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TickPlan {
    pub start: i32,
    pub end: i32,
    pub kill_limit: i32,
    pub panic_min_y: i32,
    pub panic_max_y: i32,
    pub panic_rows: i32,
    pub finish_cycle: u8,
    pub panic_only: u8,
    pub panic_finished: u8,
    pub reserved: u8,
}

#[repr(C, packed)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AdmissionInput {
    pub x: i32,
    pub y: i32,
    pub max_tiles_x: i32,
    pub max_tiles_y: i32,
    pub num_liquid: i32,
    pub cur_max_liquid: i32,
    pub num_buffer: i32,
    pub liquid: u8,
    pub checking: u8,
    pub blocked: u8,
    pub reserved: u8,
}

pub const ADMIT_REJECT: i32 = 0;
pub const ADMIT_ACTIVE: i32 = 1;
pub const ADMIT_BUFFER: i32 = 2;

pub fn reinit(reduced: bool) -> SchedulerState {
    SchedulerState {
        cycles: 10,
        cur_max_liquid: if reduced { 5_000 } else { 25_000 },
        ..SchedulerState::default()
    }
}

pub fn start_panic(state: &mut SchedulerState, max_tiles_y: i32) {
    if state.panic_mode != 0 {
        return;
    }
    state.num_liquid = 0;
    state.num_buffer = 0;
    state.panic_counter = 0;
    state.panic_mode = 1;
    state.panic_y = max_tiles_y - 3;
}

pub fn admission(input: AdmissionInput) -> i32 {
    if input.checking != 0
        || input.x >= input.max_tiles_x - 5
        || input.y >= input.max_tiles_y - 5
        || input.x < 5
        || input.y < 5
        || input.liquid == 0
        || input.blocked != 0
    {
        return ADMIT_REJECT;
    }
    if input.num_liquid >= input.cur_max_liquid - 1 {
        if input.num_buffer < 50_000 - 2 {
            ADMIT_BUFFER
        } else {
            ADMIT_REJECT
        }
    } else {
        ADMIT_ACTIVE
    }
}

pub fn begin_tick(state: &mut SchedulerState, input: TickInput) -> TickPlan {
    let mut plan = TickPlan {
        kill_limit: 8,
        ..TickPlan::default()
    };
    if input.net_mode == 2 && input.generating_or_loading == 0 {
        state.cycles = 10 + input.active_players / 3;
        state.cur_max_liquid = 25_000 - input.active_players * 250;
        plan.kill_limit = 10 + input.active_players / 3;
        if input.reduced_max_liquids != 0 {
            state.cur_max_liquid = 5_000;
        }
    }
    if input.generating_or_loading == 0 {
        if state.panic_mode == 0 {
            if state.num_buffer as f64 >= 50_000.0 * 0.9 {
                state.panic_counter += 1;
                if state.panic_counter > 3_600 {
                    start_panic(state, input.max_tiles_y);
                }
            } else {
                state.panic_counter = 0;
            }
        }
        if state.panic_mode != 0 {
            plan.panic_only = 1;
            plan.panic_max_y = state.panic_y;
            plan.panic_rows = state.panic_y.saturating_sub(2).min(5).max(0);
            plan.panic_min_y = state.panic_y - plan.panic_rows + 1;
            state.panic_y -= plan.panic_rows;
            if state.panic_y < 3 {
                state.panic_counter = 0;
                state.panic_mode = 0;
                plan.panic_finished = 1;
            }
            return plan;
        }
    }
    let quick =
        state.quick_settle != 0 || (input.reduced_max_liquids != 0 && state.num_liquid > 2_000);
    state.quick_fall = u8::from(quick);
    state.wet_counter += 1;
    let cycles = state.cycles.max(1);
    let per_cycle = state.cur_max_liquid / cycles;
    plan.start = per_cycle.saturating_mul(state.wet_counter - 1);
    plan.end = per_cycle.saturating_mul(state.wet_counter);
    if state.wet_counter == cycles {
        plan.end = state.num_liquid;
    }
    if plan.end > state.num_liquid {
        plan.end = state.num_liquid;
        state.wet_counter = cycles;
    }
    plan.start = plan.start.clamp(0, state.num_liquid);
    plan.end = plan.end.clamp(plan.start, state.num_liquid);
    if state.wet_counter >= cycles {
        plan.finish_cycle = 1;
        state.wet_counter = 0;
    }
    plan
}

/// Applies the stuck detector after kill removals and buffer promotion have updated the counts.
/// Returns true when the caller must delete every remaining active entry, back to front.
pub fn finish_cycle(state: &mut SchedulerState) -> bool {
    if state.num_liquid > 0
        && state.num_liquid > state.stuck_amount - 50
        && state.num_liquid < state.stuck_amount + 50
    {
        state.stuck_count += 1;
        if state.stuck_count >= 10_000 {
            state.stuck = 1;
            state.stuck_count = 0;
            return true;
        }
    } else {
        state.stuck_count = 0;
        state.stuck_amount = state.num_liquid;
    }
    false
}

pub fn finish_stuck_clear(state: &mut SchedulerState) {
    state.stuck = 0;
}

pub fn buffer_promotions(state: SchedulerState) -> i32 {
    state.num_liquid.min(state.num_buffer).max(0)
}

/// Exact `Liquid.GetLiquidMergeTypes` decision table.
pub fn merge_types(
    this_type: i32,
    water: bool,
    lava: bool,
    honey: bool,
    shimmer: bool,
) -> (i32, i32) {
    let mut tile = 56;
    let mut result = this_type;
    if this_type != 0 && water {
        tile = match this_type {
            1 => 56,
            2 => 229,
            3 => 659,
            _ => tile,
        };
        result = 0;
    }
    if this_type != 1 && lava {
        tile = match this_type {
            0 => 56,
            2 => 230,
            3 => 659,
            _ => tile,
        };
        result = 1;
    }
    if this_type != 2 && honey {
        tile = match this_type {
            0 => 229,
            1 => 230,
            3 => 659,
            _ => tile,
        };
        result = 2;
    }
    if this_type != 3 && shimmer {
        tile = 659;
        result = 3;
    }
    (tile, result)
}

pub const OK: i32 = 0;
pub const BAD_ARGUMENT: i32 = -2;

#[no_mangle]
pub extern "C" fn trs_liquid_scheduler_layout(out_sizes: *mut i32, capacity: i32) -> i32 {
    if out_sizes.is_null() || capacity < 4 {
        return BAD_ARGUMENT;
    }
    unsafe {
        *out_sizes.add(0) = std::mem::size_of::<SchedulerState>() as i32;
        *out_sizes.add(1) = std::mem::size_of::<TickInput>() as i32;
        *out_sizes.add(2) = std::mem::size_of::<TickPlan>() as i32;
        *out_sizes.add(3) = std::mem::size_of::<AdmissionInput>() as i32;
    }
    OK
}

#[no_mangle]
pub extern "C" fn trs_liquid_scheduler_reinit(state: *mut SchedulerState, reduced: i32) -> i32 {
    crate::guard(|| {
        if state.is_null() || !(0..=1).contains(&reduced) {
            return BAD_ARGUMENT;
        }
        unsafe { *state = reinit(reduced != 0) };
        OK
    })
}

#[no_mangle]
pub extern "C" fn trs_liquid_scheduler_start_panic(
    state: *mut SchedulerState,
    max_tiles_y: i32,
) -> i32 {
    crate::guard(|| {
        if state.is_null() || max_tiles_y < 3 {
            return BAD_ARGUMENT;
        }
        unsafe { start_panic(&mut *state, max_tiles_y) };
        OK
    })
}

#[no_mangle]
pub extern "C" fn trs_liquid_scheduler_begin_tick(
    state: *mut SchedulerState,
    input: *const TickInput,
    plan: *mut TickPlan,
) -> i32 {
    crate::guard(|| {
        if state.is_null() || input.is_null() || plan.is_null() {
            return BAD_ARGUMENT;
        }
        let i = unsafe { *input };
        if i.max_tiles_y < 3
            || i.active_players < 0
            || !(0..=1).contains(&i.generating_or_loading)
            || !(0..=1).contains(&i.reduced_max_liquids)
        {
            return BAD_ARGUMENT;
        }
        unsafe { *plan = begin_tick(&mut *state, i) };
        OK
    })
}

#[no_mangle]
pub extern "C" fn trs_liquid_scheduler_admission(
    input: *const AdmissionInput,
    out_action: *mut i32,
) -> i32 {
    crate::guard(|| {
        if input.is_null() || out_action.is_null() {
            return BAD_ARGUMENT;
        }
        let i = unsafe { *input };
        if i.max_tiles_x <= 0
            || i.max_tiles_y <= 0
            || i.num_liquid < 0
            || i.num_buffer < 0
            || i.cur_max_liquid <= 0
            || !(0..=1).contains(&i.checking)
            || !(0..=1).contains(&i.blocked)
        {
            return BAD_ARGUMENT;
        }
        unsafe { *out_action = admission(i) };
        OK
    })
}

#[no_mangle]
pub extern "C" fn trs_liquid_scheduler_finish_cycle(
    state: *mut SchedulerState,
    out_clear_all: *mut i32,
) -> i32 {
    crate::guard(|| {
        if state.is_null() || out_clear_all.is_null() {
            return BAD_ARGUMENT;
        }
        unsafe { *out_clear_all = i32::from(finish_cycle(&mut *state)) };
        OK
    })
}

#[no_mangle]
pub extern "C" fn trs_liquid_merge_types(
    this_type: i32,
    water: i32,
    lava: i32,
    honey: i32,
    shimmer: i32,
    out_tile: *mut i32,
    out_type: *mut i32,
) -> i32 {
    crate::guard(|| {
        if !(0..=3).contains(&this_type)
            || ![water, lava, honey, shimmer]
                .iter()
                .all(|v| (0..=1).contains(v))
            || out_tile.is_null()
            || out_type.is_null()
        {
            return BAD_ARGUMENT;
        }
        let result = merge_types(this_type, water != 0, lava != 0, honey != 0, shimmer != 0);
        unsafe {
            *out_tile = result.0;
            *out_type = result.1;
        }
        OK
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> TickInput {
        TickInput {
            max_tiles_y: 2_400,
            ..TickInput::default()
        }
    }

    #[test]
    fn reinit_and_admission_cover_active_buffer_and_rejection() {
        let normal_max = reinit(false).cur_max_liquid;
        let reduced_max = reinit(true).cur_max_liquid;
        assert_eq!(normal_max, 25_000);
        assert_eq!(reduced_max, 5_000);
        let mut a = AdmissionInput {
            x: 10,
            y: 10,
            max_tiles_x: 100,
            max_tiles_y: 100,
            cur_max_liquid: 25_000,
            liquid: 1,
            ..AdmissionInput::default()
        };
        assert_eq!(admission(a), ADMIT_ACTIVE);
        a.num_liquid = 24_999;
        assert_eq!(admission(a), ADMIT_BUFFER);
        a.num_buffer = 49_998;
        assert_eq!(admission(a), ADMIT_REJECT);
        a.num_liquid = 0;
        a.checking = 1;
        assert_eq!(admission(a), ADMIT_REJECT);
        a.checking = 0;
        a.blocked = 1;
        assert_eq!(admission(a), ADMIT_REJECT);
        a.blocked = 0;
        a.x = 4;
        assert_eq!(admission(a), ADMIT_REJECT);
    }

    #[test]
    fn normal_cycles_use_inclusive_csharp_ranges() {
        let mut state = reinit(false);
        state.num_liquid = 10_000;
        let first = begin_tick(&mut state, input());
        assert_eq!((first.start, first.end, first.finish_cycle), (0, 2_500, 0));
        for _ in 0..8 {
            begin_tick(&mut state, input());
        }
        let last = begin_tick(&mut state, input());
        assert_eq!(
            (last.start, last.end, last.finish_cycle),
            (10_000, 10_000, 1)
        );
        let wet_counter = state.wet_counter;
        assert_eq!(wet_counter, 0);
    }

    #[test]
    fn server_players_and_reduced_mode_match_limits() {
        let mut state = reinit(false);
        state.num_liquid = 3_000;
        let mut i = input();
        i.net_mode = 2;
        i.active_players = 7;
        i.reduced_max_liquids = 1;
        let p = begin_tick(&mut state, i);
        let cycles = state.cycles;
        let cur_max = state.cur_max_liquid;
        let kill_limit = p.kill_limit;
        assert_eq!(cycles, 12);
        assert_eq!(cur_max, 5_000);
        assert_eq!(kill_limit, 12);
        assert_eq!(state.quick_fall, 1);
    }

    #[test]
    fn panic_processes_five_rows_and_finishes() {
        let mut state = reinit(false);
        start_panic(&mut state, 12);
        let p = begin_tick(&mut state, input());
        assert_eq!((p.panic_min_y, p.panic_max_y, p.panic_rows), (5, 9, 5));
        let p = begin_tick(&mut state, input());
        assert_eq!((p.panic_min_y, p.panic_max_y, p.panic_rows), (3, 4, 2));
        assert_eq!(p.panic_finished, 1);
        assert_eq!(state.panic_mode, 0);
    }

    #[test]
    fn stuck_detector_requests_then_finishes_clear() {
        let mut state = reinit(false);
        state.num_liquid = 100;
        state.stuck_amount = 100;
        state.stuck_count = 9_999;
        assert!(finish_cycle(&mut state));
        assert_eq!(state.stuck, 1);
        finish_stuck_clear(&mut state);
        assert_eq!(state.stuck, 0);
    }

    #[test]
    fn merge_matrix_matches_all_pair_priorities() {
        assert_eq!(merge_types(1, true, false, false, false), (56, 0));
        assert_eq!(merge_types(2, true, false, false, false), (229, 0));
        assert_eq!(merge_types(0, false, true, false, false), (56, 1));
        assert_eq!(merge_types(2, false, true, false, false), (230, 1));
        assert_eq!(merge_types(0, false, false, true, false), (229, 2));
        assert_eq!(merge_types(1, false, false, true, false), (230, 2));
        assert_eq!(merge_types(0, false, false, false, true), (659, 3));
        assert_eq!(merge_types(3, true, true, true, true), (659, 2));
    }
}
