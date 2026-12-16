// Dumps the sort key of every UTF-16 code unit (except surrogates) for the 12 GameCulture cultures, and the key of
// "<kana>U+30FC" for the prolonged sound mark rule, as the game's own Mono runtime (runtime/mscorlib.dll) computes them.
// Run by tools/gen-culture-collation.sh; output: dump.txt and long.txt in the current directory.
using System;
using System.Globalization;
using System.IO;
using System.Threading;

class CollationDump
{
	static void Main()
	{
		string[] cultures = { "en-US", "de-DE", "it-IT", "fr-FR", "es-ES", "ru-RU", "zh-Hans", "pt-BR", "pl-PL", "ja-JP", "ko-KR", "zh-Hant" };
		using (var w = new StreamWriter("dump.txt"))
		{
			foreach (string cn in cultures)
			{
				var ci = new CultureInfo(cn);
				Thread.CurrentThread.CurrentCulture = ci;
				for (int c = 0; c < 0x10000; c++)
				{
					if (c >= 0xD800 && c < 0xE000) continue;
					byte[] key = ci.CompareInfo.GetSortKey(((char)c).ToString()).KeyData;
					w.WriteLine(cn + "\t" + c.ToString("X4") + "\t" + BitConverter.ToString(key));
				}
			}
		}
		using (var w = new StreamWriter("long.txt"))
		{
			var ci = new CultureInfo("en-US");
			for (int c = 0x3040; c <= 0x30FF; c++)
			{
				string s = ((char)c).ToString() + "ー";
				w.WriteLine("en-US\t" + c.ToString("X4") + "\t" + BitConverter.ToString(ci.CompareInfo.GetSortKey(s).KeyData));
			}
			for (int c = 0xFF66; c <= 0xFF9F; c++)
			{
				string s = ((char)c).ToString() + "ー";
				w.WriteLine("en-US\t" + c.ToString("X4") + "\t" + BitConverter.ToString(ci.CompareInfo.GetSortKey(s).KeyData));
			}
		}
	}
}
