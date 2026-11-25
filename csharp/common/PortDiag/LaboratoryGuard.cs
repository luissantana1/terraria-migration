using System;
using System.Collections.Generic;
using System.Reflection;
using Microsoft.Xna.Framework;
using ReLogic.Utilities;
using Terraria.Achievements;
using Terraria.GameContent.Achievements;
using Terraria.Utilities;

namespace Terraria.PortDiag
{
	/// P23-LAB-001. Every laboratory run is bracketed by a fingerprint of the storages the laboratory may touch.
	/// `Run` captures each enumerated storage, runs the body, restores every storage, and then fingerprints it again.
	/// A storage whose fingerprint differs after the restore has leaked, and the run fails at once, naming the
	/// storage. The enumeration, with the granularity and survival rule of each storage, is in LOG.md, "P23-LAB-001".
	///
	/// The guard is off unless PROJECTILE_LAB_GUARD=1. It is expensive: every run walks every projectile, dust,
	/// gore, item and NPC slot by reflection.
	///
	/// PROJECTILE_LAB_LEAK reintroduces one historical leak, so the guard can be shown to catch it:
	///   shallow-clone        the projectile array is a shallow clone and only slot references are restored
	///   unisolated-tiles    the tile window is neither restored nor isolated around the type-1053 reference
	///   uncleared-projectiles  projectile slots are not restored between runs, so spawns survive
	///   owner-mount-unrestored  the captured dynamic owner mount is deliberately not restored
	internal static class LaboratoryGuard
	{
		private static readonly bool _enabled = Environment.GetEnvironmentVariable("PROJECTILE_LAB_GUARD") == "1";
		private static readonly string _leak = Environment.GetEnvironmentVariable("PROJECTILE_LAB_LEAK") ?? "";
		// Diagnostic only (LAB-004 step 2): tile storage is captured but neither restored nor compared.
		private static readonly bool _tileObserve = Environment.GetEnvironmentVariable("PROJECTILE_LAB_TILE_OBSERVE") == "1";

		/// True while KillCommonSweep runs. Only laboratory runs are bracketed.
		internal static bool Active;
		internal static long Runs;
		internal static long Leaks;

		internal static bool Enabled { get { return _enabled; } }
		internal static string Leak { get { return _leak; } }

		private static readonly Dictionary<Type, FieldInfo[]> FieldsByType = new Dictionary<Type, FieldInfo[]>();

		/// The state of one storage, held as an opaque token between capture and restore.
		private sealed class Section
		{
			internal string Name;
			internal Func<object> Capture;
			internal Action<object> Restore;
			internal Func<ulong> Hash;
			internal Action Dirty;
			/// Not lab-owned: no run may change it, so it is checked before the restore as well as after.
			internal bool Untouchable;
			/// Whether the storage exists in this build. Null means it always does.
			internal Func<bool> Present;
		}

		private static List<Section> _sections;

		/// PROJECTILE_CONTEXT_AUDIT=1: print, for each laboratory Kill, the pump facts its reference changes. Printed, not failed.
		internal static bool Audit { get { return Environment.GetEnvironmentVariable("PROJECTILE_CONTEXT_AUDIT") == "1"; } }

		/// P23-LAB-004: the pump's context, or one of its buffers, differs from the capture taken before the reference. The
		/// names say which fact was read after a reference had already run.
		internal static void ContextDiffers(int projectileType, List<string> names)
		{
			Leaks++;
			ProjectileBridge.LaboratoryFail("Kill type=" + projectileType + " pump facts differ from their pre-reference capture: " + string.Join(",", names));
		}

		/// Run `body` as one laboratory Kill. Owner and local slots are values captured by the caller before the body.
		/// Valid distinct slots beyond the permanently covered player 0 receive dynamic player and mount sections.
		/// The body may change the storages it is given; the guard restores them, then fails the run if any storage still
		/// differs from its pre-run fingerprint. Outside a laboratory, or with the guard off, `body` runs unchanged.
		internal static void Run(string label, int ownerSlot, int localPlayerSlot, Action body)
		{
			Bracket(label, body, false, ownerSlot, localPlayerSlot);
		}

		/// Run `body` as one laboratory sweep, which must leave the storages as it found them. Its own restore is trusted
		/// only after the guard has looked: a storage that differs before the guard's restore is a leak, even if the restore
		/// would have repaired it. This is what catches a sweep that mutates a shared object.
		internal static void RunSweep(string label, Action body)
		{
			Bracket(label, body, true, -1, -1);
		}

		private static void Bracket(string label, Action body, bool mustBeUntouched, int ownerSlot, int localPlayerSlot)
		{
			if (!_enabled || !Active)
			{
				body();
				return;
			}
			Runs++;
			List<Section> sections = new List<Section>(Sections());
			AddDynamicPlayerSections(sections, ownerSlot, true);
			if (localPlayerSlot != ownerSlot) AddDynamicPlayerSections(sections, localPlayerSlot, false);
			object[] tokens = new object[sections.Count];
			ulong[] before = new ulong[sections.Count];
			for (int i = 0; i < sections.Count; i++)
			{
				tokens[i] = sections[i].Capture();
				before[i] = sections[i].Hash();
			}
			try
			{
				// Guarded fixtures restore their managed RNG cursor below. Suppress the independent
				// native shadow while that cursor is transactional, otherwise the two cursors diverge
				// after the restore. The Kill command tape still checks every draw and its ordering.
				UnifiedRandomBridge.BeginSuppressed();
				try { body(); }
				finally { UnifiedRandomBridge.EndSuppressed(); }
			}
			finally
			{
				string footprint = Changed(sections, before, sec => mustBeUntouched || sec.Untouchable);
				for (int i = 0; i < sections.Count; i++)
				{
					sections[i].Restore(tokens[i]);
				}
				string unrestored = Changed(sections, before, sec => true);
				if (footprint != null || unrestored != null)
				{
					Leaks++;
					string detail = label + " leaked storage=" + (footprint ?? unrestored);
					if (unrestored != null)
					{
						detail += " unrestored=" + unrestored;
					}
					ProjectileBridge.LaboratoryFail(detail);
				}
			}
		}

		private static void AddDynamicPlayerSections(List<Section> sections, int slot, bool owner)
		{
			if (slot <= 0 || Main.player == null || slot >= Main.player.Length || Main.player[slot] == null) return;
			sections.Add(PlayerSection(slot));
			sections.Add(PlayerMountSection(slot, owner));
		}

		/// The storages whose fingerprint differs from `before`, comma-separated, or null when none differ.
		private static string Changed(List<Section> sections, ulong[] before, Func<Section, bool> include)
		{
			string changed = null;
			for (int i = 0; i < sections.Count; i++)
			{
				if (_tileObserve && sections[i].Name.StartsWith("tiles")) continue;
				if (include(sections[i]) && sections[i].Hash() != before[i])
				{
					changed = (changed == null ? "" : changed + ",") + sections[i].Name;
				}
			}
			return changed;
		}

		/// Dirty each storage in turn and prove that its restore brings back the exact fingerprint. Run with
		/// PROJECTILE_LAB_GUARD_SELFTEST=1. Under a PROJECTILE_LAB_LEAK value, the affected storage reports restored=false.
		internal static void SelfTest()
		{
			if (Environment.GetEnvironmentVariable("PROJECTILE_LAB_GUARD_SELFTEST") != "1")
			{
				return;
			}
			foreach (Section section in Sections())
			{
				if (section.Present != null && !section.Present())
				{
					Console.WriteLine("[LAB-GUARD] selftest storage=" + section.Name + " absent (not created in this build)");
					continue;
				}
				ulong before = section.Hash();
				object token = section.Capture();
				section.Dirty();
				bool dirtied = section.Hash() != before;
				section.Restore(token);
				bool restored = section.Hash() == before;
				Console.WriteLine("[LAB-GUARD] selftest storage=" + section.Name + " dirtied=" + dirtied + " restored=" + restored);
			}
			string saveFile = System.IO.Path.Combine(Main.SavePath, "achievements.dat");
			bool hadSaveFile = System.IO.File.Exists(saveFile);
			// The achievement sections, against a standalone manager. It is not Main's: Main's manager does not exist in the
			// dedicated server. Its saves go to the save directory, so the test runs only in the sandbox.
			if (Main.SavePath.Contains("ref-sandbox"))
			{
				AchievementManager standalone = new AchievementManager();
				Achievement test = new Achievement("LAB_GUARD_TEST");
				test.AddCondition(CustomFlagCondition.Create("Do"));
				standalone.Register(test);
				foreach (Section section in new List<Section> { AchievementFileSection("achievements.dat (standalone)", () => standalone, "LAB_GUARD_TEST"), AchievementStateSection("standalone achievements", () => standalone, "LAB_GUARD_TEST", "Do") })
				{
					ulong before = section.Hash();
					object token = section.Capture();
					section.Dirty();
					bool dirtied = section.Hash() != before;
					section.Restore(token);
					bool restored = section.Hash() == before;
					Console.WriteLine("[LAB-GUARD] selftest storage=" + section.Name + " dirtied=" + dirtied + " restored=" + restored);
				}
				if (!hadSaveFile && System.IO.File.Exists(saveFile))
				{
					// The standalone test created this file in the sandbox. Remove it, so later runs start from the state they found.
					System.IO.File.Delete(saveFile);
					Console.WriteLine("[LAB-GUARD] selftest removed the sandbox achievements.dat it created");
				}
			}
			else
			{
				Console.WriteLine("[LAB-GUARD] selftest achievements skipped: the save directory is not the sandbox");
			}
			// The tracked-sound storage is not sampled: PlayTrackedSound returns SlotId.Invalid under a dedicated server, which
			// is measured here rather than assumed (SoundEngine.PlayTrackedSound, `Main.dedServ` branch).
			SlotId probe = Terraria.Audio.SoundEngine.PlayTrackedSound(Terraria.ID.SoundID.DD2_SkyDragonsFuryCircle, Vector2.Zero);
			Console.WriteLine("[LAB-GUARD] probe tracked-sound dedServ=" + Main.dedServ + " returnedInvalid=" + (probe.ToFloat() == SlotId.Invalid.ToFloat()));
			Console.WriteLine("[LAB-GUARD] probe achievements manager null=" + (Main.Achievements == null));
		}

		private static List<Section> Sections()
		{
			if (_sections == null)
			{
				_sections = BuildSections();
			}
			return _sections;
		}

		private static AchievementManager _standalone;

		/// The standalone manager for the reintroduced achievement leak. It is created only in the sandbox.
		private static AchievementManager Standalone()
		{
			if (_standalone == null)
			{
				_standalone = new AchievementManager();
				Achievement test = new Achievement("LAB_GUARD_TEST");
				test.AddCondition(CustomFlagCondition.Create("Do"));
				_standalone.Register(test);
			}
			return _standalone;
		}

		/// The reintroduced leak `achievement-standalone`: a completion inside a guarded Kill, on the standalone manager.
		internal static void InjectStandaloneCompletion()
		{
			Standalone().GetCondition("LAB_GUARD_TEST", "Do").Complete();
		}

		private static List<Section> BuildSections()
		{
			List<Section> list = new List<Section>();
			list.Add(ArraySection("Main.projectile", () => Main.projectile, a => Main.projectile = (Projectile[])a, i => { Vector2 p = Main.projectile[3].position; p.X += 1f; Main.projectile[3].position = p; Main.projectile[4] = new Projectile(); }, _leak != "shallow-clone", _leak == "uncleared-projectiles"));
			list.Add(ArraySection("Main.dust", () => Main.dust, a => Main.dust = (Dust[])a, i => { Vector2 p = Main.dust[5].position; p.X += 1f; Main.dust[5].position = p; }, true, false));
			list.Add(ArraySection("Main.gore", () => Main.gore, a => Main.gore = (Gore[])a, i => { Vector2 p = Main.gore[5].position; p.X += 1f; Main.gore[5].position = p; }, true, false));
			list.Add(ArraySection("Main.item", () => Main.item, a => Main.item = (WorldItem[])a, i => { Vector2 p = Main.item[5].position; p.X += 1f; Main.item[5].position = p; }, true, false));
			list.Add(ArraySection("Main.npc", () => Main.npc, a => Main.npc = (NPC[])a, i => Main.npc[5].life += 1, true, false));
			list.Add(TileSection());
			list.Add(SlotRegistrySection());
			list.Add(RandSection("Main.rand", () => Main.rand, value => Main.rand = value));
			FieldInfo soundRandom = typeof(Terraria.Audio.SoundStyle).GetField("_random", BindingFlags.Static | BindingFlags.NonPublic);
			if (soundRandom == null) throw new MissingFieldException("Terraria.Audio.SoundStyle", "_random");
			list.Add(RandSection("SoundStyle._random", () => (UnifiedRandom)soundRandom.GetValue(null), value => soundRandom.SetValue(null, value)));
			list.Add(MainStaticsSection());
			list.Add(PlayerSection(0));
			list.Add(NpcPillarSection());
			list.Add(PlayerMountSection(0, false));
			list.Add(AchievementFileSection("achievements.dat", () => Main.Achievements, "TO_INFINITY_AND_BEYOND"));
			list.Add(AchievementStateSection("Main.Achievements", () => Main.Achievements, "TO_INFINITY_AND_BEYOND", "Do"));
			if (_leak == "achievement-standalone" && Main.SavePath.Contains("ref-sandbox"))
			{
				list.Add(AchievementStateSection("standalone achievements", Standalone, "LAB_GUARD_TEST", "Do"));
				list.Add(AchievementFileSection("achievements.dat (standalone)", Standalone, "LAB_GUARD_TEST"));
			}
			return list;
		}

		/// `Main.projectile` is the storage the historical leaks came from. Its `deep` flag decides whether each object's
		/// fields are captured or only its slot reference. `skipElements` reproduces "not restored between runs".
		private static Section ArraySection(string name, Func<Array> get, Action<Array> set, Action<int> dirty, bool deep, bool skipElements)
		{
			return new Section
			{
				Name = name,
				Capture = () =>
				{
					Array arr = get();
					Array refs = (Array)arr.Clone();
					ObjectSnap[] snaps = new ObjectSnap[arr.Length];
					if (deep)
					{
						for (int i = 0; i < arr.Length; i++)
						{
							object element = arr.GetValue(i);
							if (element != null)
							{
								snaps[i] = CaptureObject(element);
							}
						}
					}
					return new ArrayToken { Array = arr, Refs = refs, Snaps = snaps };
				},
				Restore = token =>
				{
					ArrayToken t = (ArrayToken)token;
					set(t.Array);
					if (skipElements)
					{
						return;
					}
					Array.Copy(t.Refs, t.Array, t.Array.Length);
					for (int i = 0; i < t.Snaps.Length; i++)
					{
						if (t.Snaps[i] != null)
						{
							RestoreObject(t.Snaps[i]);
						}
					}
				},
				Hash = () =>
				{
					Array arr = get();
					ulong h = 14695981039346656037UL;
					for (int i = 0; i < arr.Length; i++)
					{
						MixRoot(ref h, arr.GetValue(i));
					}
					return h;
				},
				Dirty = () => dirty(0),
			};
		}

		/// The 16x16 tile window the type-1053 reference writes. Identity and field values are both restored.
		private static Section TileSection()
		{
			const int span = 16;
			return new Section
			{
				Name = "tiles[0,16)^2",
				Capture = () =>
				{
					Tile[,] refs = new Tile[span, span];
					ObjectSnap[] snaps = new ObjectSnap[span * span];
					for (int x = 0; x < span; x++)
					{
						for (int y = 0; y < span; y++)
						{
							refs[x, y] = Main.tile[x, y];
							if (refs[x, y] != null)
							{
								snaps[x * span + y] = CaptureObject(refs[x, y]);
							}
						}
					}
					return new TileToken { Refs = refs, Snaps = snaps };
				},
				Restore = token =>
				{
					if (_leak == "unisolated-tiles" || _tileObserve)
					{
						return;
					}
					TileToken t = (TileToken)token;
					for (int x = 0; x < span; x++)
					{
						for (int y = 0; y < span; y++)
						{
							if (!ReferenceEquals(Main.tile[x, y], t.Refs[x, y]))
							{
								TileGridBridge.Assign(Main.tile, x, y, t.Refs[x, y]);
							}
							if (t.Snaps[x * span + y] != null)
							{
								RestoreObject(t.Snaps[x * span + y]);
								TileGridBridge.Resync(Main.tile, x, y);
							}
						}
					}
				},
				Hash = () =>
				{
					ulong h = 14695981039346656037UL;
					for (int x = 0; x < span; x++)
					{
						for (int y = 0; y < span; y++)
						{
							MixRoot(ref h, Main.tile[x, y]);
						}
					}
					return h;
				},
				Dirty = () =>
				{
					TileGridBridge.Assign(Main.tile, 2, 3, new Tile());
					Main.tile[2, 4].liquid++;
				},
			};
		}

		/// The projectile key registry: per-slot generations and the key-to-slot map (`Projectile.slotGenerations`, `keyToIndex`).
		private static Section SlotRegistrySection()
		{
			return new Section
			{
				Name = "Projectile.slotGenerations+keyToIndex",
				Capture = () => new Object[] { (int[])ProjectileBridge.LabSlotGenerations().Clone(), (int[,])ProjectileBridge.LabKeyToIndex().Clone() },
				Restore = token =>
				{
					object[] t = (object[])token;
					Array.Copy((int[])t[0], ProjectileBridge.LabSlotGenerations(), ((int[])t[0]).Length);
					Array.Copy((int[,])t[1], ProjectileBridge.LabKeyToIndex(), ((int[,])t[1]).Length);
				},
				Hash = () =>
				{
					ulong h = 14695981039346656037UL;
					foreach (int value in ProjectileBridge.LabSlotGenerations()) { Mix(ref h, value); }
					foreach (int value in ProjectileBridge.LabKeyToIndex()) { Mix(ref h, value); }
					return h;
				},
				Dirty = () => ProjectileBridge.LabSlotGenerations()[0]++,
			};
		}

		/// A managed RNG's identity and cursor (inext and SeedArray) are restored. Main.rand and
		/// WorldGen.genRand normally begin aliased, but laboratory assignments can split them, so
		/// both roots must be captured independently.
		private static Section RandSection(string name, Func<UnifiedRandom> get, Action<UnifiedRandom> set)
		{
			return new Section
			{
				Name = name,
				Capture = () => { UnifiedRandom value = get(); return new RandToken { Obj = value, Snap = CaptureObject(value) }; },
				Restore = token =>
				{
					RandToken t = (RandToken)token;
					set((UnifiedRandom)t.Obj);
					RestoreObject(t.Snap);
					UnifiedRandomBridge.ResyncFromManaged((UnifiedRandom)t.Obj);
				},
				Hash = () =>
				{
					ulong h = 14695981039346656037UL;
					MixRoot(ref h, get());
					return h;
				},
				Dirty = () => get().Next(),
			};
		}

		/// Primitive, enum, string and value-typed statics of `Main`, by value. Reference-typed statics are their own storages.
		private static Section MainStaticsSection()
		{
			List<FieldInfo> fields = new List<FieldInfo>();
			foreach (FieldInfo field in typeof(Main).GetFields(BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic))
			{
				if (field.IsInitOnly || field.IsLiteral)
				{
					continue;
				}
				Type type = field.FieldType;
				if (type.IsPrimitive || type.IsEnum || type == typeof(string) || (type.IsValueType && !type.IsGenericType))
				{
					fields.Add(field);
				}
			}
			FieldInfo[] statics = fields.ToArray();
			return new Section
			{
				Name = "Main statics",
				Capture = () =>
				{
					object[] values = new object[statics.Length];
					for (int i = 0; i < statics.Length; i++) { values[i] = statics[i].GetValue(null); }
					return values;
				},
				Restore = token =>
				{
					object[] values = (object[])token;
					for (int i = 0; i < statics.Length; i++) { statics[i].SetValue(null, values[i]); }
				},
				Hash = () =>
				{
					ulong h = 14695981039346656037UL;
					for (int i = 0; i < statics.Length; i++) { MixValue(ref h, statics[i].GetValue(null), 0); }
					return h;
				},
				Dirty = () => Main.windCounter++,
			};
		}

		/// One `Main.player` slot: its fields by value, its arrays by value, and the slot reference.
		private static Section PlayerSection(int slot)
		{
			return new Section
			{
				Name = "Main.player[" + slot + "]",
				Capture = () => new PlayerToken { Slot = Main.player[slot], Snap = CaptureObject(Main.player[slot]) },
				Restore = token =>
				{
					PlayerToken t = (PlayerToken)token;
					Main.player[slot] = (Player)t.Slot;
					RestoreObject(t.Snap);
				},
				Hash = () =>
				{
					ulong h = 14695981039346656037UL;
					MixRoot(ref h, Main.player[slot]);
					return h;
				},
				Dirty = () => Main.player[slot].statLife++,
			};
		}

		/// An achievement manager's completion state, observed through the public API. `manager` is `Main.Achievements` in the
		/// laboratory, or a standalone manager that the self-test builds. A condition that completes completes its achievement, so
		/// the state is observed at achievement granularity. Restore is exact only for an achievement that was incomplete before
		/// the run, through the public `Achievement.ClearProgress()`. An achievement that was complete cannot be made incomplete
		/// through the public API, so it is detected only.
		private static Section AchievementStateSection(string name, Func<AchievementManager> manager, string achievement, string condition)
		{
			return new Section
			{
				Name = name,
				Untouchable = true,
				Present = () => manager() != null,
				Capture = () =>
				{
					AchievementManager m = manager();
					if (m == null)
					{
						return new AchievementToken { Items = null };
					}
					List<Achievement> list = m.CreateAchievementsList();
					bool[] complete = new bool[list.Count];
					for (int i = 0; i < list.Count; i++) { complete[i] = list[i].IsCompleted; }
					return new AchievementToken { Items = list, Complete = complete };
				},
				Restore = token =>
				{
					AchievementToken t = (AchievementToken)token;
					if (t.Items == null)
					{
						return;
					}
					for (int i = 0; i < t.Items.Count; i++)
					{
						if (!t.Complete[i] && t.Items[i].IsCompleted)
						{
							t.Items[i].ClearProgress();
						}
					}
				},
				Hash = () =>
				{
					ulong h = 14695981039346656037UL;
					AchievementManager m = manager();
					if (m == null)
					{
						Mix(ref h, -2);
						return h;
					}
					foreach (Achievement entry in m.CreateAchievementsList())
					{
						Mix(ref h, entry.Name.GetHashCode());
						Mix(ref h, entry.IsCompleted ? 1 : 0);
					}
					return h;
				},
				// Completing the condition is a real completion: it runs the manager's save, and its chat and sound.
				Dirty = () => manager().GetCondition(achievement, condition).Complete(),
			};
		}

		/// `achievements.dat` in the save directory, by bytes. The manager saves on every completion (AchievementManager.Save).
		/// The guard cannot restore the file, so a change is detected and reported as unrestored.
		private static Section AchievementFileSection(string name, Func<AchievementManager> manager, string achievement)
		{
			return new Section
			{
				Name = name,
				Untouchable = true,
				Present = () => manager() != null,
				Capture = () => null,
				Restore = token => { },
				Hash = () =>
				{
					string path = System.IO.Path.Combine(Main.SavePath, "achievements.dat");
					ulong h = 14695981039346656037UL;
					if (!System.IO.File.Exists(path))
					{
						Mix(ref h, -1);
						return h;
					}
					foreach (byte b in System.IO.File.ReadAllBytes(path))
					{
						Mix(ref h, b);
					}
					return h;
				},
				// Complete, which saves; then clear the progress so the in-memory state is returned to clear.
				Dirty = () =>
				{
					AchievementManager m = manager();
					m.GetCondition(achievement, "Do").Complete();
					m.CreateAchievementsList().Find(a => a.Name == achievement).ClearProgress();
				},
			};
		}

		/// The four pillar shield statics on `NPC`. A pillar's kill decrements them; the guard restores them by value.
		private static Section NpcPillarSection()
		{
			FieldInfo[] statics = new FieldInfo[] {
				typeof(NPC).GetField("ShieldStrengthTowerSolar", BindingFlags.Static | BindingFlags.Public),
				typeof(NPC).GetField("ShieldStrengthTowerVortex", BindingFlags.Static | BindingFlags.Public),
				typeof(NPC).GetField("ShieldStrengthTowerNebula", BindingFlags.Static | BindingFlags.Public),
				typeof(NPC).GetField("ShieldStrengthTowerStardust", BindingFlags.Static | BindingFlags.Public),
			};
			return new Section
			{
				Name = "NPC.ShieldStrengthTower*",
				Capture = () =>
				{
					object[] values = new object[statics.Length];
					for (int i = 0; i < statics.Length; i++) { values[i] = statics[i].GetValue(null); }
					return values;
				},
				Restore = token =>
				{
					object[] values = (object[])token;
					for (int i = 0; i < statics.Length; i++) { statics[i].SetValue(null, values[i]); }
				},
				Hash = () =>
				{
					ulong h = 14695981039346656037UL;
					for (int i = 0; i < statics.Length; i++) { MixValue(ref h, statics[i].GetValue(null), 0); }
					return h;
				},
				Dirty = () => NPC.ShieldStrengthTowerSolar++,
			};
		}

		/// One player slot's mount object, by value. The player section holds the mount only as a
		/// reference, so a change to the mount's own fields would otherwise be invisible.
		private static Section PlayerMountSection(int slot, bool dynamicOwner)
		{
			return new Section
			{
				Name = "Main.player[" + slot + "].mount",
				Capture = () => CaptureObject(Main.player[slot].mount),
				Restore = token => { if (!dynamicOwner || _leak != "owner-mount-unrestored") RestoreObject((ObjectSnap)token); },
				Hash = () =>
				{
					ulong h = 14695981039346656037UL;
					MixRoot(ref h, Main.player[slot].mount);
					return h;
				},
				Dirty = () => Main.player[slot].mount.SetMount(8, Main.player[slot]),
			};
		}

		private sealed class AchievementToken
		{
			internal List<Achievement> Items;
			internal bool[] Complete;
		}

		private sealed class ArrayToken
		{
			internal Array Array;
			internal Array Refs;
			internal ObjectSnap[] Snaps;
		}

		private sealed class TileToken
		{
			internal Tile[,] Refs;
			internal ObjectSnap[] Snaps;
		}

		private sealed class RandToken
		{
			internal object Obj;
			internal ObjectSnap Snap;
		}

		private sealed class PlayerToken
		{
			internal object Slot;
			internal ObjectSnap Snap;
		}

		/// The field values of one object. An array-typed field is kept as its original array and a copy of its contents.
		private sealed class ObjectSnap
		{
			internal object Target;
			internal FieldInfo[] Fields;
			internal object[] Values;
			internal Array[] Arrays;
			internal Array[] ArrayCopies;
		}

		private static FieldInfo[] InstanceFields(Type type)
		{
			FieldInfo[] fields;
			if (FieldsByType.TryGetValue(type, out fields))
			{
				return fields;
			}
			List<FieldInfo> list = new List<FieldInfo>();
			for (Type t = type; t != null && t != typeof(object); t = t.BaseType)
			{
				list.AddRange(t.GetFields(BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.DeclaredOnly));
			}
			fields = list.ToArray();
			FieldsByType[type] = fields;
			return fields;
		}

		private static ObjectSnap CaptureObject(object target)
		{
			FieldInfo[] fields = InstanceFields(target.GetType());
			ObjectSnap snap = new ObjectSnap
			{
				Target = target,
				Fields = fields,
				Values = new object[fields.Length],
				Arrays = new Array[fields.Length],
				ArrayCopies = new Array[fields.Length],
			};
			for (int i = 0; i < fields.Length; i++)
			{
				object value = fields[i].GetValue(target);
				snap.Values[i] = value;
				Array array = value as Array;
				if (array != null)
				{
					snap.Arrays[i] = array;
					snap.ArrayCopies[i] = (Array)array.Clone();
				}
			}
			return snap;
		}

		private static void RestoreObject(ObjectSnap snap)
		{
			for (int i = 0; i < snap.Fields.Length; i++)
			{
				if (snap.Arrays[i] != null)
				{
					snap.Fields[i].SetValue(snap.Target, snap.Arrays[i]);
					Array.Copy(snap.ArrayCopies[i], snap.Arrays[i], snap.ArrayCopies[i].Length);
				}
				else
				{
					snap.Fields[i].SetValue(snap.Target, snap.Values[i]);
				}
			}
		}

		/// A root object: its identity and every field value. A reference-typed field contributes identity only.
		private static void MixRoot(ref ulong h, object root)
		{
			if (root == null)
			{
				Mix(ref h, 0);
				return;
			}
			Mix(ref h, System.Runtime.CompilerServices.RuntimeHelpers.GetHashCode(root));
			foreach (FieldInfo field in InstanceFields(root.GetType()))
			{
				MixValue(ref h, field.GetValue(root), 1);
			}
		}

		private static void MixValue(ref ulong h, object value, int depth)
		{
			if (value == null)
			{
				Mix(ref h, 0);
				return;
			}
			Type type = value.GetType();
			if (type == typeof(float))
			{
				Mix(ref h, BitConverter.SingleToInt32Bits((float)value));
			}
			else if (type == typeof(double))
			{
				Mix(ref h, BitConverter.DoubleToInt64Bits((double)value));
			}
			else if (type.IsPrimitive || type.IsEnum || type == typeof(string))
			{
				Mix(ref h, value.GetHashCode());
			}
			else if (type.IsArray)
			{
				Array array = (Array)value;
				Mix(ref h, array.Length);
				if (depth < 3)
				{
					foreach (object element in array)
					{
						MixValue(ref h, element, depth + 1);
					}
				}
			}
			else if (type.IsValueType)
			{
				if (depth < 3)
				{
					foreach (FieldInfo field in InstanceFields(type))
					{
						MixValue(ref h, field.GetValue(value), depth + 1);
					}
				}
			}
			else
			{
				Mix(ref h, System.Runtime.CompilerServices.RuntimeHelpers.GetHashCode(value));
			}
		}

		private static void Mix(ref ulong h, long value)
		{
			unchecked
			{
				h ^= (ulong)value;
				h *= 1099511628211UL;
			}
		}
	}
}
