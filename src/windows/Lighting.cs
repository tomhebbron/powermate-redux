using System;
using System.Drawing;
using System.Windows.Forms;
using System.IO;
partial class Explorer
{
    Hid.Direct direct;
    Label ledStatus, header, hint;
    Button park;
    Panel lights;
    Timer retry = new Timer { Interval = 3000 };
    readonly Timer patternTimer = new Timer { Interval = 60 };
    readonly System.Diagnostics.Stopwatch phase = new System.Diagnostics.Stopwatch();
    NumericUpDown exact, leftLevel, rightLevel;
    CheckBox byTurn, awake, sleep;
    string pattern;
    int lastLevel = -1;
    NumericUpDown Level(int x, int y, int initial)
    {
        var input = new NumericUpDown { Left = x, Top = y, Width = 82, Maximum = 255, Value = initial };
        lights.Controls.Add(input);
        return input;
    }
    static int PatternValue(string name, long ms)
    {
        int value = Core.pm_pattern(Array.IndexOf(Core.Patterns, name), (ulong)ms);
        if (value < 0)
            throw new ArgumentException("Unknown pattern");
        return value;
    }
    void CancelPattern()
    {
        patternTimer.Stop();
        phase.Reset();
        pattern = null;
        lastLevel = -1;
        if (byTurn != null)
            byTurn.Checked = false;
    }
    void SendLighting(Action action)
    {
        if (direct == null)
            return;
        try
        {
            action();
        }
        catch (Exception e)
        {
            CancelPattern();
            ledStatus.Text = e.Message;
        }
    }
    void SetRing(int value, string source)
    {
        if (lastLevel == value)
            return;
        direct.Set(1, value);
        lastLevel = value;
        ledStatus.Text = source + "     /     Sent " + value + " of 255     /     " + direct.Backend +
                         (direct.IsK ? "" : "    •    WinUSB may override values");
    }
    void Steady(int value, string source)
    {
        CancelPattern();
        SendLighting(delegate {
            awake.Checked = false;
            direct.Set(3, 0);
            exact.Value = value;
            SetRing(value, source);
        });
    }
    void TurnLight(int delta)
    {
        if (byTurn == null || !byTurn.Checked || delta == 0)
            return;
        SendLighting(delegate {
            SetRing((int)(delta < 0 ? leftLevel : rightLevel).Value, delta < 0 ? "Left turn" : "Right turn");
        });
    }
    void InitLighting(TabControl tabs, TabPage page)
    {
        TextAt(page, "Ring lighting", 24, 14, 520, 16);
        Btn(page, "Reconnect", 704, 14, 140, Detect);
        ledStatus = TextAt(page, "Checking driver…", 25, 54, 820, 10);
        ledStatus.Height = 39;
        lights = new Panel { Left = 20, Top = 98, Width = 835, Height = 376, Enabled = false };
        page.Controls.Add(lights);
        TextAt(lights, "Brightness", 5, 5, 120, 11);
        var slider =
            new TrackBar { Left = 126, Top = 2, Width = 285, Maximum = 255, TickFrequency = 16, Value = 128 };
        lights.Controls.Add(slider);
        exact = Level(419, 3, 128);
        slider.ValueChanged += delegate
        {
            exact.Value = slider.Value;
        };
        exact.ValueChanged += delegate
        {
            slider.Value = (int)exact.Value;
        };
        Btn(lights, "Send", 515, 0, 92, delegate { Steady((int)exact.Value, "Steady"); });
        Btn(lights, "Full", 616, 0, 84, delegate { Steady(255, "Full"); });
        Btn(lights, "Stop / Off", 709, 0, 115, delegate {
            Steady(0, "Off");
            SendLighting(delegate {
                direct.Set(2, 0);
                sleep.Checked = false;
            });
        }).BackColor = navy;
        TextAt(lights, "Patterns", 5, 60, 120, 11);
        int x = 130;
        foreach (string name in Core.Patterns)
        {
            string selected = name;
            Btn(lights, name, x, 55, 163, delegate {
                CancelPattern();
                SendLighting(delegate {
                    awake.Checked = false;
                    direct.Set(3, 0);
                    pattern = selected;
                    phase.Restart();
                    SetRing(PatternValue(pattern, 0), pattern);
                    patternTimer.Start();
                });
            });
            x += 176;
        }
        patternTimer.Tick += delegate
        {
            if (pattern != null)
                SendLighting(delegate { SetRing(PatternValue(pattern, phase.ElapsedMilliseconds), pattern); });
        };
        TextAt(lights, "Turn left", 5, 122, 115, 11);
        leftLevel = Level(130, 120, 32);
        Btn(lights, "Send left", 222, 116, 112, delegate { Steady((int)leftLevel.Value, "Left preset"); });
        TextAt(lights, "Turn right", 354, 122, 110, 11);
        rightLevel = Level(458, 120, 255);
        Btn(lights, "Send right", 552, 116, 117, delegate { Steady((int)rightLevel.Value, "Right preset"); });
        byTurn = new CheckBox { Text = "Follow turns", Left = 683, Top = 119, Width = 150 };
        lights.Controls.Add(byTurn);
        byTurn.CheckedChanged += delegate
        {
            if (!byTurn.Checked)
                return;
            patternTimer.Stop();
            phase.Reset();
            pattern = null;
            lastLevel = -1;
            SendLighting(delegate {
                awake.Checked = false;
                direct.Set(3, 0);
                ledStatus.Text = "Turn the dial to send the left or right preset to the whole ring.";
            });
        };
        TextAt(lights,
               "Both LEDs share one brightness command. The left and right presets apply to the whole ring.", 5,
               163, 825, 10);
        TextAt(lights, "Hardware pulse", 5, 205, 235, 13);
        awake = new CheckBox { Text = "Pulse while awake", Left = 240, Top = 208, Width = 220 };
        sleep = new CheckBox { Text = "Pulse during USB suspend", Left = 475, Top = 208, Width = 338 };
        lights.Controls.Add(awake);
        lights.Controls.Add(sleep);
        TextAt(lights, "Speed", 5, 263, 85, 11);
        var speed = new NumericUpDown { Left = 95, Top = 260, Minimum = -255, Maximum = 255, Width = 92 };
        lights.Controls.Add(speed);
        var rateLabel = TextAt(lights, "Normal", 200, 263, 170, 10);
        speed.ValueChanged += delegate
        {
            rateLabel.Text = speed.Value == 0
                                 ? "Normal"
                                 : (speed.Value < 0 ? "Divide by " : "Multiply by ") + Math.Abs(speed.Value);
        };
        var table = Pick(lights, new[] { "Waveform 0", "Waveform 1", "Waveform 2" }, 366, 260, 205, 0);
        Btn(lights, "Apply hardware settings", 582, 256, 242, delegate {
            CancelPattern();
            SendLighting(delegate {
                direct.Set(2, sleep.Checked ? 1 : 0);
                direct.Set(1, (int)exact.Value);
                direct.Set(4, Hid.Direct.Rate((int)speed.Value), table.SelectedIndex);
                direct.Set(3, awake.Checked ? 1 : 0);
                ledStatus.Text = "Hardware settings sent. Check the ring visually.";
            });
        });
        TextAt(lights,
               "Software patterns repeat while Explorer runs. Stop / Off stops patterns and disables both " +
               "pulse modes.",
               5, 317, 829, 9);
        retry.Tick += delegate
        {
            if (direct == null && target == IntPtr.Zero)
                Detect();
        };
        Shown += delegate
        {
            retry.Start();
            if (Array.IndexOf(Environment.GetCommandLineArgs(), "--lighting") >= 0)
                tabs.SelectedTab = page;
        };
        FormClosing += delegate
        {
            retry.Stop();
            CloseUsb();
            patternTimer.Dispose();
        };
    }
    void CloseUsb()
    {
        lastLight = "";
        CancelPattern();
        var old = direct;
        direct = null;
        if (old != null)
            old.Dispose();
    }
    void Post(Hid.Direct device, Action action)
    {
        try
        {
            BeginInvoke(new Action(delegate {
                if (direct == device)
                    action();
            }));
        }
        catch (InvalidOperationException)
        {
        }
    }
    bool DetectDirect()
    {
        CloseUsb();
        lights.Enabled = false;
        axis.Enabled = true;
        park.Visible = hint.Visible = true;
        header.Text = "Windows RAWMOUSE   /   Time     X     Y     Wheel     Flags     Delta     Event     | " +
                      "    Payload (hex)";
        ledStatus.Text = "WinUSB or libusbK required. Reconnect after the driver change.";
        var active = Hid.Direct.Connect();
        if (active == null)
            return false;
        direct = active;
        park.Visible = hint.Visible = axis.Enabled = false;
        header.Text = active.Backend + ("  0x81   /   Time     Rotation     Y     Wheel     Flags     Delta  " +
                                        "   Event     |     USB bytes (hex)");
        details.Text = active.Info;
        status.Text = "Connected    •    Griffin PowerMate    /    " + active.Backend + "    /    " +
                      active.PacketSize + "-byte interrupt input";
        Trace(status.Text);
        lights.Enabled = true;
        ledStatus.Text = active.IsK
                             ? "libusbK connected. Choose a pattern or enter a brightness from 0 to 255."
                             : "WinUSB connected. Windows can override LED values. Verify changes on the ring.";
        active.Listen(b => Post(active, () => UsbPacket(b)), error => Post(active, delegate {
                                                                 CloseUsb();
                                                                 lights.Enabled = false;
                                                                 gestureState = new Core.State();
                                                                 Stats();
                                                                 status.Text = ledStatus.Text =
                                                                     "USB read error " + error + ". Retrying…";
                                                                 Trace(status.Text);
                                                             }));
        return true;
    }
    void UsbPacket(byte[] bytes)
    {
        if (bytes.Length < 3)
            return;
        var ev = Core.pm_usb(gestureState, bytes[0], bytes[1], invert.Checked ? 1 : 0,
                             (ulong)elapsed.ElapsedMilliseconds);
        Record(ev, ev.Delta * (invert.Checked ? -1 : 1), 0, 0, "USB " + BitConverter.ToString(bytes));
    }
}
