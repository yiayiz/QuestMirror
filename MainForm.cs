using System.Diagnostics;

namespace QuestMirror;

public sealed class MainForm : Form
{
    private readonly AppConfig _cfg;
    private readonly ScrcpyLauncher _launcher = new();
    private readonly System.Windows.Forms.Timer _watchTimer = new() { Interval = 2000 };
    private readonly System.Windows.Forms.Timer _resizeTimer = new() { Interval = 500 };

    private CancellationTokenSource? _searchCts;
    private DiscoveryResult? _current;
    private volatile bool _mirroring;
    private bool _fullscreen;
    private FormBorderStyle _prevBorder;
    private FormWindowState _prevState;
    private Rectangle _prevBounds;
    private string _lastPairingEndpoint = "";
    private bool _pairingBusy;
    private bool _usbBusy;
    private bool _watchBusy;

    private Panel _topBarWrap = null!;
    private RoundedPanel _topBar = null!;
    private RoundedPanel _statusPill = null!;
    private Label _statusDot = null!;
    private Label _statusLabel = null!;
    private Button _btnRescan = null!;
    private Button _btnFullscreen = null!;
    private Button _btnSettings = null!;

    private Panel _videoWrap = null!;
    private RoundedPanel _videoPanel = null!;
    private Label _videoHint = null!;

    private Panel _onboarding = null!;
    private Panel _onboardInner = null!;
    private Label _lblHeadline = null!;
    private Label _lblSub = null!;
    private MarqueeBar _progress = null!;
    private Label _lblSearch = null!;
    private RoundedPanel _card1 = null!;
    private RoundedPanel _card2 = null!;
    private TextBox _pairCode = null!;
    private TextBox _pairAddr = null!;
    private Button _btnPair = null!;
    private Label _lblPairHint = null!;
    private Label _lblUsbHint = null!;
    private Label _lblLog = null!;

    public MainForm()
    {
        _cfg = AppConfig.Load();

        Text = "Quest 3 投屏";
        ClientSize = new Size(1180, 830);
        MinimumSize = new Size(960, 700);
        StartPosition = FormStartPosition.CenterScreen;
        BackColor = Ui.Bg;
        ForeColor = Ui.Text;
        Font = Ui.Font(9.5f);
        KeyPreview = true;
        DoubleBuffered = true;
        SetStyle(ControlStyles.OptimizedDoubleBuffer | ControlStyles.AllPaintingInWmPaint | ControlStyles.ResizeRedraw, true);

        BuildTopBar();
        BuildVideo();
        BuildOnboarding();

        Controls.Add(_videoWrap);
        Controls.Add(_onboarding);
        Controls.Add(_topBarWrap);

        KeyDown += (_, e) =>
        {
            if (e.KeyCode == Keys.F11) ToggleFullscreen();
            else if (e.KeyCode == Keys.Escape && _fullscreen) ToggleFullscreen();
        };

        FormClosing += (_, _) =>
        {
            _searchCts?.Cancel();
            _watchTimer.Stop();
            _resizeTimer.Stop();
            _mirroring = false;
            _launcher.Stop();
        };
    }

    protected override void OnHandleCreated(EventArgs e)
    {
        base.OnHandleCreated(e);
        var light = 0;
        Native.DwmSetWindowAttribute(Handle, 20, ref light, sizeof(int));
    }

    protected override void OnPaintBackground(PaintEventArgs e)
    {
        if (ClientRectangle.Width <= 0 || ClientRectangle.Height <= 0) return;
        using var brush = new System.Drawing.Drawing2D.LinearGradientBrush(
            ClientRectangle, Color.FromArgb(247, 249, 255), Ui.Bg2, 90f);
        e.Graphics.FillRectangle(brush, ClientRectangle);
    }

    protected override async void OnLoad(EventArgs e)
    {
        base.OnLoad(e);
        _launcher.Log += Log;
        _launcher.Exited += OnScrcpyExited;
        _watchTimer.Tick += async (_, _) => await WatchTickAsync();
        _resizeTimer.Tick += (_, _) => { if (_mirroring) _launcher.ResizeToHost(); };
        await StartSearchAsync();
    }

    private void BuildTopBar()
    {
        _topBarWrap = new Panel
        {
            Dock = DockStyle.Top,
            Height = 86,
            BackColor = Color.Transparent,
            Padding = new Padding(16, 14, 16, 0),
        };
        _topBar = new RoundedPanel
        {
            Dock = DockStyle.Fill,
            Radius = 16,
            FillColor = Color.White,
            BorderColor = Ui.Border,
        };
        _topBarWrap.Controls.Add(_topBar);

        var logo = new LogoBadge { Location = new Point(18, 16) };
        _topBar.Controls.Add(logo);

        var title = Ui.Label("Quest 3 投屏", 13.5f, Ui.Text, bold: true);
        title.Location = new Point(66, 10);
        _topBar.Controls.Add(title);

        _statusPill = new RoundedPanel
        {
            Radius = 11,
            FillColor = Color.FromArgb(241, 245, 249),
            BorderWidth = 0,
            Height = 26,
            Width = 140,
            Location = new Point(66, 36),
        };
        _statusDot = Ui.Label("●", 8.5f, Ui.Muted);
        _statusDot.Location = new Point(10, 5);
        _statusPill.Controls.Add(_statusDot);
        _statusLabel = Ui.Label("正在查找设备…", 8.5f, Ui.Muted);
        _statusLabel.Location = new Point(24, 4);
        _statusPill.Controls.Add(_statusLabel);
        _topBar.Controls.Add(_statusPill);

        var right = new FlowLayoutPanel
        {
            Dock = DockStyle.Right,
            FlowDirection = FlowDirection.RightToLeft,
            WrapContents = false,
            AutoSize = true,
            BackColor = Color.Transparent,
            Padding = new Padding(0, 14, 14, 0),
        };

        _btnSettings = Ui.FlatButton("设置", 76, 34);
        _btnSettings.Margin = new Padding(8, 0, 0, 0);
        _btnSettings.Click += (_, _) => OpenSettings();

        _btnFullscreen = Ui.FlatButton("全屏", 76, 34);
        _btnFullscreen.Margin = new Padding(8, 0, 0, 0);
        _btnFullscreen.Click += (_, _) => ToggleFullscreen();

        _btnRescan = Ui.FlatButton("重新扫描", 96, 34, primary: true);
        _btnRescan.Margin = new Padding(8, 0, 0, 0);
        _btnRescan.Click += async (_, _) => await StartSearchAsync();

        right.Controls.Add(_btnSettings);
        right.Controls.Add(_btnFullscreen);
        right.Controls.Add(_btnRescan);
        _topBar.Controls.Add(right);
    }

    private void BuildVideo()
    {
        _videoWrap = new Panel
        {
            Dock = DockStyle.Fill,
            BackColor = Color.Transparent,
            Padding = new Padding(16, 12, 16, 16),
            Visible = false,
        };
        _videoPanel = new RoundedPanel
        {
            Dock = DockStyle.Fill,
            Radius = 16,
            FillColor = Color.Black,
            BorderColor = Color.FromArgb(30, 36, 58),
            BorderWidth = 1,
        };
        _videoHint = new Label
        {
            Text = "正在连接画面…",
            Dock = DockStyle.Fill,
            TextAlign = ContentAlignment.MiddleCenter,
            ForeColor = Color.FromArgb(156, 163, 175),
            BackColor = Color.Transparent,
            Font = Ui.Font(12f),
        };
        _videoPanel.Controls.Add(_videoHint);
        _videoPanel.Resize += (_, _) =>
        {
            if (_videoPanel.Width > 0 && _videoPanel.Height > 0)
            {
                using var path = Ui.RoundRect(new RectangleF(0, 0, _videoPanel.Width, _videoPanel.Height), 16);
                var old = _videoPanel.Region;
                _videoPanel.Region = new Region(path);
                old?.Dispose();
            }
            if (_mirroring) _launcher.ResizeToHost();
        };
        _videoWrap.Controls.Add(_videoPanel);
    }

    private void BuildOnboarding()
    {
        _onboarding = new Panel { Dock = DockStyle.Fill, BackColor = Color.Transparent, AutoScroll = true };
        _onboardInner = new Panel { Width = 860, Height = 740, BackColor = Color.Transparent };
        _onboardInner.Top = 0;
        _onboarding.Controls.Add(_onboardInner);
        _onboarding.Resize += (_, _) => CenterOnboard();
        _onboardInner.Paint += (_, e) => DrawDivider(e.Graphics);

        _lblHeadline = Ui.Label("把 Quest 3 投到这台电脑", 18f, Ui.Text, bold: true);
        _lblHeadline.Location = new Point(0, 14);
        _onboardInner.Controls.Add(_lblHeadline);

        _lblSub = new Label
        {
            Text = "头显和电脑连同一个 WiFi。第一次按下面步骤配对，之后打开软件会自动连接。",
            AutoSize = true,
            MaximumSize = new Size(860, 0),
            Location = new Point(0, 62),
            ForeColor = Ui.Muted,
            BackColor = Color.Transparent,
            Font = Ui.Font(10f),
        };
        _onboardInner.Controls.Add(_lblSub);

        _progress = new MarqueeBar
        {
            Location = new Point(0, 98),
            Width = 860,
            Height = 6,
            Visible = false,
        };
        _onboardInner.Controls.Add(_progress);

        _lblSearch = Ui.Label("正在查找 Quest 3…", 10f, Ui.Accent);
        _lblSearch.MaximumSize = new Size(860, 0);
        _lblSearch.Location = new Point(0, 110);
        _onboardInner.Controls.Add(_lblSearch);

        BuildCard1();
        BuildCard2();

        _lblLog = new Label
        {
            Text = "",
            AutoSize = true,
            MaximumSize = new Size(860, 0),
            Location = new Point(0, 720),
            ForeColor = Ui.Muted,
            BackColor = Color.Transparent,
            Font = Ui.Font(8.5f),
        };
        _onboardInner.Controls.Add(_lblLog);
    }

    private void DrawDivider(Graphics g)
    {
        var y = 520;
        using var pen = new Pen(Ui.Border, 1f);
        g.DrawLine(pen, 0, y, 392, y);
        g.DrawLine(pen, 468, y, 860, y);
        TextRenderer.DrawText(g, "或者", Ui.Font(9f), new Rectangle(392, y - 10, 76, 20), Ui.Muted,
            TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter);
    }

    private void BuildCard1()
    {
        _card1 = new RoundedPanel
        {
            Location = new Point(0, 164),
            Size = new Size(860, 340),
            Radius = 16,
            FillColor = Color.White,
            BorderColor = Ui.Border,
        };
        _onboardInner.Controls.Add(_card1);

        var badge = Ui.Badge("1");
        badge.Location = new Point(24, 20);
        _card1.Controls.Add(badge);

        var title = Ui.Label("在头显里打开无线调试", 12.5f, Ui.Text, bold: true);
        title.Location = new Point(70, 27);
        _card1.Controls.Add(title);

        var steps = new[]
        {
            "1. 戴上头显：设置 → 系统 → 开发者 → 无线调试（有的版本叫“开发者选项”）",
            "2. 打开“使用无线调试”，点“使用配对码配对设备”",
            "3. 头显会显示 6 位配对码，填到下面",
        };
        for (var i = 0; i < steps.Length; i++)
        {
            var step = Ui.Label(steps[i], 10f, Ui.Text);
            step.Location = new Point(24, 72 + i * 28);
            _card1.Controls.Add(step);
        }

        var noteBox = new RoundedPanel
        {
            Location = new Point(24, 160),
            Size = new Size(812, 68),
            Radius = 10,
            FillColor = Color.FromArgb(246, 248, 253),
            BorderColor = Color.FromArgb(236, 240, 250),
        };
        var devNote = new Label
        {
            Text = "看不到“开发者”或“无线调试”？说明开发者模式还没开：手机上的 Meta Horizon App（不是头显里的）" +
                   "→ 设备 → 头显设置 → 开发者模式 → 打开。已经能用 USB 调试的话，说明已经开好了。",
            AutoSize = false,
            Location = new Point(14, 10),
            Size = new Size(784, 48),
            ForeColor = Ui.Muted,
            BackColor = Color.Transparent,
            Font = Ui.Font(8.5f),
        };
        noteBox.Controls.Add(devNote);
        _card1.Controls.Add(noteBox);

        var codeLabel = Ui.Label("配对码", 10f);
        codeLabel.Location = new Point(24, 252);
        _card1.Controls.Add(codeLabel);

        _pairCode = new TextBox
        {
            Font = Ui.Font(15f, bold: true),
            TextAlign = HorizontalAlignment.Center,
            MaxLength = 6,
            PlaceholderText = "6 位数字",
        };
        _pairCode.KeyPress += (_, e) =>
        {
            if (!char.IsControl(e.KeyChar) && !char.IsDigit(e.KeyChar)) e.Handled = true;
        };
        _pairCode.KeyDown += async (_, e) =>
        {
            if (e.KeyCode == Keys.Enter)
            {
                e.SuppressKeyPress = true;
                await PairAsync();
            }
        };
        var codeWrap = Ui.InputWrap(_pairCode, 170, 40);
        codeWrap.Location = new Point(84, 244);
        _card1.Controls.Add(codeWrap);

        var addrLabel = Ui.Label("地址", 10f);
        addrLabel.Location = new Point(274, 252);
        _card1.Controls.Add(addrLabel);

        _pairAddr = new TextBox
        {
            Font = Ui.Font(9.5f),
            PlaceholderText = "自动发现，可留空",
        };
        _pairAddr.KeyDown += async (_, e) =>
        {
            if (e.KeyCode == Keys.Enter)
            {
                e.SuppressKeyPress = true;
                await PairAsync();
            }
        };
        var addrWrap = Ui.InputWrap(_pairAddr, 260, 40);
        addrWrap.Location = new Point(320, 244);
        _card1.Controls.Add(addrWrap);

        _btnPair = Ui.FlatButton("配对并连接", 236, 40, primary: true);
        _btnPair.Location = new Point(600, 244);
        _btnPair.Click += async (_, _) => await PairAsync();
        _card1.Controls.Add(_btnPair);

        _lblPairHint = new Label
        {
            Text = "等待头显显示配对码…",
            AutoSize = true,
            MaximumSize = new Size(812, 0),
            Location = new Point(24, 300),
            ForeColor = Ui.Muted,
            BackColor = Color.Transparent,
            Font = Ui.Font(9f),
        };
        _card1.Controls.Add(_lblPairHint);
    }

    private void BuildCard2()
    {
        _card2 = new RoundedPanel
        {
            Location = new Point(0, 544),
            Size = new Size(860, 170),
            Radius = 16,
            FillColor = Color.White,
            BorderColor = Ui.Border,
        };
        _onboardInner.Controls.Add(_card2);

        var badge = Ui.Badge("2");
        badge.Location = new Point(24, 20);
        _card2.Controls.Add(badge);

        var title = Ui.Label("用数据线一次性开启（更省事）", 12.5f, Ui.Text, bold: true);
        title.Location = new Point(70, 27);
        _card2.Controls.Add(title);

        var text = new Label
        {
            Text = "插上 USB 线 → 头显里点“允许 USB 调试” → 软件会自动开启无线调试并连接，之后拔掉线即可。",
            AutoSize = true,
            MaximumSize = new Size(812, 0),
            Location = new Point(24, 72),
            ForeColor = Ui.Text,
            BackColor = Color.Transparent,
            Font = Ui.Font(10f),
        };
        _card2.Controls.Add(text);

        _lblUsbHint = new Label
        {
            Text = "等待 USB 连接…",
            AutoSize = true,
            MaximumSize = new Size(812, 0),
            Location = new Point(24, 126),
            ForeColor = Ui.Muted,
            BackColor = Color.Transparent,
            Font = Ui.Font(9f),
        };
        _card2.Controls.Add(_lblUsbHint);
    }

    private void CenterOnboard()
    {
        _onboardInner.Left = Math.Max(24, (_onboarding.ClientSize.Width - _onboardInner.Width) / 2);
        _onboardInner.Top = 0;
    }

    private void SetStatus(string text, Color color)
    {
        _statusLabel.Text = text;
        _statusDot.ForeColor = color;
        var size = TextRenderer.MeasureText(text, _statusLabel.Font);
        _statusPill.Width = 24 + size.Width + 12;
        _statusPill.FillColor = color == Ui.Green ? Color.FromArgb(234, 251, 241)
            : color == Ui.Orange ? Color.FromArgb(255, 247, 230)
            : color == Ui.Red ? Color.FromArgb(253, 236, 236)
            : Color.FromArgb(241, 245, 249);
        _statusPill.Invalidate();
    }

    private void Log(string message)
    {
        var line = $"[{DateTime.Now:HH:mm:ss}] {message}";
        try
        {
            var dir = Path.Combine(AppConfig.Dir, "logs");
            Directory.CreateDirectory(dir);
            File.AppendAllText(Path.Combine(dir, "app.log"), line + Environment.NewLine);
        }
        catch (Exception ex)
        {
            try
            {
                File.AppendAllText(Path.Combine(AppContext.BaseDirectory, "log-error.txt"),
                    $"{line} :: {ex}\n");
            }
            catch
            {
            }
        }

        if (IsHandleCreated && !IsDisposed)
        {
            try
            {
                BeginInvoke(() =>
                {
                    var shortText = message.Length > 110 ? message[..110] + "…" : message;
                    _lblLog.Text = shortText;
                });
            }
            catch
            {
            }
        }
    }

    private void ShowOnboarding()
    {
        _videoWrap.Visible = false;
        _onboarding.Visible = true;
        _lblSearch.ForeColor = Ui.Accent;
        _lblSearch.Visible = true;
        _progress.Visible = true;
        CenterOnboard();
    }

    private async Task StartSearchAsync()
    {
        _searchCts?.Cancel();
        var cts = new CancellationTokenSource();
        _searchCts = cts;

        _watchTimer.Stop();
        _resizeTimer.Stop();
        _lastPairingEndpoint = "";
        ShowOnboarding();
        SetStatus("正在查找设备…", Ui.Orange);
        _lblSearch.Text = "正在查找 Quest 3…";
        _lblPairHint.Text = "等待头显显示配对码…";
        _lblUsbHint.Text = "等待 USB 连接…";
        _lblLog.Text = "";

        try
        {
            var result = await Discovery.FindAsync(_cfg, message =>
            {
                if (cts.IsCancellationRequested) return;
                _lblSearch.Text = message;
                Log(message);
            }, cts.Token);

            if (cts.IsCancellationRequested) return;
            if (result != null)
            {
                await StartMirrorAsync(result, cts.Token);
                return;
            }
        }
        catch (OperationCanceledException)
        {
            return;
        }
        catch (Exception ex)
        {
            Log("查找出错：" + ex.Message);
        }

        if (cts.IsCancellationRequested) return;

        _progress.Visible = false;
        _lblSearch.ForeColor = Ui.Muted;
        _lblSearch.Text = "没有自动找到头显。如果头显刚重启，无线调试会自动关闭——重新打开它，或插一次 USB 线即可：";
        SetStatus("等待配对", Ui.Orange);
        _watchTimer.Start();
    }

    private async Task StartMirrorAsync(DiscoveryResult result, CancellationToken ct = default)
    {
        ct.ThrowIfCancellationRequested();
        _watchTimer.Stop();
        _current = result;
        _cfg.LastIp = result.Ip;
        _cfg.Save();

        SetStatus($"已连接：{result.Model} ({result.Ip})", Ui.Green);
        _onboarding.Visible = false;
        _videoWrap.Visible = true;
        _videoHint.Visible = true;
        _videoHint.Text = "正在连接画面…";
        _mirroring = true;
        _resizeTimer.Start();
        Log($"启动投屏：{result.Serial} / {result.Model}");

        try
        {
            await Adb.RunAsync($"-s {result.Serial} shell setprop debug.oculus.guardian_pause 0", 5000, ct);
            ct.ThrowIfCancellationRequested();
            _launcher.Start(result.Serial, result.Model, _cfg, _videoPanel);
        }
        catch (OperationCanceledException)
        {
            _mirroring = false;
            _resizeTimer.Stop();
            return;
        }
        catch (Exception ex)
        {
            _mirroring = false;
            _resizeTimer.Stop();
            _launcher.Stop();
            Log("启动 scrcpy 失败：" + ex.Message);
            ShowOnboarding();
            SetStatus("启动失败", Ui.Red);
            _lblSearch.Text = "启动投屏失败：" + ex.Message;
            _watchTimer.Start();
            return;
        }

        _ = Task.Run(async () =>
        {
            await Task.Delay(13000);
            if (!IsHandleCreated || IsDisposed) return;
            try
            {
                BeginInvoke(() =>
                {
                    if (_mirroring && !_launcher.Embedded)
                    {
                        _videoHint.Visible = true;
                        _videoHint.Text = "投屏窗口已单独打开（未能嵌入本窗口）";
                    }
                });
            }
            catch
            {
            }
        });
    }

    private void OnScrcpyExited()
    {
        if (!_mirroring) return;
        _mirroring = false;
        if (!IsHandleCreated || IsDisposed) return;
        try
        {
            BeginInvoke(async () =>
            {
                _resizeTimer.Stop();
                _launcher.Stop();
                _videoWrap.Visible = false;
                ShowOnboarding();
                SetStatus("画面已断开，正在重连…", Ui.Orange);
                _lblSearch.Text = "画面已断开，正在重新连接…";
                await Task.Delay(1500);
                await StartSearchAsync();
            });
        }
        catch
        {
        }
    }

    private async Task WatchTickAsync()
    {
        if (_watchBusy || _mirroring || _pairingBusy || _usbBusy) return;
        var cts = _searchCts;
        if (cts == null || cts.IsCancellationRequested) return;

        _watchBusy = true;
        try
        {
            var services = await Adb.MdnsAsync(cts.Token);
            var pairing = services.FirstOrDefault(s => s.Type.Contains("_adb-tls-pairing", StringComparison.Ordinal));
            if (pairing != null)
            {
                var endpoint = $"{pairing.Host}:{pairing.Port}";
                if (endpoint != _lastPairingEndpoint)
                {
                    _lastPairingEndpoint = endpoint;
                    _lblPairHint.Text = $"已发现配对服务：{endpoint}。请填头显上的 6 位配对码。";
                }
            }

            var connect = services.FirstOrDefault(s => s.Type.Contains("_adb-tls-connect", StringComparison.Ordinal));
            if (connect != null)
            {
                var hostPort = $"{connect.Host}:{connect.Port}";
                if (await Adb.ConnectAsync(hostPort, cts.Token))
                {
                    var model = await Adb.VerifyQuestAsync(hostPort, cts.Token);
                    if (model != null)
                    {
                        await StartMirrorAsync(new DiscoveryResult(hostPort, model, connect.Host, false), cts.Token);
                        return;
                    }
                }
            }

            var manual = _pairAddr.Text.Trim();
            if (manual.Contains(':'))
            {
                if (await Adb.ConnectAsync(manual, cts.Token))
                {
                    var manualModel = await Adb.VerifyQuestAsync(manual, cts.Token);
                    if (manualModel != null)
                    {
                        await StartMirrorAsync(new DiscoveryResult(manual, manualModel, manual.Split(':')[0], false), cts.Token);
                        return;
                    }
                }
            }

            var devices = await Adb.DevicesAsync(cts.Token);
            var usb = devices.FirstOrDefault(d => !d.Serial.Contains(':') && d.State == "device");
            if (usb != null)
            {
                var model = string.IsNullOrEmpty(usb.Model) ? await Adb.ModelAsync(usb.Serial, cts.Token) : usb.Model;
                if (Adb.IsQuestModel(model))
                {
                    _usbBusy = true;
                    try
                    {
                        var result = await ConnectViaUsbAsync(usb, model, cts.Token);
                        if (result != null)
                        {
                            await StartMirrorAsync(result, cts.Token);
                            return;
                        }
                    }
                    finally
                    {
                        _usbBusy = false;
                    }
                }
            }
            else if (devices.Any(d => d.State == "unauthorized"))
            {
                _lblUsbHint.Text = "请在头显里点“允许 USB 调试”。";
            }
        }
        catch (OperationCanceledException)
        {
        }
        catch (Exception ex)
        {
            Log("监听出错：" + ex.Message);
        }
        finally
        {
            _watchBusy = false;
        }
    }

    private async Task<DiscoveryResult?> ConnectViaUsbAsync(AdbDevice usb, string model, CancellationToken ct)
    {
        _lblUsbHint.Text = "检测到 USB 连接的 Quest，正在开启无线调试…";
        await Adb.TcpipAsync(usb.Serial, 5555, ct);
        var ip = await Adb.WifiIpAsync(usb.Serial, ct);
        if (!string.IsNullOrEmpty(ip))
        {
            _lblUsbHint.Text = $"正在通过 WiFi 连接 {ip}…（头显里如弹出“允许无线调试”，请点允许）";
            var hostPort = $"{ip}:5555";
            for (var i = 0; i < 6; i++)
            {
                ct.ThrowIfCancellationRequested();
                if (await Adb.ConnectAsync(hostPort, ct))
                {
                    var wirelessModel = await Adb.VerifyQuestAsync(hostPort, ct);
                    if (wirelessModel != null)
                        return new DiscoveryResult(hostPort, wirelessModel, ip, false);
                }
                await Task.Delay(1000, ct);
            }
        }
        return new DiscoveryResult(usb.Serial, model, ip, true);
    }

    private async Task PairAsync()
    {
        if (_pairingBusy) return;

        var code = _pairCode.Text.Trim();
        if (code.Length != 6 || !code.All(char.IsDigit))
        {
            _lblPairHint.Text = "请输入头显上显示的 6 位配对码。";
            _pairCode.Focus();
            return;
        }

        var addr = _pairAddr.Text.Trim();
        var pairingEndpoint = _lastPairingEndpoint;
        if (addr.Length > 0)
        {
            if (!addr.Contains(':'))
            {
                _lblPairHint.Text = "地址格式应为 IP:端口，例如 192.168.1.50:37123";
                return;
            }
            pairingEndpoint = addr;
        }
        if (string.IsNullOrEmpty(pairingEndpoint))
        {
            _lblPairHint.Text = "还没发现配对服务：请确认头显上已打开“使用配对码配对设备”页面，或在地址栏填写头显显示的 IP:端口。";
            return;
        }

        _pairingBusy = true;
        _btnPair.Enabled = false;
        var cts = _searchCts;
        try
        {
            _lblPairHint.Text = "正在配对…";
            var result = await Discovery.PairAndConnectAsync(
                pairingEndpoint, code, null, message => _lblPairHint.Text = message,
                cts?.Token ?? CancellationToken.None);
            _pairCode.Text = "";
            await StartMirrorAsync(result, cts?.Token ?? CancellationToken.None);
        }
        catch (OperationCanceledException)
        {
        }
        catch (Exception ex)
        {
            _lblPairHint.Text = ex.Message;
            Log("配对失败：" + ex.Message);
        }
        finally
        {
            _pairingBusy = false;
            _btnPair.Enabled = true;
        }
    }

    private void OpenSettings()
    {
        using var dialog = new SettingsForm(_cfg);
        if (dialog.ShowDialog(this) != DialogResult.OK) return;

        _cfg.Quality = dialog.Result.Quality;
        _cfg.ViewMode = dialog.Result.ViewMode;
        _cfg.Fps = dialog.Result.Fps;
        _cfg.AutoStart = dialog.Result.AutoStart;
        _cfg.Save();
        AppConfig.ApplyAutoStart(_cfg.AutoStart);
        Log("设置已保存。");

        if (_mirroring && _current != null)
            _ = RestartMirrorAsync();
    }

    private async Task RestartMirrorAsync()
    {
        if (_current == null) return;
        var result = _current;
        _mirroring = false;
        _launcher.Stop();
        await Task.Delay(300);
        await StartMirrorAsync(result);
    }

    private void ToggleFullscreen()
    {
        if (!_fullscreen)
        {
            _prevBorder = FormBorderStyle;
            _prevState = WindowState;
            _prevBounds = Bounds;
            _fullscreen = true;
            _topBarWrap.Visible = false;
            _videoWrap.Padding = new Padding(0);
            FormBorderStyle = FormBorderStyle.None;
            WindowState = FormWindowState.Maximized;
        }
        else
        {
            _fullscreen = false;
            FormBorderStyle = _prevBorder;
            WindowState = _prevState;
            Bounds = _prevBounds;
            _topBarWrap.Visible = true;
            _videoWrap.Padding = new Padding(16, 12, 16, 16);
        }
        _launcher.ResizeToHost();
    }
}
