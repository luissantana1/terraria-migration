# Plan: the Roslyn rewriter, and making `Entity`'s fields interceptable

> Paths relative to `/home/luis/games/Terraria-port-decomp/terraria-migration/`.
> Background in `LOG.md`: "Roslyn rewriter: validated, and it reframes the conversion cost".
> **This batch intercepts nothing and moves no state.** It makes interception *possible* later.
> **Nothing decompiled is ever committed.** The rewriter is our code and is tracked; the tree it
> edits is not.

## Why a tool rather than edits

The edits live in the gitignored decompile, so hand edits are unrepeatable and `WIRING.md` has to
carry prose recipes. **A tool is a better recipe than prose**: it is tracked, it is re-runnable on a
fresh decompile, and it either applies cleanly or fails loudly. That is the main deliverable here —
the `Entity` conversion is its first job, not its only one.

Build it in **`tools/rewriter/`**, tracked. It compiles offline against the installed SDK by
referencing the Roslyn DLLs **directly** — no NuGet:

- `/home/luis/.dotnet/sdk/10.0.402/Roslyn/bincore/Microsoft.CodeAnalysis.dll`
- `…/Microsoft.CodeAnalysis.CSharp.dll`

A proof-of-concept already did exactly this: built offline, parsed `Tile.cs`, `WorldItem.cs` and
`Entity.cs` clean, confirmed their field counts (9 / 12 / 14) and performed a field-to-property
rewrite whose output re-parses. The approach is validated; this is the production version.

## Scope: `Entity`'s 14 fields, in two independently verifiable stages

`Entity.cs` declares 14 instance fields: `whoAmI`, `position`, `velocity`, `oldPosition`,
`oldVelocity`, `oldDirection`, `direction`, `width`, `height`, `wet`, `shimmerWet`, `honeyWet`,
`wetCount`, `lavaWet`. Four are `Vector2`.

**Stage A — normalise struct-field mutation. Do this first and verify it alone.**

`e.position.X = v` and `e.velocity.Y += v` are legal on a field and illegal on a property. Measured
by grep: **~1,438** such sites, against **~1,104** plain assignments that need no change, **3**
`ref`/`out` sites, and **0** address-of. Rewrite each to the read-modify-write form:

    { Vector2 p = e.position; p.X = v; e.position = p; }

**This is behaviour-preserving while `position` is still a field**, so it can be landed and verified
on its own, before any property exists. That is the point of splitting it out: two small verifiable
steps instead of one large unverifiable one.

**Stage B — make the fields interceptable.** Convert each of the 14 to a property over a renamed
private backing field:

    private int _whoAmI;
    public int whoAmI { get => _whoAmI; set => _whoAmI = value; }

**Nothing native, no accessor calls, no interception.** This is a pure refactor whose only purpose is
that a later batch can change the body of a setter in one place instead of 1,104 call sites. Plain
assignments keep compiling untouched; Stage A removed the only pattern that would not.

The `3` `ref`/`out` sites cannot be properties. Enumerate them, decide each explicitly — keep the
field, or restructure the caller — and record the decision.

## Dry run before anything is written

The tool's **first mode is a report**: for each category, the exact sites it would change, with
counts. Compare those counts against the grep estimates above (1,104 / 1,438 / 3 / 0). **A
disagreement means one of us is wrong and must be resolved before applying anything** — most likely
my greps, which cannot see syntax. Report the tool's numbers either way; they supersede mine.

## Acceptance, which is unusually strong and already built

For **each** stage independently:

1. The tree **compiles** — `csc exit=0`, 0 errors. Never read a build through `| tail`.
2. A 600-tick oracle run is **byte identical to `oracle/mybase.txt`**, `rng` included. A refactor that
   changes no behaviour gives exactly this, so any difference is a real defect, not noise.
3. The rewriter is **idempotent**: running it twice changes nothing the second time.
4. The rewriter is **re-runnable from a fresh decompile** — that is its reason for existing. State
   whether you have tested that or only reasoned it.
5. `cargo test --release` green (unaffected, but cheap). Real saves unchanged
   (`36be1e8e59558b175afd4db6303424b8`).

The repeat rule applies to any rng-only disagreement; the drift's one known mechanism is now
eliminated, so **a new occurrence is evidence of something else** and must not be waved through.

## Also

- **Confirm the `inner` question first.** The survey reported `inner`, an `Item`, as `WorldItem`'s one
  object reference at `WorldItem.cs:44`; the parser lists 12 instance fields and `inner` is not among
  them. Settle it — it bears on the `WorldItem` layout — and correct whichever record is wrong.
- `WIRING.md` gains a section saying the `Entity` edits are produced by `tools/rewriter/`, with the
  command. That replaces a prose recipe for ~1,441 sites, which is the real win.
- Stop after Stage B. `Item`'s ~5,955 sites get the same analysis later, and the counts there are
  likely to reframe the same way.

## Report back

The dry-run counts against the greps, each stage's compile and byte-identical results separately, the
idempotence and fresh-decompile results, the three `ref`/`out` decisions, and the `inner` answer. Say
plainly if any acceptance criterion was reasoned rather than tested.
