# Remaining pure Collision readers

ABI 19 completed the remaining pure geometry and tile readers: line composition, bounds, tile
rotation, entity edges, region enumeration, vertical expansion, hazards, and laser scans. Managed
collection allocation remains a thin adapter; Rust owns ordering and decisions. The preserved C#
bodies are private shadow references.

Final ABI-21 evidence is recorded in `reports/collision-complete-20261120/`: 1,208 reader calls in
the 600-tick shadow and live runs, zero mismatches, and byte-identical baseline traces.
