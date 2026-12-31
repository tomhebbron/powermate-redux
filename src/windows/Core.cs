using System;
using System.Runtime.InteropServices;

internal static class Core
{
    const string Library = "powermate_core.dll";
    [StructLayout(LayoutKind.Sequential)]
    internal struct State
    {
        public ulong StartMs;
        public int Pressed, Turned;
    }
    [StructLayout(LayoutKind.Sequential)]
    internal struct Event
    {
        public State Next;
        public int Delta, Flags, Kind, Action;
    }
    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    internal static extern uint pm_abi();
    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    internal static extern Event pm_input(State state, int flags, int delta, int reverse, ulong now);
    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    internal static extern Event pm_usb(State state, byte button, byte rotation, int reverse, ulong now);
    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    internal static extern int pm_pattern(int pattern, ulong ms);
    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    internal static extern int pm_brightness(int percent);
    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    internal static extern int pm_rate(int speed);
    [DllImport(Library, CallingConvention = CallingConvention.Cdecl)]
    internal static extern ulong pm_setup(int feature, int index, int table);
    internal static readonly string[] Kinds = { "Motion", "Down", "Turn", "Drag", "Up", "Click", "Hold" };
    internal static readonly string[] Patterns = { "Breathe", "Heartbeat", "Steps", "Blink" };
}
