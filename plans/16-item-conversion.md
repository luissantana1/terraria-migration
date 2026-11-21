# Plan: make `Item`'s fields interceptable

> Paths relative to `/home/luis/games/Terraria-port-decomp/terraria-migration/`.
> Background in `LOG.md`: "Roslyn rewriter (plans/15)" and "`Item` dry run: the population is 7x
> larger than the grep and the work is ~122 edits". Tool: `tools/rewriter/`.
> **This batch intercepts nothing and moves no state.** Same shape as `plans/15` for `Entity`.
> **Nothing decompiled is ever committed.** Cite method and line; describe, don't copy.

## Established, do not re-derive

From the dry run, and verified independently with the parser:

- **41,260 semantic sites** across `Item`'s instance fields — 35,785 plain assignments, 5,473 plain
  reads. The ~5,955 grep figure was **7× under**.
- **118 instance field declarations, 118 declarators** — one field per declaration, 11 properties,
  110 methods. So Stage B is **~118 edits in `Item.cs` alone**.
- **Struct mutation: 0.** `Item` has no struct-typed fields, so **Stage A's pattern does not occur**.
- **`ref`/`out`: 2**, both in one statement — `UI/ItemSlot.cs:954`,
  `Utils.Swap(ref inv[slot].favorited, ref Main.mouseItem.favorited)`. Predicted Stage A edits:
  `0 + 2 + 2×1 + 0 = 4`.
- `Item` is a class, so properties are structurally sound. `Item.cs` holds 32,999 sites (80%); the
  rest is inventory and crafting — `Player.cs` 2,688, `Recipe.cs` 2,681, `UI/ItemSlot.cs` 530,
  `Main.cs` 420 — and `WorldItem.cs` only 23.

## The work

**Stage A — the one `ref` statement. 4 edits.** `UI/ItemSlot.cs:954`. The receiver is an array element
(`inv[slot]`); the copy-in/copy-out text re-evaluates it once, which is exact for a class element.

**Stage B — the 118 fields to properties over private backing fields**, exactly as `Entity`:

    private int _width;
    public int width { get => _width; set => _width = value; }

Nothing native, no accessor calls, no interception. Run `--type Terraria.Item`, and lift the
non-`Entity` refusal you added for exactly this.

Dry run first for each stage, with the **formula-predicted** edit count stated before applying, then
the actual. The formula earned the right to predict rather than explain; use it that way.

## The acceptance is weaker here than it was for `Entity`, and that must be stated

For `Entity`, the oracle exercises entity physics on every tick, so a byte-identical 600-tick trace
was strong evidence. **For `Item` it is not**, and pretending otherwise would be the real failure of
this batch:

- The converted surface is **mostly inventory, crafting and UI**. The headless oracle runs a scripted
  player with one pickaxe; it never opens a chest, crafts, sorts, or touches `ItemSlot`.
- **The 4 Stage A edits are in `UI/ItemSlot.cs`, which the oracle never executes.** A byte-identical
  baseline says *nothing* about them.

**What legitimately carries the weight instead: `csc`.** The transformation is syntax-preserving for
every pattern present in the population — 41,258 of 41,260 sites are plain assignments and reads, for
which `obj.field` and `obj.Property` are identical C#. For *this* transformation the compiler is a
strong oracle, which is not generally true and is the reason to say why it is true here.

So the acceptance is:

1. **`csc exit=0`, 0 errors**, per stage. Grep for `csc exit`; never read a build through `| tail`.
2. **600-tick run byte identical to `oracle/mybase.txt`**, `rng` included — as a *regression guard on
   the paths the oracle does run*, and reported as exactly that, not as whole-surface evidence.
3. **Idempotent**: a second run reports 0 edits.
4. **Predicted vs actual edit counts match** for both stages.
5. The **`Utils.Swap` question closed or recorded**: its body was checked for `Vector2` on `Entity`;
   that a `bool` instantiation behaves the same is currently **reasoning, not a test**. Either read
   the body and state why the type cannot matter, or record it as an untested assumption on a path the
   oracle does not cover. Do not leave it implied.
6. `cargo test --release` green. Real saves unchanged (`36be1e8e59558b175afd4db6303424b8`).
7. `csharp/WIRING.md` gains the `Item` command beside the `Entity` one.

## Do not

- Intercept anything, move ownership, or add native accessors.
- Touch the tile grid.
- Re-run the `Item` dry run to reproduce the counts above; they are verified.
- Commit.

## Report back

Per stage: predicted and actual edit counts, the compile result, the baseline result **labelled as a
partial guard**, and idempotence. Plus the `Utils.Swap` disposition and the names of any file the
conversion touched that you believe the oracle never executes — that list is the honest statement of
what this batch did not verify.
