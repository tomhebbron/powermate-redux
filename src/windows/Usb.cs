using System;
using System.Text;
using System.Runtime.InteropServices;
using Microsoft.Win32.SafeHandles;

partial class Hid
{
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool DeviceIoControl(SafeFileHandle h, uint ioctl, byte[] input, int size,
                                       [Out] byte[] output, int capacity, out int returned, IntPtr overlapped);

    static int Query(SafeFileHandle hub, uint ioctl, byte[] data)
    {
        int bytes;
        return DeviceIoControl(hub, ioctl, data, data.Length, data, data.Length, out bytes, IntPtr.Zero) ? bytes
                                                                                                         : 0;
    }

    static string ReadString(SafeFileHandle h, int port, byte index)
    {
        if (index == 0)
            return "(none)";
        byte[] data = new byte[267];
        data[0] = (byte)port;
        data[4] = 128;
        data[5] = 6;
        data[6] = index;
        data[7] = 3;
        data[8] = 9;
        data[9] = 4;
        data[10] = 255;
        int n = Query(h, 0x220410, data);
        return n >= 14 && data[12] >= 2 && data[12] <= n - 12
                   ? Encoding.Unicode.GetString(data, 14, data[12] - 2)
                   : "(unavailable)";
    }

    public static string UsbLayout()
    {
        var hubs = new Guid("f18a0e88-c30c-11d0-8815-00a0c906bed8");
        int inspected = 0;
        foreach (string path in Paths(hubs))
        {
            using (var h = CreateFile(path, 0x40000000, 3, IntPtr.Zero, 3, 0, IntPtr.Zero))
            {
                if (h.IsInvalid)
                    continue;
                byte[] node = new byte[512];
                if (Query(h, 0x220408, node) < 7)
                    continue;
                inspected++;
                for (int port = 1; port <= node[6]; port++)
                {
                    byte[] info = new byte[1024];
                    info[0] = (byte)port;
                    if (Query(h, 0x220448, info) < 23 || BitConverter.ToUInt16(info, 12) != 0x077d ||
                        BitConverter.ToUInt16(info, 14) != 0x0410)
                        continue;
                    var result = new StringBuilder();
                    result.AppendFormat("USB release {0:X4}   Configurations {1}   Active {2}\r\n",
                                        BitConverter.ToUInt16(info, 16), info[21], info[22]);
                    for (int index = 0; index < info[21]; index++)
                    {
                        byte[] data = new byte[4108];
                        data[0] = (byte)port;
                        data[4] = 128;
                        data[5] = 6;
                        data[6] = (byte)index;
                        data[7] = 2;
                        data[11] = 16;
                        int n = Query(h, 0x220410, data);
                        if (n < 21)
                        {
                            result.AppendLine("Configuration unavailable");
                            continue;
                        }
                        result.AppendLine("Configuration: " + ReadString(h, port, data[18]));
                        for (int i = 12; i + 2 <= n && data[i] >= 2 && i + data[i] <= n; i += data[i])
                        {
                            if (data[i + 1] == 4 && data[i] >= 9)
                                result.AppendFormat(
                                    "Interface {0}   Alt {1}   Class/Sub/Protocol {2:X2}/{3:X2}/{4:X2}\r\n",
                                    data[i + 2], data[i + 3], data[i + 5], data[i + 6], data[i + 7]);
                            if (data[i + 1] == 4 && data[i] >= 9)
                                result.AppendLine("Interface: " + ReadString(h, port, data[i + 8]));
                            if (data[i + 1] == 5 && data[i] >= 7)
                                result.AppendFormat("Endpoint 0x{0:X2}  {1}   Max {2} bytes   Interval {3}\r\n",
                                                    data[i + 2], (data[i + 2] & 128) != 0 ? "IN" : "OUT",
                                                    BitConverter.ToUInt16(data, i + 4), data[i + 6]);
                        }
                        result.AppendLine(BitConverter.ToString(data, 12, n - 12));
                    }
                    return result.ToString();
                }
            }
        }
        return "PowerMate configuration unavailable. Hubs queried: " + inspected;
    }
}
