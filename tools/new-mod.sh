#!/bin/bash
# Starts a mod: a folder with an item, its picture, a setting and code that builds.
#   tools/new-mod.sh FOLDER [TITLE]        FOLDER's last part is the mod's name (small letters, digits and _)
# Then: tools/build-mod.sh FOLDER, copy FOLDER into Saves/Mods, and tools/check-mods.sh Saves/Mods. docs/MODS.md says what else there is.
set -euo pipefail
[ $# -ge 1 ] || { sed -n 2,4p "$0"; exit 2; }
R="$(cd "$(dirname "$0")/.." && pwd)/rust"
F="$1"; N="$(basename "$F")"; T="${2:-$N}"
[[ "$N" =~ ^[a-z][a-z0-9_]*$ ]] || { echo "the name $N: small letters, digits and _ only"; exit 2; }
[[ "$T" != *[\"\\]* ]] || { echo "the title must not have quotation marks"; exit 2; }
[ ! -e "$F" ] || { echo "$F is there already"; exit 2; }
mkdir -p "$F/Images" "$F/code/src"
cat > "$F/mod.toml" <<X
name = "$N"
version = "1.0"
title = "$T"
author = ""
description = ""
# Mods that must be there too: ["sample"]
needs = []
X
cat > "$F/items.toml" <<X
[[item]]
name = "blade"
# Everything that is not said here is as in this item of vanilla.
like = "CopperBroadsword"
title = "Blade of $T"
tooltip = "It throws sparks"
damage = 12
X
cat > "$F/recipes.toml" <<X
[[recipe]]
result = "$N:blade"
ingredients = [["Wood", 5]]
station = "WorkBench"
X
cat > "$F/settings.toml" <<X
[[setting]]
name = "sparks"
title = "Sparks"
tooltip = "How many a stroke throws."
default = 5
min = 0
max = 30
step = 1
X
# A plain red square, 16 by 16: the picture of the blade.
base64 -d > "$F/Images/blade.png" <<X
iVBORw0KGgoAAAANSUhEUgAAABAAAAAQCAYAAAAf8/9hAAAAIklEQVR42mPQEJH4TwlmoJoBJ4yMSMKjBowaMFwNGLDcCADiasyQ2xW74AAAAABJRU5ErkJggg==
X
cat > "$F/code/Cargo.toml" <<X
[package]
name = "$N"
version = "0.1.0"
edition = "2021"

[lib]
crate-type = ["cdylib"]

[dependencies]
trs_mod = { path = "$R/mods/api" }

[profile.release]
opt-level = 3
panic = "abort"
strip = true

[workspace]
X
cat > "$F/code/src/lib.rs" <<'X'
use trs_mod::{make_dust, player, random_below, set_to, Player};

/// Each time the blade is used. The game finds a function by its name: item_NAME_use, npc_NAME_ai, player_tick … (docs/MODS.md).
#[no_mangle]
pub extern "C" fn item_blade_use(p: i32) {
    let p = Player(p);
    for _ in 0..set_to("sparks") as i32 {
        let speed = ((random_below(61) - 30) as f32 / 10.0, -random_below(40) as f32 / 10.0);
        make_dust((p.get(player::X), p.get(player::Y)), (20, 42), 6, speed, 1.2, false);
    }
}
X
echo "$F is made. Next: tools/build-mod.sh $F"
