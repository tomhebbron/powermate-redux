using System;
using System.Runtime.InteropServices;
using System.ComponentModel;
using System.Threading;
using Microsoft.Win32;
using Microsoft.Win32.SafeHandles;
using System.Collections.Generic;

partial class Hid
{
    public sealed class Direct : IDisposable
    {
        [StructLayout(LayoutKind.Sequential, Pack = 1)]
        internal struct Setup
        {
            public byte Type, Request;
            public ushort Value, Index, Length;
        }
        [DllImport("winusb.dll", SetLastError = true)]
        static extern bool WinUsb_Initialize(SafeFileHandle file, out IntPtr usb);
        [DllImport("winusb.dll")]
        static extern bool WinUsb_Free(IntPtr usb);
        [DllImport("winusb.dll", SetLastError = true)]
        static extern bool WinUsb_SetPipePolicy(IntPtr usb, byte pipe, uint policy, uint size, ref uint value);
        [DllImport("winusb.dll", SetLastError = true)]
        static extern bool WinUsb_ReadPipe(IntPtr usb, byte pipe, [Out] byte[] buf, uint size, out uint count,
                                           IntPtr ov);
        [DllImport("winusb.dll", SetLastError = true)]
        static extern bool WinUsb_ControlTransfer(IntPtr usb, Setup setup, IntPtr data, uint size,
                                                  out uint count, IntPtr ov);
        [DllImport("winusb.dll", SetLastError = true)]
        static extern bool WinUsb_GetDescriptor(IntPtr usb, byte type, byte index, ushort lang,
                                                [Out] byte[] data, uint size, out uint count);
        [DllImport("winusb.dll")]
        static extern bool WinUsb_AbortPipe(IntPtr usb, byte pipe);
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        [DllImport("libusbK.dll", SetLastError = true)]
        static extern bool UsbK_Initialize(SafeFileHandle file, out IntPtr usb);
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        [DllImport("libusbK.dll")]
        static extern bool UsbK_Free(IntPtr usb);
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        [DllImport("libusbK.dll", SetLastError = true)]
        static extern bool UsbK_SetPipePolicy(IntPtr usb, byte pipe, uint policy, uint size, ref uint value);
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        [DllImport("libusbK.dll", SetLastError = true)]
        static extern bool UsbK_ReadPipe(IntPtr usb, byte pipe, [Out] byte[] buf, uint size, out uint count,
                                         IntPtr ov);
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        [DllImport("libusbK.dll", SetLastError = true)]
        static extern bool UsbK_ControlTransfer(IntPtr usb, Setup setup, IntPtr data, uint size, out uint count,
                                                IntPtr ov);
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        [DllImport("libusbK.dll", SetLastError = true)]
        static extern bool UsbK_GetDescriptor(IntPtr usb, byte type, byte index, ushort lang, [Out] byte[] data,
                                              uint size, out uint count);
        [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
        [DllImport("libusbK.dll")]
        static extern bool UsbK_AbortPipe(IntPtr usb, byte pipe);
        bool ApiInitialize(SafeFileHandle file, out IntPtr usb)
        {
            return IsK ? UsbK_Initialize(file, out usb) : WinUsb_Initialize(file, out usb);
        }
        bool ApiFree(IntPtr usb)
        {
            return IsK ? UsbK_Free(usb) : WinUsb_Free(usb);
        }
        bool ApiSetPipePolicy(IntPtr usb, byte pipe, uint policy, uint size, ref uint value)
        {
            return IsK ? UsbK_SetPipePolicy(usb, pipe, policy, size, ref value)
                       : WinUsb_SetPipePolicy(usb, pipe, policy, size, ref value);
        }
        bool ApiReadPipe(IntPtr usb, byte pipe, [Out] byte[] buf, uint size, out uint count, IntPtr ov)
        {
            return IsK ? UsbK_ReadPipe(usb, pipe, buf, size, out count, ov)
                       : WinUsb_ReadPipe(usb, pipe, buf, size, out count, ov);
        }
        bool ApiControlTransfer(IntPtr usb, Setup setup, IntPtr data, uint size, out uint count, IntPtr ov)
        {
            return IsK ? UsbK_ControlTransfer(usb, setup, data, size, out count, ov)
                       : WinUsb_ControlTransfer(usb, setup, data, size, out count, ov);
        }
        bool ApiGetDescriptor(IntPtr usb, byte type, byte index, ushort lang, [Out] byte[] data, uint size,
                              out uint count)
        {
            return IsK ? UsbK_GetDescriptor(usb, type, index, lang, data, size, out count)
                       : WinUsb_GetDescriptor(usb, type, index, lang, data, size, out count);
        }
        bool ApiAbortPipe(IntPtr usb, byte pipe)
        {
            return IsK ? UsbK_AbortPipe(usb, pipe) : WinUsb_AbortPipe(usb, pipe);
        }
        IntPtr usb;
        SafeFileHandle file;
        Thread reader;
        volatile bool stopping;
        public bool IsK { get; private set; }
        public string Backend
        {
            get {
                return IsK ? "libusbK" : "WinUSB";
            }
        }
        public string Info;
        public int PacketSize;

        static IEnumerable<Tuple<Guid, bool, string>> Interfaces()
        {
            using (var root =
                       Registry.LocalMachine.OpenSubKey(@"SYSTEM\CurrentControlSet\Enum\USB\VID_077D&PID_0410"))
            {
                if (root == null)
                    yield break;
                foreach (string instance in root.GetSubKeyNames())
                {
                    using (var dev = root.OpenSubKey(instance))
                    {
                        if (dev == null)
                            continue;
                        string service = dev.GetValue("Service") as string;
                        bool k = String.Equals(service, "libusbK", StringComparison.OrdinalIgnoreCase);
                        if (!k && !String.Equals(service, "WinUSB", StringComparison.OrdinalIgnoreCase))
                            continue;
                        using (var parameters = dev.OpenSubKey("Device Parameters"))
                        {
                            if (parameters != null)
                            {
                                object val = parameters.GetValue("DeviceInterfaceGUIDs") ??
                                             parameters.GetValue("DeviceInterfaceGUID");
                                foreach (string s in val as string[] ?? new[] { val as string })
                                {
                                    Guid g;
                                    if (Guid.TryParse(s, out g))
                                        yield return Tuple.Create(g, k, instance);
                                }
                            }
                        }
                        yield return Tuple.Create(new Guid("a5dcbf10-6530-11d2-901f-00c04fb951ed"), k,
                                                  instance);
                    }
                }
            }
        }
        public static Direct Connect()
        {
            Exception last = null;
            foreach (var g in Interfaces())
                foreach (string path in Paths(g.Item1))
                {
                    if (!path.ToLowerInvariant().Contains("vid_077d&pid_0410#"))
                        continue;
                    if (path.IndexOf("#" + g.Item3 + "#", StringComparison.OrdinalIgnoreCase) < 0)
                        continue;
                    var d = new Direct { IsK = g.Item2 };
                    try
                    {
                        d.file = CreateFile(path, 0xc0000000, 3, IntPtr.Zero, 3, 0x40000000, IntPtr.Zero);
                        if (d.file.IsInvalid || !d.ApiInitialize(d.file, out d.usb))
                            throw new Win32Exception();
                        byte[] desc = new byte[18];
                        uint n;
                        if (!d.ApiGetDescriptor(d.usb, 1, 0, 0, desc, 18, out n))
                            throw new Win32Exception();
                        if (n != 18 || BitConverter.ToUInt16(desc, 8) != 0x077d ||
                            BitConverter.ToUInt16(desc, 10) != 0x0410)
                            throw new Exception("Unexpected USB identity");
                        byte[] cfg = new byte[512];
                        if (!d.ApiGetDescriptor(d.usb, 2, 0, 0, cfg, 512, out n))
                            throw new Win32Exception();
                        for (int i = 0; i + 2 <= n && cfg[i] >= 2 && i + cfg[i] <= n; i += cfg[i])
                            if (cfg[i] >= 7 && cfg[i + 1] == 5 && cfg[i + 2] == 129 && (cfg[i + 3] & 3) == 3)
                                d.PacketSize = BitConverter.ToUInt16(cfg, i + 4);
                        if (d.PacketSize < 3 || d.PacketSize > 64)
                            throw new Exception("Missing PowerMate interrupt endpoint");
                        uint timeout = 500;
                        if (!d.ApiSetPipePolicy(d.usb, 129, 3, 4, ref timeout))
                            throw new Win32Exception();
                        d.Info = String.Format(
                            "Griffin PowerMate   077D:0410\r\nDevice release   {0:X2}.{1:X2}  " +
                                "(0x{0:X2}{1:X2})\r\nDriver           {4}\r\nInput            0x81 " +
                                "interrupt, {2} bytes max\r\nLighting         Endpoint zero, " +
                                "vendor requests\r\nPath             {3}",
                            desc[13], desc[12], d.PacketSize, path, d.Backend);
                        return d;
                    }
                    catch (Exception e)
                    {
                        last = e;
                        d.Dispose();
                    }
                }
            if (last != null)
                throw last;
            return null;
        }
        public void Listen(Action<byte[]> packet, Action<int> failed)
        {
            reader = new Thread(delegate() {
                while (!stopping)
                {
                    var buf = new byte[PacketSize];
                    uint n;
                    int started = Environment.TickCount;
                    if (!ApiReadPipe(usb, 129, buf, (uint)buf.Length, out n, IntPtr.Zero))
                    {
                        int error = Marshal.GetLastWin32Error();
                        if (stopping)
                            break;
                        // libusbK may report a cancelled transfer when the idle pipe timeout expires.
                        if (error == 121 ||
                            (IsK && error == 995 && unchecked(Environment.TickCount - started) >= 450))
                            continue;
                        if (!stopping)
                            failed(error);
                        break;
                    }
                    if (n >= 3 && !stopping)
                    {
                        Array.Resize(ref buf, (int)n);
                        packet(buf);
                    }
                }
            });
            reader.IsBackground = true;
            reader.Start();
        }
        internal static Setup Command(int feature, int index, int table)
        {
            ulong packet = Core.pm_setup(feature, index, table);
            if (packet == 0)
                throw new ArgumentOutOfRangeException();
            return new Setup { Type = (byte)packet, Request = (byte)(packet >> 8),
                               Value = (ushort)(packet >> 16), Index = (ushort)(packet >> 32),
                               Length = (ushort)(packet >> 48) };
        }
        public static int Rate(int speed)
        {
            int encoded = Core.pm_rate(speed);
            if (encoded < 0)
                throw new ArgumentOutOfRangeException();
            return encoded;
        }
        public int LastBrightness = -1;
        public void Set(int feature, int value, int table = 0)
        {
            uint n;
            Setup s = Command(feature, value, table);
            if (!ApiControlTransfer(usb, s, IntPtr.Zero, 0, out n, IntPtr.Zero))
            {
                int error = Marshal.GetLastWin32Error();
                throw new Exception("LED command " + feature + " failed (" + error +
                                    "): " + new Win32Exception(error).Message);
            }
            if (feature == 1)
                LastBrightness = value;
        }
        public void Dispose()
        {
            stopping = true;
            if (reader != null)
            {
                ApiAbortPipe(usb, 129);
                reader.Join();
                reader = null;
            }
            if (usb != IntPtr.Zero)
            {
                ApiFree(usb);
                usb = IntPtr.Zero;
            }
            if (file != null)
                file.Dispose();
        }
    }
}
