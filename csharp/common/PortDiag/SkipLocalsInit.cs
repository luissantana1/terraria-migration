namespace System.Runtime.CompilerServices;

/// Step 11d: the compiler leaves out the zeroing of a marked method's locals. Mono's framework has no such type; the compiler goes by the name.
[AttributeUsage(AttributeTargets.Method, Inherited = false)]
internal sealed class SkipLocalsInitAttribute : Attribute { }
