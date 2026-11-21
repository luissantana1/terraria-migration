using System;
using System.IO;
using System.Runtime.InteropServices;
using Terraria.Utilities;

namespace Terraria.PortDiag;

internal static unsafe class ProjectileDefaultsGenerator
{
	private const int Count = 1136;
	private static bool _ran;

	internal static void RunIfRequested()
	{
		if (_ran) return;
		string path = Environment.GetEnvironmentVariable("PROJECTILE_DUMP_DEFAULTS");
		if (string.IsNullOrEmpty(path)) return;
		_ran = true;
		Directory.CreateDirectory(Path.GetDirectoryName(Path.GetFullPath(path)));
		UnifiedRandom saved = Main.rand;
		try
		{
			using FileStream output = new FileStream(path, FileMode.Create, FileAccess.Write, FileShare.None);
			using BinaryWriter writer = new BinaryWriter(output);
			writer.Write(0x32524450u); // PDR2: defaults followed by a packed new Projectile record and aux
			writer.Write(Count);
			writer.Write(sizeof(NativeProjectileRecord));
			for (int type = 0; type < Count; type++)
			{
				int max = RandomScaleMax(type);
				if (max != 0)
				{
					int seed = SeedWhoseFirstDrawIsZero(max);
					Main.rand = new UnifiedRandom(seed);
				}
				Projectile projectile = new Projectile();
				projectile.SetDefaults(type);
				NativeProjectileRecord record = default;
				NativeProjectileAux aux = default;
				ProjectileBridge.Pack(projectile, ref record, ref aux);
				if (max != 0 && FloatBits(record.Scale) != FloatBits(1f))
					throw new InvalidOperationException("Expected zero-draw scale for projectile " + type + ", got " + record.Scale.ToString("R"));
				byte[] bytes = new byte[sizeof(NativeProjectileRecord)];
				fixed (byte* destination = bytes) *(NativeProjectileRecord*)destination = record;
				writer.Write(bytes);
			}
			Projectile blank = new Projectile();
			NativeProjectileRecord blankRecord = default;
			NativeProjectileAux blankAux = default;
			ProjectileBridge.Pack(blank, ref blankRecord, ref blankAux);
			byte[] blankRecordBytes = new byte[sizeof(NativeProjectileRecord)];
			byte[] blankAuxBytes = new byte[sizeof(NativeProjectileAux)];
			fixed (byte* destination = blankRecordBytes) *(NativeProjectileRecord*)destination = blankRecord;
			fixed (byte* destination = blankAuxBytes) *(NativeProjectileAux*)destination = blankAux;
			writer.Write(blankRecordBytes);
			writer.Write(blankAuxBytes);
			writer.Flush();
			Console.WriteLine("[PROJECTILE] wrote " + Count + " default templates to " + path);
		}
		finally
		{
			Main.rand = saved;
		}
		Environment.Exit(0);
	}

	private static int FloatBits(float value) => BitConverter.ToInt32(BitConverter.GetBytes(value), 0);

	private static int RandomScaleMax(int type)
	{
		switch (type)
		{
			case 221:
			case 729:
			case 976:
			case 977:
			case 1045:
				return 30;
			case 1001:
				return 51;
			default:
				return 0;
		}
	}

	private static int SeedWhoseFirstDrawIsZero(int max)
	{
		for (int seed = 0; seed < 100000; seed++)
			if (new UnifiedRandom(seed).Next(max) == 0) return seed;
		throw new InvalidOperationException("No deterministic zero seed found for Next(" + max + ")");
	}
}
