using System.Drawing.Drawing2D;

namespace QuestMirror;

internal static class Ui
{
    public static readonly Color Bg = Color.FromArgb(244, 246, 253);
    public static readonly Color Bg2 = Color.FromArgb(235, 240, 252);
    public static readonly Color Panel = Color.White;
    public static readonly Color Panel2 = Color.FromArgb(246, 248, 253);
    public static readonly Color Border = Color.FromArgb(226, 231, 243);
    public static readonly Color Text = Color.FromArgb(27, 31, 51);
    public static readonly Color Muted = Color.FromArgb(122, 130, 153);
    public static readonly Color Accent = Color.FromArgb(79, 107, 255);
    public static readonly Color AccentHover = Color.FromArgb(59, 85, 230);
    public static readonly Color AccentSoft = Color.FromArgb(232, 238, 255);
    public static readonly Color Navy = Color.FromArgb(27, 31, 51);
    public static readonly Color NavyHover = Color.FromArgb(42, 48, 76);
    public static readonly Color Green = Color.FromArgb(34, 197, 94);
    public static readonly Color Orange = Color.FromArgb(245, 158, 11);
    public static readonly Color Red = Color.FromArgb(239, 68, 68);

    public static Font Font(float size, bool bold = false) =>
        new("Microsoft YaHei UI", size, bold ? FontStyle.Bold : FontStyle.Regular);

    public static GraphicsPath RoundRect(RectangleF r, float radius)
    {
        var path = new GraphicsPath();
        if (r.Width <= 0 || r.Height <= 0) return path;
        var d = Math.Min(radius * 2, Math.Min(r.Width, r.Height));
        if (d <= 0.5f)
        {
            path.AddRectangle(r);
            return path;
        }
        path.AddArc(r.X, r.Y, d, d, 180, 90);
        path.AddArc(r.Right - d, r.Y, d, d, 270, 90);
        path.AddArc(r.Right - d, r.Bottom - d, d, d, 0, 90);
        path.AddArc(r.X, r.Bottom - d, d, d, 90, 90);
        path.CloseFigure();
        return path;
    }

    public static Button FlatButton(string text, int width, int height, bool primary = false)
        => new PillButton(text, width, height, primary);

    public static Label Label(string text, float size = 9.5f, Color? color = null, bool bold = false)
    {
        return new Label
        {
            Text = text,
            AutoSize = true,
            Font = Font(size, bold),
            ForeColor = color ?? Text,
            BackColor = Color.Transparent,
        };
    }

    public static RoundedPanel Badge(string text, int size = 34)
    {
        var panel = new RoundedPanel
        {
            Size = new Size(size, size),
            Radius = 10,
            FillColor = AccentSoft,
            BorderWidth = 0,
        };
        panel.Controls.Add(new Label
        {
            Text = text,
            Dock = DockStyle.Fill,
            TextAlign = ContentAlignment.MiddleCenter,
            ForeColor = Accent,
            BackColor = Color.Transparent,
            Font = Font(12f, bold: true),
        });
        return panel;
    }

    public static RoundedPanel InputWrap(TextBox box, int width, int height)
    {
        var wrap = new RoundedPanel
        {
            Size = new Size(width, height),
            Radius = 10,
            FillColor = Panel2,
            BorderColor = Border,
            BorderWidth = 1,
            Cursor = Cursors.IBeam,
        };
        box.BorderStyle = BorderStyle.None;
        box.BackColor = Panel2;
        box.ForeColor = Text;
        wrap.Controls.Add(box);

        void Layout()
        {
            box.Width = Math.Max(10, wrap.Width - 24);
            box.Location = new Point(12, Math.Max(0, (wrap.Height - box.Height) / 2));
        }

        wrap.Resize += (_, _) => Layout();
        wrap.Click += (_, _) => box.Focus();
        box.Enter += (_, _) => { wrap.BorderColor = Accent; wrap.Invalidate(); };
        box.Leave += (_, _) => { wrap.BorderColor = Border; wrap.Invalidate(); };
        box.HandleCreated += (_, _) => Layout();
        Layout();
        return wrap;
    }
}

internal sealed class RoundedPanel : Panel
{
    public int Radius { get; set; } = 16;
    public Color FillColor { get; set; } = Color.White;
    public Color BorderColor { get; set; } = Ui.Border;
    public int BorderWidth { get; set; } = 1;

    public RoundedPanel()
    {
        SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint |
                 ControlStyles.OptimizedDoubleBuffer | ControlStyles.SupportsTransparentBackColor |
                 ControlStyles.ResizeRedraw, true);
        BackColor = Color.Transparent;
    }

    protected override void OnPaint(PaintEventArgs e)
    {
        var g = e.Graphics;
        g.SmoothingMode = SmoothingMode.AntiAlias;
        var rect = new RectangleF(0.5f, 0.5f, Width - 1f, Height - 1f);
        using var path = Ui.RoundRect(rect, Radius);
        using (var brush = new SolidBrush(FillColor)) g.FillPath(brush, path);
        if (BorderWidth > 0)
        {
            using var pen = new Pen(BorderColor, BorderWidth);
            g.DrawPath(pen, path);
        }
    }
}

internal sealed class PillButton : Button
{
    private readonly bool _primary;
    private bool _hover;
    private bool _down;

    public PillButton(string text, int width, int height, bool primary)
    {
        _primary = primary;
        Text = text;
        Width = width;
        Height = height;
        Font = Ui.Font(9.5f, primary);
        Cursor = Cursors.Hand;
        TabStop = false;
        FlatStyle = FlatStyle.Flat;
        FlatAppearance.BorderSize = 0;
        BackColor = Color.Transparent;
        ForeColor = primary ? Color.White : Ui.Text;
        SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint |
                 ControlStyles.OptimizedDoubleBuffer | ControlStyles.SupportsTransparentBackColor |
                 ControlStyles.ResizeRedraw, true);
    }

    protected override void OnMouseEnter(EventArgs e)
    {
        _hover = true;
        Invalidate();
        base.OnMouseEnter(e);
    }

    protected override void OnMouseLeave(EventArgs e)
    {
        _hover = false;
        _down = false;
        Invalidate();
        base.OnMouseLeave(e);
    }

    protected override void OnMouseDown(MouseEventArgs e)
    {
        _down = true;
        Invalidate();
        base.OnMouseDown(e);
    }

    protected override void OnMouseUp(MouseEventArgs e)
    {
        _down = false;
        Invalidate();
        base.OnMouseUp(e);
    }

    protected override void OnEnabledChanged(EventArgs e)
    {
        Invalidate();
        base.OnEnabledChanged(e);
    }

    protected override void OnPaint(PaintEventArgs e)
    {
        var g = e.Graphics;
        g.SmoothingMode = SmoothingMode.AntiAlias;
        var rect = new RectangleF(0.5f, 0.5f, Width - 1f, Height - 1f);
        using var path = Ui.RoundRect(rect, Math.Min(Height / 2f, 12f));

        Color fill;
        Color border;
        if (!Enabled)
        {
            fill = _primary ? Color.FromArgb(186, 192, 210) : Ui.Panel2;
            border = Ui.Border;
        }
        else if (_primary)
        {
            fill = _down ? Color.FromArgb(14, 17, 30) : _hover ? Ui.NavyHover : Ui.Navy;
            border = fill;
        }
        else
        {
            fill = _down ? Ui.AccentSoft : _hover ? Color.FromArgb(247, 249, 255) : Color.White;
            border = _hover ? Color.FromArgb(198, 208, 236) : Ui.Border;
        }

        using (var brush = new SolidBrush(fill)) g.FillPath(brush, path);
        using (var pen = new Pen(border, 1f)) g.DrawPath(pen, path);

        var textColor = !Enabled ? Ui.Muted : ForeColor;
        TextRenderer.DrawText(g, Text, Font, ClientRectangle, textColor,
            TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.EndEllipsis);
    }
}

internal sealed class MarqueeBar : Control
{
    private readonly System.Windows.Forms.Timer _timer = new() { Interval = 16 };
    private float _pos;

    public MarqueeBar()
    {
        SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint |
                 ControlStyles.OptimizedDoubleBuffer | ControlStyles.SupportsTransparentBackColor |
                 ControlStyles.ResizeRedraw, true);
        BackColor = Color.Transparent;
        Height = 6;
        _timer.Tick += (_, _) =>
        {
            _pos += 0.014f;
            if (_pos > 1f) _pos = 0f;
            Invalidate();
        };
    }

    protected override void OnVisibleChanged(EventArgs e)
    {
        base.OnVisibleChanged(e);
        if (Visible) _timer.Start();
        else _timer.Stop();
    }

    protected override void Dispose(bool disposing)
    {
        if (disposing) _timer.Dispose();
        base.Dispose(disposing);
    }

    protected override void OnPaint(PaintEventArgs e)
    {
        var g = e.Graphics;
        g.SmoothingMode = SmoothingMode.AntiAlias;
        using (var trackPath = Ui.RoundRect(new RectangleF(0, 0, Width, Height), Height / 2f))
        using (var trackBrush = new SolidBrush(Color.FromArgb(226, 232, 246)))
            g.FillPath(trackBrush, trackPath);

        var segW = Math.Max(70f, Width * 0.28f);
        var x = _pos * (Width + segW) - segW;
        var seg = new RectangleF(x, 0, segW, Height);
        var oldClip = g.Clip;
        g.SetClip(new RectangleF(0, 0, Width, Height));
        using (var segPath = Ui.RoundRect(seg, Height / 2f))
        using (var segBrush = new SolidBrush(Ui.Accent))
            g.FillPath(segBrush, segPath);
        g.Clip = oldClip;
    }
}

internal sealed class ToggleSwitch : Control
{
    private bool _checked;

    public event EventHandler? CheckedChanged;

    public bool Checked
    {
        get => _checked;
        set
        {
            if (_checked == value) return;
            _checked = value;
            Invalidate();
            CheckedChanged?.Invoke(this, EventArgs.Empty);
        }
    }

    public ToggleSwitch()
    {
        SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint |
                 ControlStyles.OptimizedDoubleBuffer | ControlStyles.SupportsTransparentBackColor |
                 ControlStyles.ResizeRedraw, true);
        BackColor = Color.Transparent;
        Size = new Size(46, 26);
        Cursor = Cursors.Hand;
    }

    protected override void OnClick(EventArgs e)
    {
        Checked = !Checked;
        base.OnClick(e);
    }

    protected override void OnPaint(PaintEventArgs e)
    {
        var g = e.Graphics;
        g.SmoothingMode = SmoothingMode.AntiAlias;
        var track = new RectangleF(0.5f, 0.5f, Width - 1f, Height - 1f);
        using (var path = Ui.RoundRect(track, Height / 2f))
        using (var brush = new SolidBrush(_checked ? Ui.Accent : Color.FromArgb(203, 210, 226)))
            g.FillPath(brush, path);
        var d = Height - 6f;
        var knob = new RectangleF(_checked ? Width - d - 3f : 3f, 3f, d, d);
        using (var brush = new SolidBrush(Color.White)) g.FillEllipse(brush, knob);
    }
}

internal sealed class LogoBadge : Control
{
    public LogoBadge()
    {
        SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint |
                 ControlStyles.OptimizedDoubleBuffer | ControlStyles.SupportsTransparentBackColor |
                 ControlStyles.ResizeRedraw, true);
        BackColor = Color.Transparent;
        Size = new Size(38, 38);
    }

    protected override void OnPaint(PaintEventArgs e)
    {
        var g = e.Graphics;
        g.SmoothingMode = SmoothingMode.AntiAlias;
        var rect = new RectangleF(0, 0, Width, Height);
        using (var path = Ui.RoundRect(rect, 11))
        using (var brush = new LinearGradientBrush(rect, Color.FromArgb(104, 134, 255), Color.FromArgb(79, 107, 255), 45f))
            g.FillPath(brush, path);

        using var pen = new Pen(Color.White, 2.2f) { LineJoin = LineJoin.Round };
        var screen = new RectangleF(Width * 0.25f, Height * 0.28f, Width * 0.50f, Height * 0.34f);
        using (var sp = Ui.RoundRect(screen, 3f)) g.DrawPath(pen, sp);
        g.DrawLine(pen, Width * 0.5f, Height * 0.62f, Width * 0.5f, Height * 0.74f);
        g.DrawLine(pen, Width * 0.36f, Height * 0.74f, Width * 0.64f, Height * 0.74f);
    }
}
