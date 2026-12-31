using System;
using System.Windows.Forms;
using System.Linq;
using System.IO;
using System.Collections.Generic;
using System.Runtime.InteropServices;

partial class Explorer
{

    static void Check(bool ok)
    {
        if (!ok)
            throw new Exception("Test failed");
    }
    public static void Test()
    {
        var sent = new List<List<Input>>();
        string folder = Path.Combine(Path.GetTempPath(), "PowerMateTest-" + Guid.NewGuid().ToString("N"));
        using (var app = new Explorer(folder, inputs => sent.Add(inputs.ToList())))
        {
            Check(Core.pm_abi() == 1 && Marshal.SizeOf(typeof(Core.State)) == 16 &&
                  Marshal.SizeOf(typeof(Core.Event)) == 32);
            app.enable.Checked = false;
            var tabs = app.Controls.OfType<TabControl>().Single();
            Check(tabs.TabPages.Count == 4 && tabs.TabPages[1].Text.Trim() == "Lighting" &&
                  app.lights.Parent == tabs.TabPages[1]);
            Check(app.lights.Controls.OfType<Button>().Any(bn => bn.Text == "Steps"));
            Console.WriteLine("PASS Lighting attached as second tab with Steps");
            byte[] b = new byte[48];
            b[36] = 1;
            app.Process(b);
            Check(sent.Count == 0);
            app.enable.Checked = true;
            app.Process(b);
            Check(sent[0][0].key == 175);
            b[36] = 0;
            b[28] = 1;
            app.Process(b);
            b[28] = 2;
            app.Process(b);
            Check(sent[1][0].key == 173);
            app.actions[4].SelectedIndex = 9;
            app.keys[4].Text = "K, Control";
            b[28] = 1;
            app.Process(b);
            b[28] = 0;
            b[36] = 1;
            app.Process(b);
            b[36] = 0;
            b[28] = 2;
            app.Process(b);
            Check(sent.Count == 3 && sent[2].Count == 4 && sent[2][1].key == 75);
            app.actions[3].SelectedIndex = 4;
            b[28] = 1;
            app.Process(b);
            System.Threading.Thread.Sleep(620);
            b[28] = 2;
            app.Process(b);
            Check(sent[3][0].key == 179);
            app.gestureState = new Core.State();
            app.UsbPacket(new byte[] { 0, 254, 0 });
            Check(sent[4][0].key == 174);
            app.UsbPacket(new byte[] { 1, 0, 0 });
            app.UsbPacket(new byte[] { 0, 0, 0 });
            Check(sent[5][0].key == 173);
            Check(Hid.Direct.Rate(0) == 1 && Hid.Direct.Rate(-3) == 768 && Hid.Direct.Rate(4) == 1026);
            var cmd = Hid.Direct.Command(4, 1026, 2);
            Check(cmd.Value == 516 && cmd.Index == 1026 && cmd.Type == 65 && cmd.Length == 0);
            Check(Marshal.SizeOf(typeof(Hid.Direct.Setup)) == 8);
            foreach (int value in new[] { 0, 1, 64, 128, 255 })
            {
                var brightness = Hid.Direct.Command(1, value, 0);
                Check(brightness.Value == 1 && brightness.Index == value && brightness.Request == 1);
            }
            foreach (int feature in new[] { 2, 3 })
                foreach (int state in new[] { 0, 1 })
                {
                    var toggle = Hid.Direct.Command(feature, state, 0);
                    Check(toggle.Value == feature && toggle.Index == state);
                }
            Check(Hid.Direct.Rate(255) == 0xff02 && Hid.Direct.Rate(-255) == 0xff00);
            bool rejected = false;
            try
            {
                Hid.Direct.Command(1, 256, 0);
            }
            catch (ArgumentOutOfRangeException)
            {
                rejected = true;
            }
            Check(rejected);
            Console.WriteLine("PASS USB rotation, press, release, LED encoding");
            Check(PatternValue("Breathe", 0) == 0 && PatternValue("Breathe", 2000) == 255);
            Check(PatternValue("Steps", 4000) == 255 && PatternValue("Steps", 4800) == 0);
            Check(PatternValue("Heartbeat", 500) == 160 && PatternValue("Blink", 1000) == 0);
            Check(app.leftLevel.Value == 32 && app.rightLevel.Value == 255 && !app.byTurn.Checked);
            Console.WriteLine("PASS lighting patterns and turn presets");
            app.AddProfile("sample.exe");
            app.actions[0].SelectedIndex = 7;
            Check(app.ProfileFor("SAMPLE.exe") == "SAMPLE.exe" && Code(app.profiles["sample.exe"][0]) == 7 &&
                  Code(app.profiles[DefaultName][0]) == 1);
            Check(app.ProfileFor("other.exe") == DefaultName && Brightness(0) == 0 && Brightness(100) == 255 &&
                  Brightness(50) == 128);
            Check(RingValue(0, 28, false, false) == 71 && RingValue(1, 28, false, false) == 128);
            Check(RingValue(4, 28, false, false) == 255 && RingValue(4, 0, true, false) == 255);
            Check(RingValue(3, 28, false, false) == -1);
            app.mode.SelectedIndex = 4;
            app.SaveDesktop();
            Check(File.Exists(app.Preferences));
            app.profiles.Remove("sample.exe");
            app.filling = true;
            app.LoadDesktop();
            app.filling = false;
            Check(Code(app.profiles["sample.exe"][0]) == 7 && app.mode.SelectedIndex == 4);
            Console.WriteLine("PASS saved app profile and lighting preference");
            app.ShowView(0);
            Check(app.view == 0 && !app.manual);
            app.ShowView(2);
            Check(app.manual);
            app.ShowView(1);
            Check(!app.manual);
            Console.WriteLine("PASS app profiles, volume mapping, Toolbox handoff");
            File.Delete(app.Preferences);
            Directory.Delete(folder);
            app.meter.Dispose();
            app.tray.Dispose();
            Console.WriteLine("PASS monitor, volume, click, held turn, custom chord, hold");
        }
    }
}
class Tests
{
    [STAThread]
    static void Main()
    {
        Explorer.Test();
    }
}
