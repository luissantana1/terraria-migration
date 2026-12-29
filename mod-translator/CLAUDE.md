# Mod translator: rules for agents

Read `README.md` here and "Start here" in `../HANDOFF.md`; the rules there hold here too. How it got here, and what is still left out: `../plans/84-translator-gaps.md`.

- **Build and test:** `./build.sh`, then `test/run.sh` (our own small mods, all the way to the game's check). Set-up of a computer: `../MACHINE_REPLICATION_GUIDE.md`.
- **`made`:** raise it by one when installed mods should be translated again; the game then says so in Manage Mods.
- **`translate.sh` runs whenever the user presses Translate:** never edit it in place (new file, then `mv`), and take the lock (`flock -n work/lock`) around `build.sh`.
- `work/MOD/{unwanted,refused}.tsv` hold what an earlier try refused: delete them before judging what a change brings.
- **Mods are other people's work:** nothing of a `.tmod`, no code or picture out of one, and no `tModLoader.dll` goes into git or a package. Pictures of the test mods are our own drawing.
- What is not known is left out and reported in `report.md`, never guessed. "It has an AI function" is not "it has its AI": look at the empty bodies and the parts left out.
- One round for a group of changes: per change a compile and a small mod; the whole of Calamity (about six minutes, 5 GB) once at the end.
- It was a private repository of its own until 2026-12-29; it is public now, as all of this repository.
