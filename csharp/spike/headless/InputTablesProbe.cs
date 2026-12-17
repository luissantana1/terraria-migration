// plan 71, sub-step 9a2: the DLL-reflection cross-check of the XNA name tables. NOT COMPILED and NOT RUN in 9a2 (written only;
// tools/gen-input-tables.sh builds and runs it on the user's go, and mono is not on PATH on this machine).
//
// Reads the installed FNA.dll by reflection and prints one line per member:
//   KEY <name> <value>      for Microsoft.Xna.Framework.Input.Keys
//   BUTTON <name> <value>   for Microsoft.Xna.Framework.Input.Buttons
//   STATE <name> <value>    for Microsoft.Xna.Framework.Input.ButtonState
//   KEYMAP <sdl keycode> <name>  the SDL3 keycode table of the SDL3 backend (private INTERNAL_keyMap, read by reflection)
// tools/gen-input-tables.py --dll-dump <file> compares these lines with the names and values generated from FNA's source.
// Reads no save, no profile and no game file; writes only to stdout.
//
// Usage: <host> InputTablesProbe.exe <path to FNA.dll>
using System;
using System.Reflection;

namespace Terraria.PortDiag
{
    public static class InputTablesProbeProgram
    {
        public static int Main(string[] args)
        {
            if (args.Length != 1)
            {
                Console.Error.WriteLine("usage: InputTablesProbe.exe <FNA.dll>");
                return 2;
            }
            Assembly fna = Assembly.LoadFrom(args[0]);
            Dump(fna, "KEY", "Microsoft.Xna.Framework.Input.Keys");
            Dump(fna, "BUTTON", "Microsoft.Xna.Framework.Input.Buttons");
            Dump(fna, "STATE", "Microsoft.Xna.Framework.Input.ButtonState");
            DumpKeyMap(fna);
            return 0;
        }

        private static void DumpKeyMap(Assembly fna)
        {
            Type plat = null;
            foreach (Type t in fna.GetTypes())
            {
                if (t.Name == "SDL3_FNAPlatform")
                {
                    plat = t;
                    break;
                }
            }
            if (plat == null)
            {
                throw new InvalidOperationException("SDL3_FNAPlatform not found in the assembly");
            }
            FieldInfo field = plat.GetField("INTERNAL_keyMap", BindingFlags.NonPublic | BindingFlags.Static);
            if (field == null)
            {
                throw new InvalidOperationException("INTERNAL_keyMap not found");
            }
            System.Collections.IDictionary map = (System.Collections.IDictionary)field.GetValue(null);
            foreach (System.Collections.DictionaryEntry entry in map)
            {
                Console.WriteLine("KEYMAP " + Convert.ToInt64(entry.Key).ToString() + " " + entry.Value.ToString());
            }
        }

        private static void Dump(Assembly fna, string tag, string typeName)
        {
            Type t = fna.GetType(typeName, true);
            if (!t.IsEnum)
            {
                throw new InvalidOperationException(typeName + " is not an enum");
            }
            foreach (string name in Enum.GetNames(t))
            {
                object value = Enum.Parse(t, name);
                Console.WriteLine(tag + " " + name + " " + Convert.ToInt64(value).ToString());
            }
        }
    }
}
