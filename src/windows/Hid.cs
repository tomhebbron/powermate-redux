using System;
using System.Runtime.InteropServices;
using System.Text;
using Microsoft.Win32.SafeHandles;
using System.ComponentModel;
partial class Hid
{
    [DllImport("hid.dll")]
    static extern void HidD_GetHidGuid(out Guid g);
    [DllImport("setupapi.dll", SetLastError = true)]
    static extern IntPtr SetupDiGetClassDevs(ref Guid g, string e, IntPtr w, int f);
    [DllImport("setupapi.dll")]
    static extern bool SetupDiEnumDeviceInterfaces(IntPtr s, IntPtr d, ref Guid g, int i, ref Interface x);
    [StructLayout(LayoutKind.Sequential)]
    struct Interface
    {
        public int size;
        public Guid id;
        public int flags;
        public IntPtr reserved;
    }
    [DllImport("setupapi.dll", CharSet = CharSet.Unicode)]
    static extern bool SetupDiGetDeviceInterfaceDetail(IntPtr s, ref Interface x, IntPtr p, int n, out int used,
                                                       IntPtr d);
    [DllImport("setupapi.dll")]
    static extern bool SetupDiDestroyDeviceInfoList(IntPtr s);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern SafeFileHandle CreateFile(string path, uint access, int share, IntPtr sa, int mode, int flags,
                                            IntPtr template);
    [DllImport("hid.dll")]
    static extern bool HidD_GetAttributes(SafeFileHandle h, ushort[] a);
    [DllImport("hid.dll")]
    static extern bool HidD_GetPreparsedData(SafeFileHandle h, out IntPtr p);
    [DllImport("hid.dll")]
    static extern bool HidD_FreePreparsedData(IntPtr p);
    [DllImport("hid.dll")]
    static extern int HidP_GetCaps(IntPtr p, ushort[] caps);
    [DllImport("hid.dll", CharSet = CharSet.Unicode)]
    static extern bool HidD_GetProductString(SafeFileHandle h, StringBuilder b, int n);
    [DllImport("hid.dll", CharSet = CharSet.Unicode)]
    static extern bool HidD_GetManufacturerString(SafeFileHandle h, StringBuilder b, int n);
    [DllImport("hid.dll", CharSet = CharSet.Unicode)]
    static extern bool HidD_GetSerialNumberString(SafeFileHandle h, StringBuilder b, int n);

    [DllImport("hid.dll")]
    static extern int HidP_GetValueCaps(int type, byte[] bytes, ref ushort count, IntPtr p);

    static string Find()
    {
        Guid g;
        HidD_GetHidGuid(out g);
        foreach (string path in Paths(g))
            if (path.ToLowerInvariant().Contains("vid_077d&pid_0410"))
                return path;
        throw new Exception("PowerMate USB not found");
    }
    static System.Collections.Generic.IEnumerable<string> Paths(Guid g)
    {
        IntPtr s = SetupDiGetClassDevs(ref g, null, IntPtr.Zero, 18), p = Marshal.AllocHGlobal(4096);
        try
        {
            Interface x = new Interface();
            x.size = Marshal.SizeOf(x);
            for (int i = 0; SetupDiEnumDeviceInterfaces(s, IntPtr.Zero, ref g, i, ref x); i++)
            {
                Marshal.WriteInt32(p, 8);
                int used;
                if (!SetupDiGetDeviceInterfaceDetail(s, ref x, p, 4096, out used, IntPtr.Zero))
                    continue;
                string path = Marshal.PtrToStringUni(IntPtr.Add(p, 4));
                yield return path;
            }
        }
        finally
        {
            Marshal.FreeHGlobal(p);
            SetupDiDestroyDeviceInfoList(s);
        }
    }
    public static SafeFileHandle Open(out string info, out int length)
    {
        string path = Find();
        uint access = 0xc0000000;
        SafeFileHandle h = CreateFile(path, access, 3, IntPtr.Zero, 3, 0x40000000, IntPtr.Zero);
        if (h.IsInvalid)
        {
            access = 0x80000000;
            h = CreateFile(path, access, 3, IntPtr.Zero, 3, 0x40000000, IntPtr.Zero);
        }
        if (h.IsInvalid)
        {
            access = 0;
            h = CreateFile(path, access, 3, IntPtr.Zero, 3, 0x40000000, IntPtr.Zero);
        }
        if (h.IsInvalid)
            throw new Win32Exception();
        try
        {
            ushort[] a = new ushort[6], c = new ushort[32];
            a[0] = 12;
            IntPtr p;
            if (!HidD_GetAttributes(h, a) || !HidD_GetPreparsedData(h, out p))
                throw new Exception("Cannot read HID identity");
            string axes = "";
            try
            {
                if (HidP_GetCaps(p, c) < 0)
                    throw new Exception("Cannot read report sizes");
                byte[] values = new byte[72 * 64];
                ushort count = 64;
                if (HidP_GetValueCaps(0, values, ref count, p) >= 0)
                    for (int i = 0; i < count; i++)
                    {
                        int j = i * 72;
                        axes += String.Format("  {0:X4}:{1:X4}–{2:X4}", BitConverter.ToUInt16(values, j),
                                              BitConverter.ToUInt16(values, j + 56),
                                              values[j + 12] == 0 ? BitConverter.ToUInt16(values, j + 56)
                                                                  : BitConverter.ToUInt16(values, j + 58));
                    }
            }
            finally
            {
                HidD_FreePreparsedData(p);
            }
            StringBuilder b = new StringBuilder(128);
            string product = HidD_GetProductString(h, b, 256) ? b.ToString() : "Unavailable";
            string maker = HidD_GetManufacturerString(h, b, 256) ? b.ToString() : "Unavailable";
            string serial = HidD_GetSerialNumberString(h, b, 256) ? b.ToString() : "Unavailable";
            length = access == 0 ? 0 : c[2];
            info = String.Format(
                "Product          {0}\r\nManufacturer     {1}\r\nSerial           {2}\r\nUSB ID           " +
                "{3:X4}:{4:X4}\r\nDevice release   {5:X2}.{6:X2}  (bcdDevice 0x{7:X4})\r\nUsage page / ID  " +
                "{8:X4} / {9:X4}\r\nHID bytes        Input {10}   Output {11}   Feature {12}\r\nAccess       " +
                "    {13}\r\nPath             {14}",
                product, maker, serial, a[2], a[3], a[4] >> 8, a[4] & 255, a[4], c[1], c[0], c[2], c[3], c[4],
                access == 0            ? "Metadata only"
                : access == 0x80000000 ? "Read"
                                       : "Read + write",
                path);
            info += "\r\nInput values   " + axes;
            return h;
        }
        catch
        {
            h.Dispose();
            throw;
        }
    }
}
