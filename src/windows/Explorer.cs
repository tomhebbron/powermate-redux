using System;
using System.Linq;
using System.IO;
using System.Text;
using System.Drawing;
using System.Windows.Forms;
using System.Runtime.InteropServices;
using System.Collections.Generic;
partial class Explorer : Form
{
    [StructLayout(LayoutKind.Sequential)]
    struct Device
    {
        public ushort page, usage;
        public uint flags;
        public IntPtr window;
    }
    [DllImport("user32.dll", SetLastError = true)]
    static extern bool RegisterRawInputDevices(Device[] devices, uint n, int size);
    [DllImport("user32.dll")]
    static extern uint GetRawInputData(IntPtr h, uint cmd, byte[] data, ref uint n, uint header);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    static extern uint GetRawInputDeviceInfo(IntPtr h, uint cmd, StringBuilder s, ref uint n);
    [DllImport("user32.dll")]
    static extern uint GetRawInputDeviceList([Out] IntPtr[] list, ref uint n, uint size);
    [DllImport("user32.dll")]
    static extern uint SendInput(uint n, Input[] inputs, int size);
    [StructLayout(LayoutKind.Explicit, Size = 40)]
    struct Input
    {
        [FieldOffset(0)]
        public int type;
        [FieldOffset(8)]
        public ushort key;
        [FieldOffset(16)]
        public int wheel;
        [FieldOffset(12)]
        public int flags;
        [FieldOffset(20)]
        public int mouseFlags;
    }
    static string PathOf(IntPtr handle)
    {
        uint n = 1024;
        var b = new StringBuilder(1024);
        return GetRawInputDeviceInfo(handle, 0x20000007, b, ref n) == uint.MaxValue ? "" : b.ToString();
    }
    static bool Match(IntPtr h)
    {
        return PathOf(h).ToLowerInvariant().Contains("vid_077d&pid_0410");
    }
    IntPtr target;
    ParkingStrip strip;
    [DllImport("user32.dll")]
    static extern bool RegisterHotKey(IntPtr window, int id, uint modifiers, uint key);
    [DllImport("user32.dll")]
    static extern bool UnregisterHotKey(IntPtr window, int id);
    bool hotkey;
    void ToggleStrip()
    {
        if (strip != null)
        {
            strip.Close();
            return;
        }
        if (target == IntPtr.Zero || !ready || Control.MouseButtons != MouseButtons.None)
            return;
        strip = new ParkingStrip(Cursor.Position);
        strip.FormClosed += delegate
        {
            Trace("Parking ended");
            strip = null;
        };
        strip.Show();
        Trace("Parking active");
    }
    string folder = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),
                                 "PowerMateExplorer");
    string Config
    {
        get {
            return Path.Combine(folder, "settings.txt");
        }
    }
    Label status, position, button, events, notice;
    TextBox details, log;
    CheckBox enable, invert;
    ComboBox axis;
    ComboBox[] actions = new ComboBox[6];
    TextBox[] keys = new TextBox[6];
    string[] gestures = { "Clockwise",     "Counterclockwise",  "Press",
                          "Hold (600 ms)", "Press + clockwise", "Press + counterclockwise" };
    string[] choices = { "None",           "Volume up",  "Volume down", "Mute",        "Play / pause",
                         "Previous track", "Next track", "Scroll up",   "Scroll down", "Custom shortcut" };
    int[] codes = { 0, 175, 174, 173, 179, 177, 176 };
    Core.State gestureState;
    readonly System.Diagnostics.Stopwatch elapsed = System.Diagnostics.Stopwatch.StartNew();
    bool down
    {
        get {
            return gestureState.Pressed != 0;
        }
    }
    bool paused, ready;
    long total, count;
    readonly Action<Input[]> simulate;
    List<string> rows = new List<string>();
    NotifyIcon tray;
    Color navy = Color.FromArgb(20, 37, 56), blue = Color.FromArgb(15, 96, 184);
    Label TextAt(Control p, string t, int x, int y, int w, int sz)
    {
        var l = new Label { Text = t,
                            Left = x,
                            Top = y,
                            Width = w,
                            Height = sz * 2 + 9,
                            Font = new Font("Segoe UI", sz, sz >= 13 ? FontStyle.Bold : FontStyle.Regular),
                            ForeColor = navy };
        p.Controls.Add(l);
        return l;
    }
    Button Btn(Control p, string t, int x, int y, int w, Action a)
    {
        var b = new Button { Text = t,         Left = x,
                             Top = y,          Width = w,
                             Height = 33,      FlatStyle = FlatStyle.Flat,
                             BackColor = blue, ForeColor = Color.White };
        b.FlatAppearance.BorderSize = 0;
        b.Click += delegate
        {
            a();
        };
        p.Controls.Add(b);
        return b;
    }
    ComboBox Pick(Control p, string[] options, int x, int y, int w, int index)
    {
        var b = new ComboBox { Left = x, Top = y, Width = w, DropDownStyle = ComboBoxStyle.DropDownList };
        b.Items.AddRange(options);
        b.SelectedIndex = index;
        p.Controls.Add(b);
        return b;
    }
    TextBox Box(Control p, int y, int height)
    {
        var b = new TextBox { Left = 20,
                              Top = y,
                              Width = 832,
                              Height = height,
                              Multiline = true,
                              ReadOnly = true,
                              WordWrap = false,
                              ScrollBars = ScrollBars.Both,
                              Font = new Font("Consolas", 10),
                              BackColor = navy,
                              ForeColor = Color.LightCyan,
                              BorderStyle = BorderStyle.FixedSingle };
        p.Controls.Add(b);
        return b;
    }
    public Explorer() : this(null, null)
    {
    }
    Explorer(string isolatedFolder, Action<Input[]> simulate)
    {
        this.simulate = simulate;
        if (isolatedFolder != null)
            folder = isolatedFolder;
        Directory.CreateDirectory(folder);
        Font = new Font("Segoe UI", 10);
        Text = "PowerMate Redux";
        ClientSize = new Size(920, 650);
        FormBorderStyle = FormBorderStyle.FixedSingle;
        MaximizeBox = false;
        StartPosition = FormStartPosition.CenterScreen;
        BackColor = Color.FromArgb(240, 245, 250);
        TextAt(this, "PowerMate", 22, 12, 420, 19);
        status = TextAt(this, "Detecting device…", 24, 54, 850, 10);
        var tabs = new TabControl { Left = 20, Top = 90, Width = 880, Height = 516 };
        Controls.Add(tabs);
        var monitor = new TabPage(" Live monitor ");
        var config = new Panel { Left = 20,      Top = 90, Width = 880, Height = 516, BackColor = Color.White,
                                 Visible = false };
        Controls.Add(config);
        var fw = new TabPage(" Device & firmware ");
        var lighting = new TabPage(" Lighting ");
        foreach (var p in new[] { monitor, lighting, fw })
        {
            p.BackColor = Color.White;
            tabs.TabPages.Add(p);
        }
        position = TextAt(monitor, "Position   0", 20, 15, 300, 15);
        button = TextAt(monitor, "Released", 330, 15, 240, 15);
        events = TextAt(monitor, "0 events", 610, 15, 240, 15);
        header = TextAt(monitor,
                        "Windows RAWMOUSE    /    Time           X        Y      Wheel     Flags     Delta   " +
                        "  Event     |     Payload (hex)",
                        20, 61, 850, 10);
        log = Box(monitor, 94, 312);
        Button pause = null;
        pause = Btn(monitor, "Pause view", 20, 424, 135, delegate {
            paused = !paused;
            pause.Text = paused ? "Resume" : "Pause view";
            RefreshLog();
        });
        Btn(monitor, "Clear & zero", 165, 424, 135, delegate {
            rows.Clear();
            total = count = 0;
            log.Clear();
            Stats();
        });
        Btn(monitor, "Export TSV", 310, 424, 135, Export);
        park = Btn(monitor, "Park pointer", 455, 424, 140, ToggleStrip);
        hint = TextAt(monitor, "Move vertically to exit", 610, 430, 250, 9);
        Shown += delegate
        {
            hotkey = RegisterHotKey(Handle, 77, 0x4003, 0x78);
            if (hotkey)
                hint.Text = "Ctrl+Alt+F9  /  Move vertically to exit";
        };
        FormClosed += delegate
        {
            if (strip != null)
                strip.Close();
            if (hotkey)
                UnregisterHotKey(Handle, 77);
        };
        details = Box(fw, 18, 235);
        TextAt(fw, "What the firmware exposes", 20, 271, 760, 14);
        var note = TextAt(
            fw,
            "bcdDevice is the USB release number. It may track firmware builds, but it cannot identify the " +
            "installed code by itself. The report sizes above include the Windows report ID byte.\r\n\r\nHID " +
            "mode reports Windows mouse events. Direct USB mode reads USB packets directly and can send " +
            "lighting requests from the Lighting tab. Neither mode writes firmware.",
            20, 315, 825, 10);
        note.Height = 114;
        var usb = new TabPage(" USB layout ") { BackColor = Color.White };
        tabs.TabPages.Add(usb);
        var layout = Box(usb, 20, 232);
        TextAt(usb, "Check for a different operating mode", 20, 271, 810, 14);
        var help = TextAt(usb,
                          "Read the active USB configuration and all advertised interfaces. Compare after " +
                          "reconnecting. Class 03/01/02 means HID boot mouse. A single IN endpoint carries " +
                          "input to Windows. Vendor control requests use endpoint zero separately.",
                          20, 322, 820, 10);
        help.Height = 100;
        Btn(usb, "Read USB layout", 20, 423, 180, delegate {
            try
            {
                layout.Text = Hid.UsbLayout();
            }
            catch (Exception ex)
            {
                layout.Text = ex.Message;
            }
        });
        Btn(usb, "Copy layout", 212, 423, 155, delegate {
            if (layout.TextLength > 0)
                Clipboard.SetText(layout.Text);
        });
        layout.Text = "Select Read USB layout to query the connected PowerMate.";
        Btn(fw, "Read again", 20, 436, 130, Detect);
        Btn(fw, "Copy details", 160, 436, 135, delegate { Clipboard.SetText(details.Text); });
        InitLighting(tabs, lighting);
        enable =
            new CheckBox { Text = "Enable dial actions", Checked = true, Left = 20, Top = 448, Width = 218 };
        config.Controls.Add(enable);
        axis = Pick(fw, new[] { "Auto axis", "X axis", "Y axis", "Wheel" }, 642, 438, 185, 0);
        invert = new CheckBox { Text = "Reverse direction", Left = 277, Top = 448, Width = 190 };
        config.Controls.Add(invert);
        TextAt(config, "Gesture", 20, 65, 200, 10);
        TextAt(config, "Action", 270, 65, 210, 10);
        TextAt(config, "Press a key combination", 550, 65, 300, 10);
        for (int i = 0; i < 6; i++)
        {
            int j = i, y = 98 + i * 47;
            TextAt(config, gestures[i], 20, y, 245, 10);
            actions[i] = Pick(config, choices, 270, y, 245, i < 3 ? i + 1 : 0);
            keys[i] = new TextBox { Left = 550, Top = y, Width = 280, ReadOnly = true, Enabled = false };
            config.Controls.Add(keys[i]);
            actions[i].SelectedIndexChanged += delegate
            {
                keys[j].Enabled = actions[j].SelectedIndex == 9;
            };
            keys[i].KeyDown += delegate(object o, KeyEventArgs e)
            {
                e.SuppressKeyPress = true;
                if (e.KeyCode == Keys.ControlKey || e.KeyCode == Keys.ShiftKey || e.KeyCode == Keys.Menu)
                    return;
                keys[j].Text = e.KeyData.ToString();
            };
        }

        Btn(config, "Done", 690, 442, 151, delegate { ShowView(0); });
        notice = TextAt(this, "", 24, 614, 865, 10);
        if (File.Exists(Config))
            try
            {
                string[] a = File.ReadAllLines(Config);
                axis.SelectedIndex = int.Parse(a[0]);
                invert.Checked = bool.Parse(a[1]);
                for (int i = 0; i < 6; i++)
                {
                    actions[i].SelectedIndex = int.Parse(a[2 + i * 2]);
                    keys[i].Text = a[3 + i * 2];
                }
                enable.Checked = bool.Parse(a[14]);
            }
            catch
            {
                enable.Checked = false;
            }
        if (Environment.GetCommandLineArgs().Contains("--test"))
            enable.Checked = false;

        Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath);
        tray = new NotifyIcon { Icon = Icon, Text = Text, Visible = true };
        tray.DoubleClick += delegate
        {
            Show();
            WindowState = FormWindowState.Normal;
            Activate();
        };
        tray.ContextMenu = new ContextMenu(new[] { new MenuItem("Open", delegate {
                                                       Show();
                                                       WindowState = FormWindowState.Normal;
                                                       Activate();
                                                   }), new MenuItem("Pause / resume dial", delegate {
                                                       enable.Checked = !enable.Checked;
                                                   }), new MenuItem("Exit", delegate { Close(); }) });
        Resize += delegate
        {
            if (WindowState == FormWindowState.Minimized)
                Hide();
        };
        FormClosed += delegate
        {
            tray.Dispose();
        };
        Shown += delegate
        {
            ready = RegisterRawInputDevices(
                new[] { new Device { page = 1, usage = 2, flags = 0x2100, window = Handle } }, 1, 16);
            Detect();
        };
        InitDesktop(tabs, config);
    }
    void State()
    {
        if (pauseActions != null)
            pauseActions.Text = enable.Checked ? "Pause dial" : "Resume dial";
        notice.Text =
            (enable.Checked ? "Dial actions on" : "Dial actions paused") +
            "     •     Minimize to keep running in the tray. Double-click the tray icon to reopen.";
    }
    void Trace(string line)
    {
        if (Environment.GetCommandLineArgs().Contains("--test"))
            try
            {
                File.AppendAllText(Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "test.log"),
                                   line + "\r\n");
            }
            catch
            {
            }
    }
    void Detect()
    {
        if (strip != null)
            strip.Close();
        target = IntPtr.Zero;
        gestureState = new Core.State();
        Stats();
        try
        {
            if (DetectDirect())
                return;
            string info;
            int n;
            using (Hid.Open(out info, out n)) details.Text = info;
            uint num = 0;
            GetRawInputDeviceList(null, ref num, 16);
            var list = new IntPtr[num * 2];
            uint found = GetRawInputDeviceList(list, ref num, 16);
            if (found != uint.MaxValue)
                for (int i = 0; i < found; i++)
                    if (list[2 * i + 1].ToInt32() == 0 && Match(list[2 * i]))
                    {
                        target = list[2 * i];
                        break;
                    }
            status.Text =
                !ready ? "Raw Input registration failed"
                : target == IntPtr.Zero
                    ? "HID detected • no matching Raw Input mouse"
                    : "Connected    •    Griffin PowerMate    /    077D : 0410    /    Windows Raw Input";
        }
        catch (Exception e)
        {
            status.Text = details.Text = e.Message;
        }
        Trace(status.Text);
    }
    void Stats()
    {
        position.Text = "Position   " + total;
        button.Text = down ? "Pressed" : "Released";
        events.Text = count + " events";
    }
    void RefreshLog()
    {
        if (!paused)
        {
            log.Lines = rows.ToArray();
            log.SelectionStart = log.TextLength;
            log.ScrollToCaret();
        }
    }
    void Export()
    {
        using (var d = new SaveFileDialog { Filter = "Tab-separated events|*.tsv",
                                            FileName = "PowerMate-events.tsv" }) if (d.ShowDialog() ==
                                                                                     DialogResult.OK)
        try
        {
            File.WriteAllLines(
                d.FileName, new[] { "Time\tX\tY\tWheel\tFlags\tDelta\tEvent\tSource and bytes" }.Concat(rows));
        }
        catch (Exception e)
        {
            notice.Text = e.Message;
        }
    }
    protected override void WndProc(ref Message m)
    {
        if (m.Msg == 0x312 && m.WParam.ToInt32() == 77)
        {
            ToggleStrip();
            return;
        }
        if (m.Msg == 254 && direct == null && ready && (m.LParam == target || Match(m.LParam)))
            BeginInvoke(new Action(Detect));
        if (m.Msg == 255 && ready && target != IntPtr.Zero)
        {
            uint n = 48;
            byte[] b = new byte[48];
            if (GetRawInputData(m.LParam, 0x10000003, b, ref n, 24) == 48 &&
                BitConverter.ToInt64(b, 8) == target.ToInt64())
                Process(b);
        }
        base.WndProc(ref m);
    }
    void Process(byte[] b)
    {
        int f = BitConverter.ToUInt16(b, 28), x = BitConverter.ToInt32(b, 36), y = BitConverter.ToInt32(b, 40),
            w = (f & 3072) != 0 ? BitConverter.ToInt16(b, 30) : 0;
        int d = axis.SelectedIndex == 1   ? x
                : axis.SelectedIndex == 2 ? y
                : axis.SelectedIndex == 3 ? w / 120
                : x != 0                  ? x
                : y != 0                  ? y
                                          : w / 120;
        Record(Core.pm_input(gestureState, f, d, invert.Checked ? 1 : 0, (ulong)elapsed.ElapsedMilliseconds), x,
               y, w, "HID " + BitConverter.ToString(b, 24, 24).Replace("-", ""));
    }
    void Record(Core.Event ev, int x, int y, int w, string payload)
    {
        gestureState = ev.Next;
        int d = ev.Delta, f = ev.Flags;
        string kind = Core.Kinds[ev.Kind];
        total += d;
        TurnLight(d);
        if (ev.Action >= 0)
            Run(ev.Action);
        count++;
        Stats();
        if (strip != null)
            strip.UpdateKnob(total, down, x, y);
        string line = String.Format("{0:HH:mm:ss.fff}\t{1}\t{2}\t{3}\t{4:X4}\t{5}\t{6}\t{7}", DateTime.Now, x,
                                    y, w, f, d, kind, payload);
        if (count <= 100 || (strip != null && count <= 500))
            Trace((strip != null ? "Parked " : "") + line);
        rows.Add(line);
        if (rows.Count > 2000)
            rows.RemoveAt(0);
        if (!paused && tools.SelectedIndex == 0 && view == 2)
        {
            if (log.TextLength > 220000)
                RefreshLog();
            else
                log.AppendText(line + "\r\n");
        }
    }
    void Run(int gesture)
    {
        if (!enable.Checked || Array.Exists(keys, k => k.Focused))
            return;
        string binding = Binding(gesture);
        int a = Code(binding);
        if (a == 0)
            return;
        var list = new List<Input>();
        if (a == 7 || a == 8)
            list.Add(new Input { mouseFlags = 2048, wheel = a == 7 ? 120 : -120 });
        else
        {
            Keys k;
            if (a == 9)
            {
                if (!Enum.TryParse(KeyName(binding), out k) || k == Keys.None)
                    return;
            }
            else
                k = (Keys)codes[a];
            var seq = new List<int>();
            if ((k & Keys.Control) != 0)
                seq.Add(17);
            if ((k & Keys.Alt) != 0)
                seq.Add(18);
            if ((k & Keys.Shift) != 0)
                seq.Add(16);
            seq.Add((int)(k & Keys.KeyCode));
            foreach (int code in seq)
                list.Add(new Input { type = 1, key = (ushort)code });
            seq.Reverse();
            foreach (int code in seq)
                list.Add(new Input { type = 1, key = (ushort)code, flags = 2 });
        }
        if (simulate != null)
        {
            simulate(list.ToArray());
            return;
        }
        if (SendInput((uint)list.Count, list.ToArray(), 40) != list.Count)
            notice.Text = "Windows blocked the shortcut.";
    }
    [STAThread]
    static void Main()
    {
        try
        {
            if (Core.pm_abi() != 1)
                throw new InvalidOperationException("Incorrect core version.");
        }
        catch (Exception e)
        {
            MessageBox.Show("Keep PowerMate.exe and powermate_core.dll together. Extract both files from the " +
                            "same build.\n" +
                                e.Message,
                            "PowerMate Redux");
            return;
        }
        bool first;
        using (var gate = new System.Threading.Mutex(true, @"Local\GriffinPowerMateDesktop", out first))
        {
            if (!first)
            {
                MessageBox.Show("PowerMate is already running. Double-click its tray icon to reopen it.");
                return;
            }
            Application.EnableVisualStyles();
            Application.Run(new Explorer());
        }
    }
}
