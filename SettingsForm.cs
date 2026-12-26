namespace QuestMirror;

public sealed class SettingsForm : Form
{
    private readonly ComboBox _quality = new();
    private readonly ComboBox _view = new();
    private readonly ComboBox _fps = new();
    private readonly ToggleSwitch _autoStart = new();

    public AppConfig Result { get; }

    public SettingsForm(AppConfig cfg)
    {
        Result = new AppConfig
        {
            LastIp = cfg.LastIp,
            Quality = cfg.Quality,
            ViewMode = cfg.ViewMode,
            Fps = cfg.Fps,
            AutoStart = cfg.AutoStart,
        };

        Text = "设置";
        ClientSize = new Size(480, 440);
        BackColor = Color.FromArgb(247, 249, 255);
        ForeColor = Ui.Text;
        Font = Ui.Font(9.5f);
        FormBorderStyle = FormBorderStyle.FixedDialog;
        MaximizeBox = false;
        MinimizeBox = false;
        StartPosition = FormStartPosition.CenterParent;
        ShowInTaskbar = false;
        DoubleBuffered = true;

        var card = new RoundedPanel
        {
            Location = new Point(20, 20),
            Size = new Size(440, 320),
            Radius = 16,
            FillColor = Color.White,
            BorderColor = Ui.Border,
        };
        Controls.Add(card);

        AddRow(card, "画质", _quality, 26, new[]
        {
            ("流畅 (8 Mbps)", "smooth"),
            ("均衡 (16 Mbps)", "balanced"),
            ("高清 (30 Mbps)", "high"),
        }, cfg.Quality);

        AddRow(card, "画面", _view, 82, new[]
        {
            ("单眼 16:9（推荐）", "eye169"),
            ("单眼 1:1", "eye11"),
            ("双眼", "both"),
        }, cfg.ViewMode);

        AddRow(card, "帧率", _fps, 138, new[]
        {
            ("30 FPS", "30"),
            ("60 FPS", "60"),
        }, cfg.Fps.ToString());

        var autoLabel = Ui.Label("开机自动启动", 10f);
        autoLabel.Location = new Point(28, 208);
        card.Controls.Add(autoLabel);

        _autoStart.Location = new Point(366, 202);
        _autoStart.Checked = cfg.AutoStart;
        card.Controls.Add(_autoStart);

        var note = new Label
        {
            Text = "画面裁剪会自动适配 Quest 3 / Quest 3S。\n如果画面卡顿，可以降低画质或帧率。",
            AutoSize = false,
            Width = 384,
            Height = 48,
            Location = new Point(28, 252),
            ForeColor = Ui.Muted,
            BackColor = Color.Transparent,
            Font = Ui.Font(8.5f),
        };
        card.Controls.Add(note);

        var save = Ui.FlatButton("保存", 100, 38, primary: true);
        save.Location = new Point(252, 372);
        save.Click += (_, _) =>
        {
            Result.Quality = ((ComboItem)_quality.SelectedItem!).Value;
            Result.ViewMode = ((ComboItem)_view.SelectedItem!).Value;
            Result.Fps = int.Parse(((ComboItem)_fps.SelectedItem!).Value);
            Result.AutoStart = _autoStart.Checked;
            DialogResult = DialogResult.OK;
            Close();
        };
        Controls.Add(save);

        var cancel = Ui.FlatButton("取消", 100, 38);
        cancel.Location = new Point(360, 372);
        cancel.Click += (_, _) =>
        {
            DialogResult = DialogResult.Cancel;
            Close();
        };
        Controls.Add(cancel);

        AcceptButton = save;
        CancelButton = cancel;
    }

    protected override void OnHandleCreated(EventArgs e)
    {
        base.OnHandleCreated(e);
        var light = 0;
        Native.DwmSetWindowAttribute(Handle, 20, ref light, sizeof(int));
    }

    private void AddRow(Control parent, string label, ComboBox combo, int y, (string Text, string Value)[] items, string selected)
    {
        var lbl = Ui.Label(label, 10f);
        lbl.Location = new Point(28, y + 8);
        parent.Controls.Add(lbl);

        combo.DropDownStyle = ComboBoxStyle.DropDownList;
        combo.FlatStyle = FlatStyle.Flat;
        combo.DrawMode = DrawMode.OwnerDrawFixed;
        combo.ItemHeight = 26;
        combo.BackColor = Color.White;
        combo.ForeColor = Ui.Text;
        combo.Font = Ui.Font(9.5f);
        combo.Location = new Point(120, y);
        combo.Width = 292;
        combo.Height = 34;

        var selectedIndex = 0;
        for (var i = 0; i < items.Length; i++)
        {
            combo.Items.Add(new ComboItem(items[i].Text, items[i].Value));
            if (items[i].Value == selected) selectedIndex = i;
        }
        combo.DisplayMember = nameof(ComboItem.Text);
        combo.ValueMember = nameof(ComboItem.Value);
        combo.SelectedIndex = selectedIndex;
        combo.DrawItem += (_, e) =>
        {
            var isSelected = (e.State & DrawItemState.Selected) != 0;
            using (var bg = new SolidBrush(isSelected ? Ui.AccentSoft : Color.White))
                e.Graphics.FillRectangle(bg, e.Bounds);
            if (e.Index >= 0)
            {
                var text = combo.Items[e.Index]?.ToString() ?? "";
                var rect = new Rectangle(e.Bounds.X + 8, e.Bounds.Y, e.Bounds.Width - 16, e.Bounds.Height);
                TextRenderer.DrawText(e.Graphics, text, combo.Font, rect, isSelected ? Ui.Accent : Ui.Text,
                    TextFormatFlags.VerticalCenter | TextFormatFlags.Left | TextFormatFlags.EndEllipsis);
            }
        };
        parent.Controls.Add(combo);
    }

    private sealed record ComboItem(string Text, string Value)
    {
        public override string ToString() => Text;
    }
}
