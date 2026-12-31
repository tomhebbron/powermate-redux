using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Windows.Forms;
using System.IO;
using System.Linq;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using Microsoft.Win32;

partial class Explorer
{
    [DllImport("user32.dll")]
    static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")]
    static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
    const string DefaultName = "All other apps";
    const string RunKey = @"Software\Microsoft\Windows\CurrentVersion\Run";
    const string RunName = "PowerMate Desktop";
    readonly Dictionary<string, string[]> profiles =
        new Dictionary<string, string[]>(StringComparer.OrdinalIgnoreCase);
    readonly Timer update = new Timer { Interval = 250 };
    readonly OutputMeter meter = new OutputMeter();
    readonly Button[] nav = new Button[3];
    Panel home, editor;
    TabControl tools;
    ComboBox profile, mode;
    Label activeName, homeMessage, level, ringTitle, profileNote, friendly;
    Label[] descriptions = new Label[6];
    Button removeProfile;
    CheckBox startup, pulse;
    Button pauseActions;
    Panel dial;
    bool filling, muted, manual;
    int percent = -1, view = -1;
    string editorName = DefaultName, active = DefaultName;
    string lastLight = "";
    string Preferences
    {
        get {
            return Path.Combine(folder, "desktop.txt");
        }
    }
    string[] ReadMap()
    {
        return Enumerable.Range(0, 6).Select(i => actions[i].SelectedIndex + "|" + keys[i].Text).ToArray();
    }
    static int Code(string entry)
    {
        return int.Parse(entry.Split('|')[0]);
    }
    static string KeyName(string entry)
    {
        return entry.Substring(entry.IndexOf('|') + 1);
    }
    string ProfileFor(string app)
    {
        return profiles.ContainsKey(app) ? app : DefaultName;
    }
    string Foreground()
    {
        uint id;
        GetWindowThreadProcessId(GetForegroundWindow(), out id);
        try
        {
            using (var p = System.Diagnostics.Process.GetProcessById((int)id)) return p.ProcessName + ".exe";
        }
        catch
        {
            return "";
        }
    }
    string Binding(int gesture)
    {
        if (profile == null)
            return actions[gesture].SelectedIndex + "|" + keys[gesture].Text;
        return profiles[simulate == null ? ProfileFor(Foreground()) : DefaultName][gesture];
    }
    void UpdateMap()
    {
        if (filling || profile == null)
            return;
        profiles[editorName] = ReadMap();
        SaveDesktop();
    }
    void EditProfile(string name)
    {
        filling = true;
        editorName = name;
        removeProfile.Enabled = name != DefaultName;
        removeProfile.BackColor = removeProfile.Enabled ? blue : Color.FromArgb(225, 233, 240);
        profile.Items.Clear();
        profile.Items.Add(DefaultName);
        foreach (string app in profiles.Keys.Where(x => x != DefaultName).OrderBy(x => x))
            profile.Items.Add(app);
        profile.SelectedItem = name;
        string[] map = profiles[name];
        for (int i = 0; i < 6; i++)
        {
            actions[i].SelectedIndex = Code(map[i]);
            keys[i].Text = KeyName(map[i]);
        }
        profileNote.Text = name == DefaultName
                               ? "Used whenever the active app has no profile. Changes save automatically."
                               : "Applies while " + name + " is in front. Changes save automatically.";
        filling = false;
    }
    void AddProfile(string name)
    {
        if (string.IsNullOrWhiteSpace(name))
            return;
        if (!profiles.ContainsKey(name))
            profiles[name] = (string[])profiles[DefaultName].Clone();
        EditProfile(profiles.Keys.First(n => String.Equals(n, name, StringComparison.OrdinalIgnoreCase)));
        SaveDesktop();
    }
    void ChooseApp()
    {
        var menu = new ContextMenuStrip();
        var names = new SortedSet<string>(StringComparer.OrdinalIgnoreCase);
        foreach (var p in System.Diagnostics.Process.GetProcesses())
            using (p)
            {
                try
                {
                    if (p.MainWindowHandle != IntPtr.Zero && p.MainWindowHandle != Handle)
                        names.Add(p.ProcessName + ".exe");
                }
                catch
                {
                }
            }
        foreach (string item in names)
        {
            string name = item;
            menu.Items.Add(name, null, delegate { AddProfile(name); });
        }
        if (names.Count > 0)
            menu.Items.Add(new ToolStripSeparator());
        menu.Items.Add("Browse for an application…", null, delegate {
            using (var d = new OpenFileDialog {
                Filter = "Windows applications|*.exe", Title = "Choose an app for this profile"
            }) if (d.ShowDialog(this) == DialogResult.OK) AddProfile(Path.GetFileName(d.FileName));
        });
        menu.Closed += delegate
        {
            BeginInvoke(new Action(menu.Dispose));
        };
        menu.Show(editor, new Point(376, 50));
    }
    void SaveDesktop()
    {
        if (filling || profile == null || Environment.GetCommandLineArgs().Contains("--test"))
            return;
        try
        {
            var lines = new List<string> { mode.SelectedIndex + "\t" + pulse.Checked + "\t" + enable.Checked +
                                           "\t" + invert.Checked + "\t" + axis.SelectedIndex };
            foreach (var pair in profiles)
                lines.Add(pair.Key + "\t" + String.Join("\t", pair.Value));
            File.WriteAllLines(Preferences + ".tmp", lines);
            if (File.Exists(Preferences))
                File.Replace(Preferences + ".tmp", Preferences, null);
            else
                File.Move(Preferences + ".tmp", Preferences);
        }
        catch (Exception ex)
        {
            notice.Text = "Could not save settings. " + ex.Message;
        }
    }
    void LoadDesktop()
    {
        profiles[DefaultName] = ReadMap();
        if (!File.Exists(Preferences))
            return;
        try
        {
            string[] lines = File.ReadAllLines(Preferences);
            var options = lines[0].Split('\t');
            mode.SelectedIndex = int.Parse(options[0]);
            pulse.Checked = bool.Parse(options[1]);
            enable.Checked = bool.Parse(options[2]);
            invert.Checked = bool.Parse(options[3]);
            axis.SelectedIndex = int.Parse(options[4]);
            foreach (string line in lines.Skip(1))
            {
                var fields = line.Split('\t');
                if (fields.Length != 7 || fields[0].Length == 0)
                    continue;
                var map = fields.Skip(1).ToArray();
                if (map.All(x => x.Contains("|") && Code(x) >= 0 && Code(x) < choices.Length))
                    profiles[fields[0]] = map;
            }
        }
        catch
        {
            enable.Checked = false;
            notice.Text = "Settings could not be read. Control is paused.";
        }
    }
    void ShowView(int index)
    {
        if (view == 2 && index != 2 && mode.SelectedIndex != 3)
        {
            CancelPattern();
            lastLight = "";
        }
        view = index;
        status.Visible = index == 2;
        friendly.Visible = index != 2;
        tools.Visible = index == 2;
        home.Visible = index == 0;
        editor.Visible = index == 1;
        for (int i = 0; i < nav.Length; i++)
        {
            nav[i].BackColor = i == index ? blue : BackColor;
            nav[i].ForeColor = i == index ? Color.White : navy;
        }
        if (index == 2)
        {
            manual = true;
            tools.SelectedIndex = 0;
            RefreshLog();
        }
        else
            manual = false;
        UpdateHome();
    }
    static int Brightness(int value)
    {
        return Core.pm_brightness(value);
    }
    Label sentLevel;
    // Persisted indices 0 through 3 also exist in earlier desktop builds.
    static int RingValue(int selection, int volume, bool muted, bool breathe)
    {
        switch (selection)
        {
        case 0:
            return muted ? (breathe ? 255 : 0) : Brightness(volume);
        case 1:
            return 128;
        case 2:
            return 0;
        case 4:
            return 255;
        default:
            return -1;
        }
    }
    void SyncRing()
    {
        if (manual || direct == null || !direct.IsK || mode.SelectedIndex == 3)
            return;
        if (mode.SelectedIndex == 0 && percent < 0)
            return;
        bool breathe = pulse.Checked && muted && mode.SelectedIndex == 0;
        int value = RingValue(mode.SelectedIndex, percent, muted, breathe);
        if (value < 0)
            return;
        string next = value + "|" + breathe;
        if (next == lastLight)
            return;
        lastLight = next;
        SendLighting(delegate {
            if (!breathe)
                direct.Set(3, 0);
            direct.Set(1, value);
            if (breathe)
            {
                direct.Set(4, Hid.Direct.Rate(0));
                direct.Set(3, 1);
            }
        });
    }
    void UpdateHome()
    {
        int v;
        bool m;
        meter.Read(out v, out m);
        if (v != percent || m != muted || level.Text == "")
        {
            percent = v;
            muted = m;
            level.Text = v < 0 ? "—" : v + "%";
            ringTitle.Text = v < 0 ? "No audio output" : m ? "Muted" : "System volume";
            dial.Invalidate();
        }
        friendly.Text = direct != null          ? "Connected    •    Griffin PowerMate"
                        : target != IntPtr.Zero ? "Connected    •    Mouse mode"
                                                : "Looking for your PowerMate…";
        active = ProfileFor(Foreground());
        activeName.Text = active == DefaultName ? "Default controls" : active;
        string[] map = profiles[active];
        for (int i = 0; i < 6; i++)
        {
            int code = Code(map[i]);
            descriptions[i].Text =
                code == 9 ? (KeyName(map[i]) == "" ? "Choose keys" : KeyName(map[i])) : choices[code];
            descriptions[i].ForeColor = code == 0 ? Color.SlateGray : blue;
        }
        homeMessage.Text = direct == null                      ? "Connect the PowerMate for ring lighting."
                           : !direct.IsK                       ? "Ring lighting requires libusbK."
                           : mode.SelectedIndex == 3           ? "Toolbox controls the ring."
                           : ledStatus.Text.Contains("failed") ? ledStatus.Text
                                                               : "Changes save automatically.";
        SyncRing();
        sentLevel.Text = direct == null || direct.LastBrightness < 0
                             ? ""
                             : "Last brightness sent    " + direct.LastBrightness + " / 255";
    }
    void StartupChanged()
    {
        if (filling)
            return;
        try
        {
            using (var key = Registry.CurrentUser.CreateSubKey(RunKey))
            {
                if (startup.Checked)
                    key.SetValue(RunName, "\"" + Application.ExecutablePath + "\" --tray");
                else
                    key.DeleteValue(RunName, false);
            }
        }
        catch (Exception e)
        {
            filling = true;
            startup.Checked = !startup.Checked;
            filling = false;
            notice.Text = e.Message;
        }
    }
    void PaintDial(object sender, PaintEventArgs e)
    {
        var g = e.Graphics;
        g.SmoothingMode = SmoothingMode.AntiAlias;
        using (var track = new Pen(Color.FromArgb(57, 77, 99), 12)) using (
            var arc = new Pen(muted ? Color.FromArgb(255, 181, 104) : Color.FromArgb(86, 216, 246), 12))
        {
            track.StartCap = track.EndCap = arc.StartCap = arc.EndCap = LineCap.Round;
            g.DrawArc(track, 70, 25, 202, 202, 135, 270);
            if (percent > 0)
                g.DrawArc(arc, 70, 25, 202, 202, 135, 270 * percent / 100f);
        }
    }
    void InitDesktop(TabControl tabs, Panel config)
    {
        filling = true;
        tools = tabs;
        editor = config;
        tools.SelectedIndexChanged += delegate
        {
            if (tools.SelectedIndex == 0)
                RefreshLog();
        };
        friendly = TextAt(this, "Connecting…", 24, 54, 510, 10);
        friendly.ForeColor = Color.FromArgb(15, 105, 116);
        home = new Panel { Left = 20, Top = 90, Width = 880, Height = 516, BackColor = Color.White };
        Controls.Add(home);
        for (int i = 0; i < 3; i++)
        {
            int n = i;
            nav[i] = Btn(this, new[] { "Home", "Profiles", "Toolbox" }[i], 550 + i * 118, 22, 110,
                         () => ShowView(n));
        }
        dial = new Panel { Left = 0, Top = 0, Width = 342, Height = 516, BackColor = navy };
        home.Controls.Add(dial);
        dial.Paint += PaintDial;
        level = TextAt(dial, "", 85, 83, 172, 33);
        level.BackColor = Color.Transparent;
        level.Height = 67;
        level.ForeColor = Color.White;
        level.TextAlign = ContentAlignment.MiddleCenter;
        ringTitle = TextAt(dial, "", 90, 149, 162, 11);
        ringTitle.BackColor = Color.Transparent;
        ringTitle.TextAlign = ContentAlignment.MiddleCenter;
        ringTitle.ForeColor = Color.LightCyan;
        TextAt(dial, "Ring light", 28, 253, 260, 12).ForeColor = Color.White;
        mode = Pick(dial,
                    new[] { "Follow volume", "Steady • half brightness", "Off", "Use Toolbox settings",
                            "Steady • full brightness" },
                    28, 290, 286, 0);
        pulse = new CheckBox { Text = "Pulse when muted", Left = 28,     Top = 337, Width = 288,
                               ForeColor = Color.White,   Checked = true };
        dial.Controls.Add(pulse);
        sentLevel = TextAt(dial, "", 28, 378, 292, 10);
        sentLevel.ForeColor = Color.LightCyan;
        Btn(dial, "Test lights in Toolbox", 28, 421, 285, delegate {
            ShowView(2);
            tools.SelectedIndex = 1;
        });
        activeName = TextAt(home, "Default controls", 380, 27, 455, 17);
        TextAt(home, "The dial follows the app in front.", 381, 70, 465, 10);
        for (int j = 0; j < 6; j++)
        {
            TextAt(home, gestures[j], 382, 109 + j * 29, 236, 11);
            descriptions[j] = TextAt(home, "", 620, 109 + j * 29, 245, 11);
            descriptions[j].AutoEllipsis = true;
        }
        Btn(home, "Edit controls", 382, 292, 190, delegate {
            EditProfile(active);
            ShowView(1);
        });
        pauseActions = Btn(home, "Pause dial", 586, 292, 230, delegate { enable.Checked = !enable.Checked; });
        startup =
            new CheckBox { Text = "Start in the tray when I sign in", Left = 382, Top = 366, Width = 435 };
        home.Controls.Add(startup);
        try
        {
            using (var key = Registry.CurrentUser.OpenSubKey(RunKey)) startup.Checked =
                key != null && key.GetValue(RunName) != null;
        }
        catch (System.Security.SecurityException)
        {
            startup.Enabled = false;
            startup.Text = "Startup unavailable in this session";
        }
        startup.CheckedChanged += delegate
        {
            StartupChanged();
        };
        homeMessage = TextAt(home, "", 382, 422, 460, 10);
        homeMessage.Height = 72;
        profile = Pick(editor, new[] { DefaultName }, 20, 18, 345, 0);
        Btn(editor, "Add app", 378, 16, 135, ChooseApp);
        removeProfile = Btn(editor, "Remove", 525, 16, 110, delegate {
            if (editorName == DefaultName)
                return;
            if (MessageBox.Show(this, "Use default controls for " + editorName + "?", "Remove profile",
                                MessageBoxButtons.YesNo) == DialogResult.Yes)
            {
                profiles.Remove(editorName);
                EditProfile(DefaultName);
                SaveDesktop();
            }
        });
        profileNote = TextAt(editor, "", 20, 387, 833, 10);
        LoadDesktop();
        if (Environment.GetCommandLineArgs().Contains("--test"))
            enable.Checked = false;
        EditProfile(DefaultName);
        profile.SelectedIndexChanged += delegate
        {
            if (!filling && profile.SelectedItem != null)
                EditProfile(profile.Text);
        };
        foreach (var a in actions)
            a.SelectedIndexChanged += delegate
            {
                UpdateMap();
            };
        foreach (var k in keys)
            k.TextChanged += delegate
            {
                UpdateMap();
            };
        enable.CheckedChanged += delegate
        {
            SaveDesktop();
            State();
        };
        invert.CheckedChanged += delegate
        {
            SaveDesktop();
        };
        axis.SelectedIndexChanged += delegate
        {
            SaveDesktop();
        };
        mode.SelectedIndexChanged += delegate
        {
            CancelPattern();
            lastLight = "";
            pulse.Enabled = mode.SelectedIndex == 0;
            SaveDesktop();
            UpdateHome();
        };
        pulse.Enabled = mode.SelectedIndex == 0;
        pulse.CheckedChanged += delegate
        {
            SaveDesktop();
            UpdateHome();
        };
        update.Tick += delegate
        {
            UpdateHome();
        };
        Shown += delegate
        {
            ShowView(Environment.GetCommandLineArgs().Contains("--lighting") ? 2 : 0);
            if (view == 2)
                tools.SelectedIndex = 1;
            update.Start();
            if (Environment.GetCommandLineArgs().Contains("--tray"))
                WindowState = FormWindowState.Minimized;
        };
        FormClosed += delegate
        {
            update.Dispose();
            meter.Dispose();
        };
        State();
    }
}
