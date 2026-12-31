using System;
using System.Runtime.InteropServices;

// WASAPI default console output. Keep polling read-only and follow endpoint changes.
sealed class OutputMeter : IDisposable
{
    [ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")]
    class Enumerator
    {
    }
    [ComImport, Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"),
     InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface Devices
    {
        void EnumEndpoints(int flow, int state, out IntPtr items);
        void GetDefaultAudioEndpoint(int flow, int role, out Endpoint endpoint);
    }
    [ComImport, Guid("D666063F-1587-4E43-81F1-B948E807363F"),
     InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface Endpoint
    {
        void Activate(ref Guid id, int context, IntPtr activation,
                      [MarshalAs(UnmanagedType.IUnknown)] out object iface);
        void OpenPropertyStore(int mode, out IntPtr store);
        void GetId([MarshalAs(UnmanagedType.LPWStr)] out string id);
    }
    [ComImport, Guid("5CDF2C82-841E-4546-9722-0CF74078229A"),
     InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface Volume
    {
        void Register(IntPtr callback);
        void Unregister(IntPtr callback);
        void ChannelCount(out uint count);
        void SetMaster(float db, IntPtr context);
        void SetScalar(float volume, IntPtr context);
        void Master(out float db);
        void GetScalar(out float volume);
        void SetChannel(uint i, float db, IntPtr context);
        void SetChannelScalar(uint i, float volume, IntPtr context);
        void GetChannel(uint i, out float db);
        void GetChannelScalar(uint i, out float volume);
        void SetMute(int muted, IntPtr context);
        void GetMute(out int muted);
    }
    Devices devices;
    Volume meter;
    string current;
    int refresh;
    public bool Read(out int percent, out bool mute)
    {
        percent = -1;
        mute = false;
        try
        {
            if (devices == null)
                devices = (Devices) new Enumerator();
            if (meter == null || ++refresh >= 8)
            {
                refresh = 0;
                Endpoint ep;
                devices.GetDefaultAudioEndpoint(0, 0, out ep);
                try
                {
                    string id;
                    ep.GetId(out id);
                    if (meter == null || current != id)
                    {
                        Guid guid = typeof(Volume).GUID;
                        object instance;
                        ep.Activate(ref guid, 23, IntPtr.Zero, out instance);
                        if (meter != null)
                            Marshal.ReleaseComObject(meter);
                        meter = (Volume)instance;
                        current = id;
                    }
                }
                finally
                {
                    Marshal.ReleaseComObject(ep);
                }
            }
            float scalar;
            int flag;
            meter.GetScalar(out scalar);
            meter.GetMute(out flag);
            percent = Math.Max(0, Math.Min(100, (int)Math.Round(scalar * 100)));
            mute = flag != 0;
            return true;
        }
        catch (COMException)
        {
            Dispose();
            return false;
        }
    }
    public void Dispose()
    {
        if (meter != null)
            Marshal.ReleaseComObject(meter);
        if (devices != null)
            Marshal.ReleaseComObject(devices);
        meter = null;
        devices = null;
    }
}
