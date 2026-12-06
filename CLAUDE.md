# Terraria port: rules for agents

- **Validation:** read `VALIDATION_RULES.md` before testing anything. In short, the same input must give the same
  gameplay and visual output as vanilla, unless the user decided the difference. Oracle hashes are not a gate any
  more; every change gets a smoke test, and the automated gameplay and visual tests are the checks.
- **Plans:** `PLATFORM_ARCHITECTURE.md` §11 gives the order of work; `plans/` has one document per step (the latest is
  plan 66, assets; plan 65 is the window and Vulkan renderer, plan 64 the gameplay test, plan 63 the simulation
  interface).
- **Code:** never hand-edit `server/` or `host/`; change them only through `tools/rewriter`. Commit locally with
  explicit paths; never push unless the user asks.
