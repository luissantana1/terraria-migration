// Plan 76, 13-2: the few places where vanilla's message code touches buffers, sockets and Steam, rewritten before the translator reads it. What a message
// holds, who gets it and what it does stays vanilla's text. Every rule must fit exactly as often as it says, so a change of the sources is noticed.
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;

static class NetSource
{
	const string W = "Terraria.Host.Wire.";
	static readonly (string file, int times, string from, string to)[] Rules =
	{
		// One thread, one writer: a message is packed at the call (`Wire.Writer` starts it) and each `Send` shares its bytes.
		("NetMessage.cs", 1, "\t\tlock (buffer[num])\n\t\t{\n\t\t\tBinaryWriter writer = buffer[num].writer;\n\t\t\tif (writer == null)\n\t\t\t{\n\t\t\t\tbuffer[num].ResetWriter();\n\t\t\t\twriter = buffer[num].writer;\n\t\t\t}\n", "\t\t{\n\t\t\tBinaryWriter writer = " + W + "Writer();\n"),
		("NetMessage.cs", 1, "SendPacketToServer(buffer[num].writeBuffer);", W + "Send(256);"),
		("NetMessage.cs", 8, "SendPacket(buffer[num].writeBuffer, ", W + "Send("),
		("NetMessage.cs", 1, "\t\t\tbuffer[num].writeLocked = false;\n", ""),
		("NetMessage.cs", 1, "\t\t\tif (Main.verboseNetplay)\n\t\t\t{\n\t\t\t\tfor (int num29 = 0; num29 < num21; num29++)\n\t\t\t\t{\n\t\t\t\t}\n\t\t\t\tfor (int num30 = 0; num30 < num21; num30++)\n\t\t\t\t{\n\t\t\t\t\t_ = buffer[num].writeBuffer[num30];\n\t\t\t\t}\n\t\t\t}\n", ""),
		// The server's console is 13-7's.
		("NetMessage.cs", 1, "\t\t\t\tif ((Main.netMode == 2))\n\t\t\t\t{\n\t\t\t\t\tConsole.WriteLine(Language.GetTextValue(\"CLI.ClientWasBooted\", Netplay.Clients[num].Socket.GetRemoteAddress().ToString(), text));\n\t\t\t\t}\n", ""),
		("NetMessage.cs", 1, "\t\t\tConsole.WriteLine(Language.GetTextValue(\"Net.ServerAutoShutdown\"));\n", ""),
		("NetMessage.cs", 1, "\t\t\t\tif ((Main.netMode == 2))\n\t\t\t\t{\n\t\t\t\t\tConsole.WriteLine(Lang.mp[19].Format(Main.player[plr].name));\n\t\t\t\t}\n", ""),
		("NetMessage.cs", 1, "\t\t\tif ((Main.netMode == 2))\n\t\t\t{\n\t\t\t\tConsole.WriteLine(Lang.mp[20].Format(Netplay.Clients[plr].Name));\n\t\t\t}\n", ""),
		// No Steam: the lobby's number is 0, as vanilla writes without Steam.
		("NetMessage.cs", 1, "SocialAPI.Network != null", "false"),
		("NetMessage.cs", 1, "writer.Write(SocialAPI.Network.GetLobbyId());", ""),
		("NetMessage.cs", 1, "CompressTileBlock(number, (int)number2, (short)number3, (short)number4, writer.BaseStream);", W + "TileBlock(writer, number, (int)number2, (short)number3, (short)number4);"),
		("NetMessage.cs", 1, "return Netplay.Clients[plr].Socket.GetRemoteAddress().IsLocalHost();", "return " + W + "IsLocal(plr);"),
		("NetMessage.cs", 1, "\t\tDebugOptions.SyncToJoiningPlayer(plr);\n", ""),
		// The reader stands on the message (`crate::net::receive`).
		("MessageBuffer.cs", 1, "\tpublic BinaryReader reader;\n", "\tpublic BinaryReader reader => " + W + "Reader();\n"),
		("MessageBuffer.cs", 1, "\tpublic void ResetReader()\n\t{\n\t\tif (readerStream != null)\n\t\t{\n\t\t\treaderStream.Close();\n\t\t}\n\t\treaderStream = new MemoryStream(readBuffer);\n\t\treader = new BinaryReader(readerStream);\n\t}\n", ""),
		("MessageBuffer.cs", 1, "\t\tResetReader();\n\t\tResetWriter();\n", ""),
		("MessageBuffer.cs", 1, "\t\tArray.Clear(readBuffer, 0, readBuffer.Length);\n\t\tArray.Clear(writeBuffer, 0, writeBuffer.Length);\n\t\twriteLocked = false;\n\t\tmessageLength = 0;\n\t\ttotalData = 0;\n", ""),
		("MessageBuffer.cs", 1, "\t\tbroadcast = false;\n\t\tcheckBytes = false;\n", "\t\tbroadcast = false;\n"),
		("MessageBuffer.cs", 1, "b = (byte)(messageType = readBuffer[start]);", "reader.BaseStream.Position = start;\n\t\tb = (byte)(messageType = reader.ReadByte());"),
		("MessageBuffer.cs", 1, "\t\tMain.ActiveNetDiagnosticsUI.CountReadMessage(b, length);\n", ""),
		("MessageBuffer.cs", 1, "\t\tif (Main.verboseNetplay)\n\t\t{\n\t\t\tfor (int i = start; i < start + length; i++)\n\t\t\t{\n\t\t\t}\n\t\t\tfor (int j = start; j < start + length; j++)\n\t\t\t{\n\t\t\t\t_ = readBuffer[j];\n\t\t\t}\n\t\t}\n", ""),
		("MessageBuffer.cs", 1, "\t\tif (reader == null)\n\t\t{\n\t\t\tResetReader();\n\t\t}\n", ""),
		// Who may connect at all is asked before a message is read (13-4).
		("MessageBuffer.cs", 1, "\t\t\tNetServerSocialModule netServerSocialModule = SocialAPI.Network as NetServerSocialModule;\n\t\t\tRemoteAddress remoteAddress = Netplay.Clients[whoAmI].Socket.GetRemoteAddress();\n\t\t\tif (netServerSocialModule != null && netServerSocialModule.ShouldBlockAsNotFriends(remoteAddress))\n\t\t\t{\n\t\t\t\tNetMessage.TrySendData(2, whoAmI, -1, NetworkText.FromKey(\"Net.SteamHostOnlyAllowsFriends\"));\n\t\t\t}\n\t\t\telse if ((Main.netMode == 2) && Netplay.IsBanned(remoteAddress))\n", "\t\t\tif ((Main.netMode == 2) && " + W + "IsBanned(whoAmI))\n"),
		("MessageBuffer.cs", 1, "NetManager.Instance.Read(reader, whoAmI, length);", W + "ReadModule(whoAmI);"),
		// Vanilla's own test commands: never on.
		("MessageBuffer.cs", 1, "if (!DebugOptions.enableDebugCommands)", "if (true)"),
		("MessageBuffer.cs", 1, "player13.netOffset != Vector2.Zero && DebugOptions.ShowNetOffset", "false"),
		("MessageBuffer.cs", 1, "nPC5.netOffset != Vector2.Zero && DebugOptions.ShowNetOffset", "false"),
		// The status line under the menu's logo is the client's.
		("MessageBuffer.cs", 1, "Main.statusText = NetworkText.Deserialize(reader).ToString();", W + "Status(NetworkText.Deserialize(reader).ToString());"),
		("MessageBuffer.cs", 1, "reader.ReadString().Trim().Trim()", W + "Trimmed(reader.ReadString())"),
		("MessageBuffer.cs", 1, "Enum.IsDefined(typeof(TileChangeType), b7)", "b7 <= (byte)TileChangeType.ShimmerHoney"),
		("MessageBuffer.cs", 1, "\t\t\tif (OnTileChangeReceived != null)\n\t\t\t{\n\t\t\t\tOnTileChangeReceived(num89, num90, Math.Max(num91, num92), type7);\n\t\t\t}\n", "\t\t\tWorldGen.PlayLiquidChangeSound(type7, num89, num90, Math.Max(num91, num92));\n"),
		// The kinds 1 and 3 have no case further in.
		("MessageBuffer.cs", 2, "goto default;", "break;"),
		("MessageBuffer.cs", 1, "\t\t\t\tLocalizedText obj = (flag6 ? Lang.mp[11] : Lang.mp[12]);\n", ""),
		("MessageBuffer.cs", 1, "NetworkText.FromKey(obj.Key, Main.player[num51].name)", "flag6 ? NetworkText.FromKey(Lang.mp[11].Key, Main.player[num51].name) : NetworkText.FromKey(Lang.mp[12].Key, Main.player[num51].name)"),
		("MessageBuffer.cs", 1, "\t\t\tLocalizedText localizedText = Lang.mp[13 + num121];\n\t\t\tif (num121 == 5)\n\t\t\t{\n\t\t\t\tlocalizedText = Lang.mp[22];\n\t\t\t}\n", "\t\t\tint teamText = num121 == 5 ? 22 : 13 + num121;\n"),
		("MessageBuffer.cs", 1, "localizedText.Key", "Lang.mp[teamText].Key"),
		("MessageBuffer.cs", 1, "\t\t\t\tHalfVector2 halfVector = new HalfVector2\n\t\t\t\t{\n\t\t\t\t\tPackedValue = reader.ReadUInt32()\n\t\t\t\t};\n\t\t\t\tUtils.PoofOfSmoke(halfVector.ToVector2());\n", "\t\t\t\tUtils.PoofOfSmoke(reader.ReadPackedVector2());\n"),
		// The rest of the question is only a check of the program itself.
		("MessageBuffer.cs", 1, "Invariant.Assert(Main.player[num80].unacknowledgedTeleports-- >= 0, \"TeleportEntity player acks > teleports\");", "Main.player[num80].unacknowledgedTeleports--;"),
		// The size of the screen's own buttons is the client's.
		("MessageBuffer.cs", 1, "Main.FixUIScale();", ""),
		// `WorldGen.Hooks.Initialize` listens here too. In a world of one's own the program around calls it when the world is loaded (host.rs).
		("Player.cs", 1, "\t\t\tif (OnEnterWorld != null)\n", "\t\t\tif (Main.netMode == 1 && playerIndex == Main.myPlayer)\n\t\t\t{\n\t\t\t\tTerraria.Host.HostWrite.WorldLoaded();\n\t\t\t\tMain.ResetGameCounter();\n\t\t\t}\n\t\t\tif (OnEnterWorld != null)\n"),
		// Texts are strings in the port: they are there if somebody is named, not if they are another object than the empty one.
		("Lang.cs", 1, "bool flag = networkText != NetworkText.Empty;", "bool flag = proj >= 0;"),
		("Lang.cs", 1, "bool flag3 = networkText2 != NetworkText.Empty;", "bool flag3 = npc >= 0;"),
		("NetMessage.cs", 1, "writer.Write(new HalfVector2(number, number2).PackedValue);", "writer.WritePackedVector2(new Vector2(number, number2));"),
		("NetMessage.cs", 2, "writer.WriteRGB(new Color\n\t\t\t\t{\n\t\t\t\t\tPackedValue = (uint)number\n\t\t\t\t});", "writer.Write((byte)number);\n\t\t\t\twriter.Write((byte)(number >> 8));\n\t\t\t\twriter.Write((byte)(number >> 16));"),
		// What has not arrived yet is null there; the port's grid is whole from the start, so the parts that have arrived are asked.
		("WorldGen.cs", 1, "\t\t\treturn Main.tile[x, y] != null;\n", "\t\t\treturn Main.tile[x, y] != null && (Main.netMode != 1 || Main.sectionManager == null || Main.sectionManager.TileLoaded(x, y));\n"),
		// Other players and NPCs stand still where the world has not arrived.
		("Player.cs", 1, "else if (Main.tile[num2, num3] == null)", "else if (!WorldGen.IsTileLoaded(num2, num3))"),
		("Player.cs", 1, "else if (Main.tile[num2 - 3, num3] == null)", "else if (!WorldGen.IsTileLoaded(num2 - 3, num3))"),
		("Player.cs", 1, "else if (Main.tile[num2 + 3, num3] == null)", "else if (!WorldGen.IsTileLoaded(num2 + 3, num3))"),
		("Player.cs", 1, "else if (Main.tile[num2, num3 - 3] == null)", "else if (!WorldGen.IsTileLoaded(num2, num3 - 3))"),
		("Player.cs", 1, "else if (Main.tile[num2, num3 + 3] == null)", "else if (!WorldGen.IsTileLoaded(num2, num3 + 3))"),
		("NPC.cs", 1, "else if (Main.tile[num4 - 3, num5] == null)", "else if (!WorldGen.IsTileLoaded(num4 - 3, num5))"),
		("NPC.cs", 1, "else if (Main.tile[num4 + 3, num5] == null)", "else if (!WorldGen.IsTileLoaded(num4 + 3, num5))"),
		("NPC.cs", 1, "else if (Main.tile[num4, num5 - 3] == null)", "else if (!WorldGen.IsTileLoaded(num4, num5 - 3))"),
		("NPC.cs", 1, "else if (Main.tile[num4, num5 + 3] == null)", "else if (!WorldGen.IsTileLoaded(num4, num5 + 3))"),
		("RemoteClient.cs", 1, "\t\tif (Socket != null)\n\t\t{\n\t\t\treturn Socket.IsConnected();\n\t\t}\n\t\treturn false;\n", "\t\treturn " + W + "IsConnected(Id);\n"),
		("RemoteServer.cs", 1, "return Socket.IsConnected();", "return " + W + "IsConnected(256);"),
		("TETeleportationPylon.cs", 1, "base.NetPlaceEntityAttempt(x, y);", "NetMessage.SendData(86, -1, -1, null, Place(x, y), x, y);"),
		("CreativePowerManager.cs", 1, "if (item2.Value is IOnPlayerJoining onPlayerJoining)\n\t\t\t{\n\t\t\t\tonPlayerJoining.OnPlayerJoining(playerIndex);\n\t\t\t}", "if (item2.Value is CreativePowers.APerPlayerTogglePower own) own.OnPlayerJoining(playerIndex);\n\t\t\telse if (item2.Value is CreativePowers.APerPlayerSliderPower ownSlider) ownSlider.OnPlayerJoining(playerIndex);\n\t\t\telse if (item2.Value is CreativePowers.ASharedTogglePower shared) shared.OnPlayerJoining(playerIndex);\n\t\t\telse if (item2.Value is CreativePowers.ASharedSliderPower sharedSlider) sharedSlider.OnPlayerJoining(playerIndex);"),
		// Plan 76, 13-9: the user's decisions about vanilla's own faults in a game with others (D2-D7). WorldGen.cs keeps its line numbers.
		// D2: a player's computer does not judge a tree, a vine or furniture that touches a part of the world it does not have; it is judged when that arrives.
		("WorldGen.cs", 1, "\t\t\tint type = tile.type;\n\t\t\tif (Main.tileFrameImportant[type])\n\t\t\t{\n\t\t\t\tif (!noBreak || ", "\t\t\tint type = tile.type; if (Main.netMode == 1 && TouchesUnknown(i, j, tile)) return;\n\t\t\tif (Main.tileFrameImportant[type])\n\t\t\t{\n\t\t\t\tif (!noBreak || "),
		("WorldGen.cs", 1, "\tpublic static void TileFrame(int i, int j, bool resetFrame = false, bool noBreak = false)\n", "\tprivate static bool Unknown(int x, int y) { return InWorld(x, y) && !IsTileLoaded(x, y); } private static bool TouchesUnknown(int i, int j, Tile tile) { int type = tile.type; if (!Main.tileFrameImportant[type] && !TileID.Sets.IsVine[type] && type != 80 && type != 571) return false; if (!Unknown(i - 12, j - 12) && !Unknown(i + 12, j - 12) && !Unknown(i - 12, j + 12) && !Unknown(i + 12, j + 12)) return false; int left = i; int top = j; int right = i; int bottom = j; TileObjectData data = TileObjectData.GetTileData(tile); if (data != null) { left = i - tile.frameX % data.CoordinateFullWidth / (data.CoordinateWidth + data.CoordinatePadding); top = j - Math.Min(tile.frameY % data.CoordinateFullHeight / 18, data.Height - 1); right = left + data.Width - 1; bottom = top + data.Height - 1; } return Unknown(left - 1, top - 1) || Unknown(right + 1, top - 1) || Unknown(left - 1, bottom + 1) || Unknown(right + 1, bottom + 1); } public static void TileFrame(int i, int j, bool resetFrame = false, bool noBreak = false)\n"),
		// D3: a dye plant that has grown is told; one kind hangs from the ceiling.
		("WorldGen.cs", 1, "\tpublic static void plantDye(int i, int j, bool exoticPlant = false)\n\t{\n", "\tpublic static void plantDye(int i, int j, bool exoticPlant = false) { bool tell = Main.netMode == 2 && !isGeneratingOrLoadingWorld && InWorld(i, j, 10); bool above = tell && !IsDyePlant(i, j - 1); bool below = tell && !IsDyePlant(i, j + 1); GrowDye(i, j, exoticPlant); if (above && IsDyePlant(i, j - 1)) NetMessage.SendTileSquare(-1, i, j - 1); if (below && IsDyePlant(i, j + 1)) NetMessage.SendTileSquare(-1, i, j + 1); } private static bool IsDyePlant(int i, int j) { return Main.tile[i, j].active() && Main.tile[i, j].type == 227; } private static void GrowDye(int i, int j, bool exoticPlant)\n\t{\n"),
		// D4: so is a thorn that came up instead of the grass that was asked for, above the ground and under it.
		("WorldGen.cs", 1, "\t\t\t\t\tif (Main.tile[i, minJ].active() && Main.tile[i, minJ].type == num17)\n\t\t\t\t\t{\n\t\t\t\t\t\tMain.tile[i, minJ].CopyPaintAndCoating(Main.tile[i, j]);\n", "\t\t\t\t\tif (Main.tile[i, minJ].active())\n\t\t\t\t\t{\n\t\t\t\t\t\tif (Main.tile[i, minJ].type == num17) Main.tile[i, minJ].CopyPaintAndCoating(Main.tile[i, j]);\n"),
		("WorldGen.cs", 1, "\t\t\t\t\tif (Main.tile[i, minJ].active() && Main.tile[i, minJ].type == num3)\n\t\t\t\t\t{\n\t\t\t\t\t\tMain.tile[i, minJ].CopyPaintAndCoating(Main.tile[i, j]);\n", "\t\t\t\t\tif (Main.tile[i, minJ].active())\n\t\t\t\t\t{\n\t\t\t\t\t\tif (Main.tile[i, minJ].type == num3) Main.tile[i, minJ].CopyPaintAndCoating(Main.tile[i, j]);\n"),
		// D5: where a thing on the ground is that somebody lets go of, they are told too.
		("MessageBuffer.cs", 1, "NetMessage.TrySendData(22, -1, whoAmI, null, num60);", "NetMessage.TrySendData(22, -1, -1, null, num60);"),
		// D6: an NPC can have no direction; two bits vanilla leaves unused say so.
		("NetMessage.cs", 1, "bitsByte29[4] = nPC3.spawnNeedsSyncing && nPC3.shimmerTransparency > 0f;", "bitsByte29[4] = nPC3.spawnNeedsSyncing && nPC3.shimmerTransparency > 0f; bitsByte29[5] = nPC3.direction == 0; bitsByte29[6] = nPC3.directionY == 0;"),
		("MessageBuffer.cs", 1, "nPC5.direction = (bitsByte30[0] ? 1 : (-1));", "nPC5.direction = (bitsByte31[5] ? 0 : (bitsByte30[0] ? 1 : (-1)));"),
		("MessageBuffer.cs", 1, "nPC5.directionY = (bitsByte30[1] ? 1 : (-1));", "nPC5.directionY = (bitsByte31[6] ? 0 : (bitsByte30[1] ? 1 : (-1)));"),
		// D7: a refused chest takes away what the player's computer had put there, but not a chest that is there.
		("MessageBuffer.cs", 3, "\t\t\t\tif (num35 == -1)\n\t\t\t\t{\n\t\t\t\t\tWorldGen.KillTile(num32, num33);\n", "\t\t\t\tif (num35 == -1)\n\t\t\t\t{\n\t\t\t\t\tif (!ChestStands(num32, num33)) WorldGen.KillTile(num32, num33);\n"),
		("MessageBuffer.cs", 1, "\tpublic void GetData(", "\tprivate static bool ChestStands(int x, int y) { int wide = Main.tile[x, y].type == 88 ? 3 : 2; for (int i = 0; i < 8000; i++) { Chest c = Main.chest[i]; if (c != null && x >= c.x && x < c.x + wide && y >= c.y && y < c.y + 2) return true; } return false; }\n\tpublic void GetData("),
		// Most pairs of a shot and an NPC are far apart: the loop goes to the next that is near (12b, plan 90).
		("Projectile.cs", 1, "for (int i = 0; (i < Main.maxNPCs) & keepIterating; i++)\n\t\t{\n\t\t\tNPC nPC = Main.npc[i];\n\t\t\tif (nPC.active)\n\t\t\t{\n\t\t\t\tbool flag2 = (!usesLocalNPCImmunity", "for (int i = Terraria.Host.HostWrite.NextInReach(this, 0, projRectangle); (i < Main.maxNPCs) & keepIterating; i = Terraria.Host.HostWrite.NextInReach(this, i + 1, projRectangle))\n\t\t{\n\t\t\tNPC nPC = Main.npc[i];\n\t\t\tif (nPC.active)\n\t\t\t{\n\t\t\t\tbool flag2 = (!usesLocalNPCImmunity"),
	};

	public static string Fit(string file, string text, bool state)
	{
		string name = Path.GetFileName(file); bool dos = text.Contains("\r\n");
		bool module = file.Contains("NetModules") || name is "BannerSystem.cs" or "CraftingRequests.cs";
		var rules = Rules.Concat(ModSource.Rules); bool ruled = false; foreach (var r in rules) ruled |= r.file == name;
		// Which birds and clouds may come when: functions the state leaves out, and only the sky asks them.
		if (state && name == "AmbienceServer.cs")
		{
			var lines = text.Split('\n').ToList(); int gone = lines.RemoveAll(l => l.StartsWith("\t\t_spawnConditions[") || l.StartsWith("\t\t_secondarySpawnConditionsPerPlayer["));
			if (gone != 25) throw new Exception("AmbienceServer.cs: " + gone + " conditions");
			return string.Join("\n", lines);
		}
		if (!state || !module && !ruled) return text;
		if (dos) text = text.Replace("\r\n", "\n");
		// The native game always has the server flag, for what it leaves to the client; who sends and who receives is the network mode's question.
		if (module || name is "NetMessage.cs" or "MessageBuffer.cs") text = text.Replace("Main.dedServ", "(Main.netMode == 2)");
		foreach (var r in rules)
		{
			if (r.file != name) continue;
			int n = text.Split(r.from).Length - 1;
			if (n != r.times) throw new Exception($"{name}: a rule of NetSource.cs or ModSource.cs fits {n} times, not {r.times}: {r.from.Trim()}");
			text = text.Replace(r.from, r.to);
		}
		return text;
	}
}
