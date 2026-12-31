using System;
using System.Drawing;
using System.Runtime.InteropServices;
using System.Windows.Forms;

// A nonactivating surface catches legacy clicks without changing keyboard focus.
// No global hook, clipping or input injection. Only matched knob events recenter X.
sealed class ParkingStrip : Form
{
    [DllImport("user32.dll")]
    static extern IntPtr WindowFromPoint(Point p);
    [DllImport("user32.dll")]
    static extern IntPtr SetCursor(IntPtr cursor);
    readonly Timer watch = new Timer { Interval = 40 };
    readonly Point anchor;
    string caption = "PowerMate parked";
    protected override bool ShowWithoutActivation
    {
        get {
            return true;
        }
    }
    protected override CreateParams CreateParams
    {
        get {
            var p = base.CreateParams;
            p.ExStyle |= 0x08000080;
            return p;
        }
    }
    public ParkingStrip(Point point)
    {
        anchor = point;
        FormBorderStyle = FormBorderStyle.None;
        ShowInTaskbar = false;
        TopMost = true;
        DoubleBuffered = true;
        BackColor = Color.FromArgb(20, 37, 56);
        var bounds = Screen.FromPoint(point).Bounds;
        Bounds = new Rectangle(bounds.Left, Math.Max(bounds.Top, Math.Min(point.Y - 29, bounds.Bottom - 58)),
                               bounds.Width, 58);
        watch.Tick += delegate
        {
            if (!Inside() && Control.MouseButtons == MouseButtons.None)
                Close();
        };
        Shown += delegate
        {
            watch.Start();
        };
        FormClosed += delegate
        {
            watch.Dispose();
        };
    }
    bool Inside()
    {
        Point p = Cursor.Position;
        return Bounds.Contains(p) && WindowFromPoint(p) == Handle;
    }
    public void UpdateKnob(long position, bool pressed, int dx, int dy)
    {
        if (!Visible || !Inside())
            return;
        Point p = Cursor.Position;
        if (dx != 0 && dy == 0 && p.Y == anchor.Y && p.X != anchor.X)
            Cursor.Position = anchor;
        caption = "PowerMate   /   " + position + (pressed ? "   •   Pressed" : "   •   Parked");
        Invalidate();
    }
    protected override void OnPaint(PaintEventArgs e)
    {
        TextRenderer.DrawText(e.Graphics, caption + "      |      Move mouse up or down to exit",
                              SystemFonts.MessageBoxFont, ClientRectangle, Color.White,
                              TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter);
    }
    protected override void WndProc(ref Message m)
    {
        if (m.Msg == 0x21)
        {
            m.Result = (IntPtr)4;
            return;
        } // MA_NOACTIVATEANDEAT
        if (m.Msg == 0x20)
        {
            SetCursor(IntPtr.Zero);
            m.Result = (IntPtr)1;
            return;
        }
        base.WndProc(ref m);
    }
}
