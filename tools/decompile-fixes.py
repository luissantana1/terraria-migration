#!/usr/bin/env python3
"""Turns the raw output of ilspycmd 11.1.0.9782 for Terraria 1.4.5.8 into the tree `pristine/` the tools read:  decompile-fixes.py FOLDER

Three kinds of change: what the decompiler writes and the compiler does not take (names of nested types, `ref` for `out`, conversions, casts of `this`);
two null checks it turned into number conversions, with which no world can be made; and a few lines of our own (hooks of the recorder, running without
Steam). The rules name methods and lines only: nothing of the original stands here. from-steam.sh compares the result with reference/original/pristine.sha256."""
import re, sys, pathlib

ROOT = pathlib.Path(sys.argv[1])
S, G = "Terraria/Social/", "Terraria/GameContent/"
D = G + "Generation/Dungeon/"
ST, WE = S + "Steam/", S + "WeGame/"

def sub(files, pattern, to, count=None):
    n = 0
    for f in files.split():
        p = ROOT / f
        t = p.read_bytes().decode("utf-8")
        t, k = re.subn(pattern, to, t)
        if not k: sys.exit(f"decompile-fixes: nothing to change in {f}: {pattern}")
        p.write_bytes(t.encode("utf-8")); n += k
    if count is not None and n != count: sys.exit(f"decompile-fixes: {n} places instead of {count}: {pattern}")

def out(f, *methods, keep=0):
    """In calls of these methods, `ref` is `out`; the last `keep` stay."""
    p = ROOT / f; lines = p.read_bytes().decode("utf-8").split("\n"); n = 0
    for i, l in enumerate(lines):
        for m in methods:
            at = l.find(m + "(")
            if at >= 0 and re.search(r"\bref ", l[at:]):
                k = len(re.findall(r"\bref ", l[at:])) - keep
                l = l[:at] + re.sub(r"\bref ", "out ", l[at:], count=k); n += 1
        lines[i] = l
    if not n: sys.exit(f"decompile-fixes: no call to change in {f}: {methods}")
    p.write_bytes("\n".join(lines).encode("utf-8"))

def put(f, *edits):
    """(line, how many lines go, our lines) with the line numbers of the raw file."""
    p = ROOT / f; lines = p.read_bytes().decode("utf-8").split("\n"); eol = "\r" if lines[0].endswith("\r") else ""
    for at, gone, ours in sorted(edits, reverse=True):
        lines[at:at + gone] = [o + eol for o in ours.split("\n")]
    p.write_bytes("\n".join(lines).encode("utf-8"))

# Lines of our own first: their places are counted in the raw files.
put("Terraria/Main.cs",
    (17016, 0, """\t\t// MIGRATION ORACLE: first statement of the update, so the hash is taken at the same
\t\t// point in both the instrumented host and the stock baseline. Inert without ORACLE_HASH.
\t\tTerraria.PortDiag.Oracle.Tick();"""),
    (17311, 0, """\t\t\t// MIGRATION ORACLE: an unfocused window must not pause a recorded run. Present in
\t\t\t// both the host and the baseline, so the arms behave identically.
\t\t\tif (Terraria.PortDiag.Oracle.IgnorePause())
\t\t\t{
\t\t\t\twantsToPause3 = false;
\t\t\t}"""),
    (18565, 0, """\t\t// MIGRATION ORACLE: record or replay input, right after the game has read the real
\t\t// input, so a replay overrides the keyboard instead of racing it.
\t\tTerraria.PortDiag.Oracle.Input();"""))
put("Terraria/Program.cs", (236, 0, '\t\t\tConsole.WriteLine("REF main.Run returned");'))
put("Terraria/SceneMetrics.cs", (143, 0, "\tpublic int TileCountOf(int tileType)\n\t{\n\t\treturn _tileCounts[tileType];\n\t}\n"))
put(S + "SocialAPI.cs", (65, 0, """\t\t// Local sandbox build: without a running Steam, skip the social modules.
\t\tif (!Steamworks.SteamAPI.IsSteamRunning())
\t\t{
\t\t\tConsole.WriteLine("REF Steam not running; social modules skipped.");
\t\t\treturn;
\t\t}"""))
put(ST + "CoreSocialModule.cs", (36, 2, """\t\t\t// Local sandbox build: run without Steam instead of exiting.
\t\t\tConsole.WriteLine("REF Steam not running; continuing without Steam.");
\t\t\tIsSteamValid = false;
\t\t\treturn;"""))
put(ST + "DLCSocialModule.cs", (24, 0, """\t\t// Local sandbox build: without a running Steam there are no DLC entitlements.
\t\tif (!Steamworks.SteamAPI.IsSteamRunning())
\t\t{
\t\t\treturn false;
\t\t}"""))
put("Terraria/Utilities/UnifiedRandom.cs", (62, 0, "\tpublic static bool TraceSamples;"))
sub("Terraria/Utilities/UnifiedRandom.cs", r"return (\(double\)InternalSample\(\) [^;\n]*);",
    r'double v = \1;\n\t\tif (TraceSamples) { System.Console.WriteLine("RNGS " + v.ToString("R")); }\n\t\treturn v;', 1)

# Nested types of generic ones, written as if they stood alone.
sub(f"Terraria/Audio/SoundPlayer.cs {G}Skies/AmbientSky.cs Terraria/Map/PingMapLayer.cs", r"(?<![\w.])ItemPair<(\w+)>", r"ReLogic.Utilities.SlotVector<\1>.ItemPair")
sub(" ".join(ST + f for f in "AchievementsSocialModule.cs CoreSocialModule.cs NetClientSocialModule.cs NetServerSocialModule.cs NetSocialModule.cs OverlaySocialModule.cs".split()),
    r"(?<![\w.])DispatchDelegate<(\w+)>", r"Steamworks.Callback<\1>.DispatchDelegate")
sub(f"{ST}SteamFileReadStream.cs {ST}WorkshopHelper.cs", r"(?<![\w.])APIDispatchDelegate<(\w+)>", r"Steamworks.CallResult<\1>.APIDispatchDelegate")
sub(ST + "Lobby.cs", r"(?<![\w.])APIDispatchDelegate<(\w+)>", r"CallResult<\1>.APIDispatchDelegate")
sub("Terraria/UI/Chat/ChatManager.cs", r"\(DrawCharacter\)", "(ReLogic.Graphics.DynamicSpriteFont.DrawCharacter)")
sub(S + "SocialAPI.cs", r"(?<![\w.])Platform\.IsWindows", "ReLogic.OS.Platform.IsWindows")

# Conversions.
sub(D + "LayoutProviders/DualDungeonLayoutProvider.cs", r"= Vector2D\.op_Implicit\(([\w.]+)\)\.", r"= (Vector2D)((Vector2D)(\1)).", 1)
sub(" ".join([D + "LayoutProviders/DualDungeonLayoutProvider.cs"] + [f"{D}Rooms/{r}.cs" for r in "BiomeDungeonRoom DungeonRoom GenShapeDungeonRoom RegularDungeonRoom".split()]),
    r"Vector2D\.op_Implicit\(", "(Vector2D)(")
sub(G + "UI/Chat/GlyphTagHandler.cs", r"switch \((\w+ - 5)\)", r"switch ((int)\1)", 1)
sub(ST + "Lobby.cs", r"\(ELobbyType\)\(!(\w+)\)", r"(Steamworks.ELobbyType)(!\1 ? 1 : 0)", 1)
sub("Terraria/WorldBuilding/WorldGenConfiguration.cs", r"\(int\)(val2?) == 0", r"\1 == null", 2)

# Protected members of the class above.
sub(f"{G}RGB/DebugKeyboard.cs {G}RGB/VirtualKeyboard.cs", r"\(\(RgbDevice\)this\)\.", "base.")
sub("Terraria/Utilities/EasyDeserializationJsonContractResolver.cs", r"\(\(DefaultContractResolver\)this\)\.", "base.")

out(G + "Creative/CreativeItemSacrificesCatalog.cs", "TryGetId")
out(S + "Base/AWorkshopEntry.cs", "TryGetValue")
out(ST + "AchievementsSocialModule.cs", "GetAchievement", "GetStat")
out(ST + "CloudSocialModule.cs", "GetFileNameAndSize")
out(ST + "Lobby.cs", "GetLobbyChatEntry")
out(ST + "NetClientSocialModule.cs", "GetP2PSessionState")
out(ST + "NetClientSocialModule.cs", "GetAuthSessionTicket", keep=1)
out(ST + "NetServerSocialModule.cs", "GetP2PSessionState")
out(ST + "NetSocialModule.cs", "GetP2PSessionState")
out(ST + "OverlaySocialModule.cs", "GetEnteredGamepadTextInput")
out(ST + "SteamP2PReader.cs", "IsP2PPacketAvailable", "ReadP2PPacket")
out(ST + "WorkshopHelper.cs", "GetItemInstallInfo", "GetQueryUGCResult", "GetItemUpdateProgress")
out(WE + "AchievementsSocialModule.cs", "HasAchieved", "GetStatValue")
out(WE + "CloudSocialModule.cs", "GetFileNameAndSize")
out(WE + "FriendsSocialModule.cs", "GetPlayerName")
out(WE + "NetClientSocialModule.cs", "GetLaunchAppParameters")
out(WE + "WeGameP2PReader.cs", "IsDataReady")
out("Terraria/Testing/DebugUtils.cs", "TryGetName")
out("Terraria/Testing/ScenarioTestLoadout.cs", "TryGetId")
out("Terraria/WorldBuilding/WorldGenConfiguration.cs", "TryGetValue")

# Where the libraries lie does not depend on the folder it was made in.
sub("Terraria.csproj", r"<HintPath>[^<]*/work/", "<HintPath>work/")
