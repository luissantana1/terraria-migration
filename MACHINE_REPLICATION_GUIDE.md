# Replicating the Terraria migration on another machine

This guide recreates the working migration environment on another Linux x86-64 machine and hands
the active Projectile work to another agent. It is intentionally split into two sources:

1. GitHub contains the migration code and documentation we are allowed to track.
2. A private, local transfer contains the owned Terraria installation material, decompiled working
   trees, sandbox saves, reference traces, and validation evidence that must never enter Git.

Cloning GitHub alone is therefore **not enough to build or run this project**. The supported
replication path is to copy the current private reference environment. Re-decompiling from scratch
is not equivalent today: `csharp/WIRING.md` documents how integrations are wired, but there is no
single automated process that reproduces every decompiler fix and the current patched trees.

## 1. Rules before doing anything

- Use only a legitimately owned Terraria installation on the destination machine.
- Never commit, upload, email, or publish the private transfer archive or its contents.
- Never copy build output into the Steam installation. The project runs a separate staged runtime.
- Always test with disposable saves. Do not point automated tests at normal Terraria saves.
- Preserve the ignored `host/`, `server/`, `pristine/`, `runtime/`, `oracle/`, and `reports/`
  directories. Do not use `git clean`, `git reset --hard`, or similar cleanup commands here.
- Do not use `pkill -f` to stop Terraria. The existing launchers use a narrowly matched process
  command because broad matching has killed the controlling agent shell before.

The tracked `.gitignore` is a safety boundary, not an indication that ignored files are disposable.

## 2. What is transferred

### Required private material

The source machine currently uses this layout:

```text
Terraria-port-decomp/
├── PORT_PLAN.md
├── RUST_MIGRATION_GUIDE.md
├── terraria-reference/
└── terraria-migration/
    ├── .git/                  # obtained by cloning; do not put this in the archive
    ├── host/                  # patched decompiled client tree
    ├── server/                # patched decompiled dedicated-server tree
    ├── pristine/              # control client tree
    ├── runtime/               # private staged Mono/game runtime
    ├── oracle/                # includes oracle/mybase.txt
    └── reports/               # optional evidence; see below
```

Also transfer the disposable sandbox:

```text
~/.cache/ref-sandbox-1/
```

The essential private material is about 700 MB before compression on the source machine. Keep at
least 3 GB free on the destination for the private trees, builds, Rust target files, and reports.

### Recommended handoff evidence

The full `reports/` directory is regenerable and is currently much larger than the source trees. To
continue the active Projectile checkpoint without copying all historical reports, transfer at least:

```text
terraria-migration/reports/projectile-p23-final-c2/
terraria-migration/reports/projectile-demo-20261121-214825/
```

### Safe to omit

These outputs can be regenerated:

```text
terraria-migration/build-host/
terraria-migration/build-server/
terraria-migration/build-pristine/
terraria-migration/rust/target/
terraria-migration/shadow/
```

The old `terraria-port/engine/` is a donor and historical reference, not a build dependency. Transfer
it only if the next agent needs to inspect that earlier implementation.

## 3. Create the private transfer on the source machine

Close Terraria and its dedicated server first. Confirm that neither is running:

```bash
ps -eo pid,args | awk '/Terraria(Server)?\.bin\.x86_64/ && !/awk/'
```

Set stable paths and create two archives. `tar` preserves the `runtime/Content` and `runtime/lib64`
symlinks instead of copying the Steam installation through them.

```bash
SOURCE_ROOT=/home/luis/games/Terraria-port-decomp
TRANSFER_DIR="$HOME/terraria-migration-transfer"
mkdir -p "$TRANSFER_DIR"

cd "$SOURCE_ROOT"
tar --zstd -cpf "$TRANSFER_DIR/terraria-private.tar.zst" \
  PORT_PLAN.md \
  RUST_MIGRATION_GUIDE.md \
  terraria-reference \
  terraria-migration/host \
  terraria-migration/server \
  terraria-migration/pristine \
  terraria-migration/runtime \
  terraria-migration/oracle \
  terraria-migration/reports/projectile-p23-final-c2 \
  terraria-migration/reports/projectile-demo-20261121-214825

tar --zstd -cpf "$TRANSFER_DIR/ref-sandbox-1.tar.zst" \
  -C /home/luis/.cache ref-sandbox-1

cd "$TRANSFER_DIR"
sha256sum terraria-private.tar.zst ref-sandbox-1.tar.zst > SHA256SUMS
sha256sum -c SHA256SUMS
```

If the optional visible-demo directory is absent, remove only that entry from the archive command.
Do not omit the C2 report, source trees, `terraria-reference`, `runtime`, `oracle/mybase.txt`, or the
sandbox.

For a full evidence transfer, replace the two selected report entries with
`terraria-migration/reports`. Do not add the Git repository itself to this archive.

### USB transfer

Replace `/run/media/luis/USB_NAME` with the mounted USB directory:

```bash
USB_MOUNT=/run/media/luis/USB_NAME
cp -av "$TRANSFER_DIR/." "$USB_MOUNT/terraria-migration-transfer/"
sync
sha256sum -c "$USB_MOUNT/terraria-migration-transfer/SHA256SUMS"
```

Unmount the drive normally after the checksum succeeds.

### Encrypted LAN alternative

When both machines are reachable over SSH, transfer the same directory with `rsync`:

```bash
rsync -a --info=progress2 "$TRANSFER_DIR/" \
  DESTINATION_USER@DESTINATION_HOST:~/terraria-migration-transfer/
```

Run `sha256sum -c SHA256SUMS` on the destination before extraction.

## 4. Prepare the destination machine

Install or provide:

- Linux x86-64 and standard tools: Git, `tar` with Zstandard support, `sha256sum`, `timeout`, and
  `rsync` if using the LAN workflow.
- A .NET SDK installed under `~/.dotnet`. The build scripts locate
  `~/.dotnet/sdk/*/Roslyn/bincore/csc.dll` and compile offline against the transferred Mono BCL.
- Rustup and the stable Rust toolchain. `rust/rust-toolchain.toml` selects stable automatically.
- A legitimate Linux Terraria installation through Steam, including `Content/` and `lib64/`.

Check the tools before restoring files:

```bash
uname -m
git --version
"$HOME/.dotnet/dotnet" --info
ls "$HOME"/.dotnet/sdk/*/Roslyn/bincore/csc.dll
rustup show
cargo --version
tar --help | grep -q zstd && echo "tar zstd support: yes"
df -h "$HOME"
```

`uname -m` must report `x86_64`. Install the stable toolchain if Rustup does not already have it:

```bash
rustup toolchain install stable
```

Install Terraria on the destination through Steam and launch it once normally so Steam completes
the installation. Do not modify that installation.

## 5. Clone Git and restore the private bundle

The existing scripts require `terraria-reference` and `terraria-migration` to be siblings. The
parent directory may move, but keeping the following shape is mandatory:

```bash
PROJECT_PARENT="$HOME/games/Terraria-port-decomp"
mkdir -p "$PROJECT_PARENT"
cd "$PROJECT_PARENT"
git clone https://github.com/luissantana1/terraria-migration.git
cd terraria-migration
git switch master
git pull --ff-only origin master
git status --short --branch
```

The status must show `master` tracking `origin/master` with no tracked changes.

Verify the transferred archives before extracting them:

```bash
cd "$HOME/terraria-migration-transfer"
sha256sum -c SHA256SUMS
```

Restore the project material into the parent containing the clone. This merges only ignored private
directories into `terraria-migration`; it does not replace `.git` or tracked files.

```bash
PROJECT_PARENT="$HOME/games/Terraria-port-decomp"
tar --zstd -xpf "$HOME/terraria-migration-transfer/terraria-private.tar.zst" \
  -C "$PROJECT_PARENT"
mkdir -p "$HOME/.cache"
tar --zstd -xpf "$HOME/terraria-migration-transfer/ref-sandbox-1.tar.zst" \
  -C "$HOME/.cache"
```

Confirm Git still sees no tracked changes:

```bash
cd "$PROJECT_PARENT/terraria-migration"
git status --short --branch
```

The private directories will not appear because they are intentionally ignored.

## 6. Repair machine-specific paths

### Steam runtime links

The transferred runtime links currently contain the source machine's absolute Steam path. Recreate
them against the destination installation:

```bash
MIG_ROOT="$HOME/games/Terraria-port-decomp/terraria-migration"
STEAM_TERRARIA="$HOME/.local/share/Steam/steamapps/common/Terraria"
test -d "$STEAM_TERRARIA/Content"
test -d "$STEAM_TERRARIA/lib64"
ln -sfn "$STEAM_TERRARIA/Content" "$MIG_ROOT/runtime/Content"
ln -sfn "$STEAM_TERRARIA/lib64" "$MIG_ROOT/runtime/lib64"
readlink -f "$MIG_ROOT/runtime/Content"
readlink -f "$MIG_ROOT/runtime/lib64"
```

If Steam uses another library location, set `STEAM_TERRARIA` to that installation. Never point
these links at a writable staging directory inside the Steam tree.

### Native-library mappings

Both ignored Mono configuration files point to an absolute Rust library path. Replace the old path
with the destination path:

```bash
MIG_ROOT="$HOME/games/Terraria-port-decomp/terraria-migration"
RUST_LIBRARY="$MIG_ROOT/rust/target/release/libterraria_rs.so"
sed -i -E \
  "s#target=\"[^\"]*/libterraria_rs\.so\"#target=\"$RUST_LIBRARY\"#" \
  "$MIG_ROOT/runtime/Terraria.exe.config" \
  "$MIG_ROOT/runtime/TerrariaServer.exe.config"
grep -H 'libterraria_rs.so' "$MIG_ROOT/runtime/"*.exe.config
```

These configuration files are ignored private runtime files, so this relocation does not dirty the
Git checkout.

### Sandbox paths and a different username

The following tracked launchers currently name `/home/luis/.cache/ref-sandbox-1` directly:

```text
tools/run-oracle-server.sh
tools/run-oracle.sh
tools/run-liquid-demo.sh
tools/run-collision-demo.sh
```

If the destination user is also `luis`, restoring the sandbox under `~/.cache` is sufficient. For
another username, do not silently run against normal saves. The next agent must first make a small
portability change replacing those fixed paths with `$HOME` or an explicit sandbox environment
variable, review it, and commit it separately. Until then, build and Rust tests are safe, but the
tracked launchers are not ready to run.

Find every remaining machine-specific path before testing:

```bash
cd "$MIG_ROOT"
rg -n '/home/luis|\.local/share/Steam' README.md csharp tools plans
```

Paths in historical plans are documentation. Paths in executable scripts and runtime configuration
must resolve on the destination.

## 7. Verify the restored layout

Run these checks from the migration repository:

```bash
MIG_ROOT="$HOME/games/Terraria-port-decomp/terraria-migration"
REF_ROOT="$MIG_ROOT/../terraria-reference"
SANDBOX="$HOME/.cache/ref-sandbox-1"
cd "$MIG_ROOT"

test -f ../PORT_PLAN.md
test -f ../RUST_MIGRATION_GUIDE.md
test -d "$REF_ROOT/work/embedded"
test -f "$REF_ROOT/work/mscorlib.dll"
test -f host/Terraria.csproj
test -f server/TerrariaServer.csproj
test -f pristine/Terraria.csproj
test -x runtime/Terraria.bin.x86_64
test -x runtime/TerrariaServer.bin.x86_64
test -d runtime/Content
test -d runtime/lib64
test -f oracle/mybase.txt
test -f "$SANDBOX/Worlds/Kingdom_of_Hoodlums.wld"
test -f "$SANDBOX/Players/a2.plr"
echo "private environment: present"
```

Also confirm that the ignored safety boundary is active:

```bash
git check-ignore -v host server pristine runtime oracle reports rust/target
```

Every listed path must be matched by `.gitignore`.

## 8. Build and staged validation

Do not skip directly to a 600-tick run. Advance through these gates in order and stop on the first
failure.

### Gate A: tracked revision and save fingerprints

```bash
cd "$MIG_ROOT"
git fetch origin
git status --short --branch
git rev-parse HEAD
git rev-parse origin/master

mkdir -p reports/machine-replication
find "$SANDBOX" -type f -print0 | sort -z | xargs -0 sha256sum \
  > reports/machine-replication/sandbox-before.sha256
find "$HOME/.local/share/Terraria/Players" -type f -print0 2>/dev/null \
  | sort -z | xargs -0 -r sha256sum \
  > reports/machine-replication/normal-players-before.sha256
find "$HOME/.local/share/Terraria/Worlds" -type f -print0 2>/dev/null \
  | sort -z | xargs -0 -r sha256sum \
  > reports/machine-replication/normal-worlds-before.sha256
```

`HEAD` and `origin/master` should match before the new agent starts changing code.

### Gate B: Rust

```bash
cd "$MIG_ROOT/rust"
cargo test --release 2>&1 | tee "$MIG_ROOT/reports/machine-replication/rust-test.log"
cargo build --release 2>&1 | tee "$MIG_ROOT/reports/machine-replication/rust-build.log"
test -s target/release/libterraria_rs.so
```

At this handoff the complete suite is expected to contain 298 tests. A
different count must be reconciled with `plans/40-projectile-handoff.md`; do not declare success
only because Cargo exited zero.

### Gate C: managed builds

```bash
cd "$MIG_ROOT"
./tools/build-server.sh
./tools/build-host.sh
test -s build-server/TerrariaServer.exe
test -s build-host/Terraria.exe
```

Warnings are currently expected. Compiler errors are not.

### Gate D: one-tick smoke test

```bash
cd "$MIG_ROOT"
./tools/run-oracle-server.sh Kingdom_of_Hoodlums \
  reports/machine-replication/smoke-1.txt 1
test -s reports/machine-replication/smoke-1.txt
```

This proves that the transferred launcher, Mono runtime, world, rebuilt server, Rust mapping, and
sandbox can work together.

### Gate E: current Projectile shadow/live pair

```bash
cd "$MIG_ROOT"
PROJECTILE_SHADOW=1 ./tools/run-oracle-server.sh Kingdom_of_Hoodlums \
  reports/machine-replication/projectile-shadow-600.txt 600
RUST_LIVE=1 ./tools/run-oracle-server.sh Kingdom_of_Hoodlums \
  reports/machine-replication/projectile-live-600.txt 600

cmp reports/machine-replication/projectile-shadow-600.txt \
    reports/machine-replication/projectile-live-600.txt
cmp reports/machine-replication/projectile-shadow-600.txt oracle/mybase.txt
```

Both `cmp` commands must produce no output and exit successfully. Inspect the associated
`reports/run-server-*.log` files and require nonzero Projectile/Kill coverage, zero unsupported Kill
paths, and zero mismatches. A zero-call run is not a pass.

### Gate F: save integrity

```bash
cd "$MIG_ROOT"
find "$SANDBOX" -type f -print0 | sort -z | xargs -0 sha256sum \
  > reports/machine-replication/sandbox-after.sha256
find "$HOME/.local/share/Terraria/Players" -type f -print0 2>/dev/null \
  | sort -z | xargs -0 -r sha256sum \
  > reports/machine-replication/normal-players-after.sha256
find "$HOME/.local/share/Terraria/Worlds" -type f -print0 2>/dev/null \
  | sort -z | xargs -0 -r sha256sum \
  > reports/machine-replication/normal-worlds-after.sha256

cmp reports/machine-replication/sandbox-before.sha256 \
    reports/machine-replication/sandbox-after.sha256
cmp reports/machine-replication/normal-players-before.sha256 \
    reports/machine-replication/normal-players-after.sha256
cmp reports/machine-replication/normal-worlds-before.sha256 \
    reports/machine-replication/normal-worlds-after.sha256
```

All comparisons must pass. Investigate any save change before continuing.

## 9. Troubleshooting

### `csc.dll not found under ~/.dotnet/sdk`

The scripts deliberately set `DOTNET_ROOT=$HOME/.dotnet`. Install a .NET SDK there or update the
build scripts in a reviewed portability change. A system SDK elsewhere does not satisfy the current
lookup.

### Missing `work/*.dll`, embedded libraries, or resources

The `terraria-reference` archive is incomplete or was extracted at the wrong level. It must be a
sibling of `terraria-migration`, not inside it.

### `DllNotFoundException`, ABI failure, or Rust reported unavailable

Build Rust in release mode, confirm `libterraria_rs.so` exists, and inspect both runtime `.exe.config`
files. Their `<dllmap>` targets must be absolute destination paths. The C# and Rust sides currently
expect ABI 23.

### `runtime/Content` or `runtime/lib64` is broken

Use `readlink -f` on both links. Recreate them against the destination Steam library as described
above. Do not copy files into the Steam installation.

### World not found

Confirm the sandbox contains `Worlds/Kingdom_of_Hoodlums.wld`. The server launcher treats a bare
world argument as a name inside its configured sandbox.

### Server refuses because another server is running

Inspect the exact process first:

```bash
ps -eo pid,args | awk '/TerrariaServer\.bin\.x86_64/ && !/awk/'
```

If it is a known stale validation process, either stop that exact PID or rerun with
`ORACLE_FORCE=1`. Never use broad `pkill -f` matching.

### Trace differs from `oracle/mybase.txt`

Do not overwrite the baseline and do not resynchronize streams. Compare the first differing line,
read the matching server log, confirm the call/mismatch counters, and rerun once only if the
documented RNG-only intermittent signature applies. Any hashed-state difference is an immediate
failure.

### Stale native behavior after rebuilding

Confirm the runtime mapping names `rust/target/release/libterraria_rs.so`, no old server is alive,
and the managed executable was rebuilt and restaged by the launcher. Never overwrite a staged
executable while its process is running.

## 10. Agent continuation

Before editing, the receiving agent must read these in order:

1. `../PORT_PLAN.md`
2. `README.md`
3. `csharp/WIRING.md`
4. `STEPS.md`
5. The recent Projectile entries at the end of `LOG.md`
6. `plans/39-projectile-ownership.md`
7. `plans/40-projectile-handoff.md`
8. `plans/41-projectile-sliced-roadmap.md`

Then inspect `git status`, the ignored private trees, and the last validation reports. Do not assume
that private generated sources can be recreated from Git.

### Exact active checkpoint on 2026-11-21

- Native ABI remains **23**.
- ABI 23 is not complete, and ABI 24 must not begin yet.
- P23-FINAL-C2 is accepted. Type 483's NPC eligibility, distance/line-of-sight selection, exact
  100-step shuffle, RNG order and type-484 child spawns are Rust-owned.
- The accepted focused arms each make two service-3 calls including one targeted case, 261 shuffle
  requests, 293 total RNG requests and ten exact spawns with zero unsupported paths or mismatches.
- The complete suite contains 298 passing Rust tests; Rust/server/client builds, source audit,
  atomic rewrite fixed points, trace identity and all ten save hashes pass.
- **NEXT is P23-FINAL-C3 only:** replace K23 services 5 and 10 with packed cross-projectile
  selection and Rust-owned mutation decisions.
- Then execute C4 (services 1/6/7/11), C5 (services 8/9), and P23-FINAL-C. Only after ABI 23 closes
  may the receiving agent begin the reserved ABI 24 update/movement slices, followed by ABI 25 AI,
  ABI 26 damage/interactions and ABI 27 remaining gameplay/scheduler completion.

The exact implementation notes are in `plans/40-projectile-handoff.md`; the sole active marker and
the full ABI 23-27 order are authoritative in `plans/41-projectile-sliced-roadmap.md`.

## 11. Before any future commit

Never use an indiscriminate add operation without reviewing ignored and staged files. Use:

```bash
git status --short
git diff --check
git diff --cached --name-status
git check-ignore -v host server pristine runtime oracle reports rust/target
```

The staged list must contain only intentional tracked migration code or documentation. It must not
contain decompiled sources, Terraria binaries, saves, traces, reports, or generated builds.
