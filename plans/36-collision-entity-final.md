# Collision steps and conveyors

ABI 20 moved `StepDown`, `StepUp`, world-item conveyor velocity, entity conveyor stepping, and
conveyor rising detection to Rust. C# packs managed entity state, compares the complete result, and
applies Rust position/velocity/step fields only under `RUST_LIVE=1`.

The collision laboratory restores its arena and covers both step readers and all conveyor entry
points. The 600-tick runs made 2,632 step calls and 10,930 conveyor calls with zero mismatches.
