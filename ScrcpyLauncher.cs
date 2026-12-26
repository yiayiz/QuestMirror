using System.Diagnostics;
using System.Text;

namespace QuestMirror;

public static class Profiles
{
    public static string Kind(string model)
    {
        if (model.Contains("3S", StringComparison.OrdinalIgnoreCase)) return "quest3s";
        if (model.Contains("Quest 3", StringComparison.OrdinalIgnoreCase)) return "quest3";
        return "generic";
    }

    public static (string Crop, int Angle)? Get(string kind, string viewMode) => (kind, viewMode) switch
    {
        ("quest3", "eye169") => ("1792:1008:2200:600", -22),
        ("quest3", "eye11") => ("1488:1488:2352:360", -22),
        ("quest3s", "eye169") => ("1680:946:62:456", 0),
        ("quest3s", "eye11") => ("1446:1446:180:206", 0),
        _ => null,
    };
}

public sealed class ScrcpyLauncher : IDisposable
{
    private const string WindowTitle = "QuestMirrorVideo";

    private Process? _process;
    private IntPtr _childHwnd;
    private Panel? _host;
    private CancellationTokenSource? _embedCts;

    public event Action<string>? Log;
    public event Action? Exited;

    public bool IsRunning => _process != null && !_process.HasExited;
    public bool Embedded => _childHwnd != IntPtr.Zero;

    public static List<string> BuildArgs(string serial, string model, AppConfig cfg)
    {
        var bitrate = cfg.Quality switch
        {
            "smooth" => 8,
            "high" => 30,
            _ => 16,
        };

        var args = new List<string>
        {
            "-s", serial,
            $"--window-title={WindowTitle}",
            "--window-x=0",
            "--window-y=0",
            "--no-audio",
            "--no-control",
            "--video-codec=h264",
            $"--max-fps={cfg.Fps}",
            $"--video-bit-rate={bitrate}M",
        };

        if (cfg.ViewMode == "both")
        {
            args.Add("--max-size=1920");
        }
        else
        {
            var profile = Profiles.Get(Profiles.Kind(model), cfg.ViewMode);
            if (profile != null)
            {
                args.Add($"--crop={profile.Value.Crop}");
                if (profile.Value.Angle != 0)
                    args.Add($"--angle={profile.Value.Angle}");
            }
            else
            {
                args.Add("--max-size=1920");
            }
        }

        return args;
    }

    public void Start(string serial, string model, AppConfig cfg, Panel host)
    {
        Stop();
        _host = host;

        var args = BuildArgs(serial, model, cfg);
        var psi = new ProcessStartInfo
        {
            FileName = Adb.ScrcpyExe,
            Arguments = string.Join(" ", args.Select(Quote)),
            WorkingDirectory = Adb.ScrcpyDir,
            UseShellExecute = false,
            RedirectStandardOutput = true,
            RedirectStandardError = true,
            CreateNoWindow = true,
            StandardOutputEncoding = Encoding.UTF8,
            StandardErrorEncoding = Encoding.UTF8,
        };

        var process = new Process { StartInfo = psi, EnableRaisingEvents = true };
        process.OutputDataReceived += (_, e) => { if (e.Data != null) Log?.Invoke(e.Data); };
        process.ErrorDataReceived += (_, e) => { if (e.Data != null) Log?.Invoke(e.Data); };
        process.Exited += (_, _) =>
        {
            if (ReferenceEquals(_process, process))
            {
                try { Log?.Invoke($"scrcpy 已退出，退出码={process.ExitCode}"); } catch { }
                Exited?.Invoke();
            }
        };
        _process = process;

        process.Start();
        process.BeginOutputReadLine();
        process.BeginErrorReadLine();

        _embedCts = new CancellationTokenSource();
        _ = EmbedLoopAsync(_embedCts.Token);
    }

    private static string Quote(string arg)
    {
        if (arg.Length > 0 && !arg.Any(char.IsWhiteSpace) && !arg.Contains('"')) return arg;
        return "\"" + arg.Replace("\"", "\\\"") + "\"";
    }

    private async Task EmbedLoopAsync(CancellationToken ct)
    {
        var deadline = DateTime.UtcNow.AddSeconds(12);
        while (!ct.IsCancellationRequested && DateTime.UtcNow < deadline)
        {
            if (_process == null || _process.HasExited) return;
            var hwnd = Native.FindWindow(null, WindowTitle);
            if (hwnd != IntPtr.Zero)
            {
                _childHwnd = hwnd;
                Log?.Invoke($"找到 scrcpy 窗口 {hwnd}");
                var host = _host;
                if (host != null && host.IsHandleCreated)
                {
                    try { host.BeginInvoke(() => Attach(hwnd)); } catch { }
                }
                return;
            }
            try { await Task.Delay(120, ct); } catch { return; }
        }
        Log?.Invoke("未找到 scrcpy 窗口，无法嵌入");
    }

    private void Attach(IntPtr hwnd)
    {
        var host = _host;
        if (host == null || !host.IsHandleCreated) return;
        if (!Native.IsWindow(hwnd) || Native.IsHungAppWindow(hwnd))
        {
            Log?.Invoke("scrcpy 窗口无响应，跳过嵌入");
            return;
        }

        Native.SetParent(hwnd, host.Handle);
        var style = Native.GetWindowLongPtr(hwnd, Native.GWL_STYLE).ToInt64();
        style &= ~(Native.WS_POPUP | Native.WS_CAPTION | Native.WS_THICKFRAME |
                   Native.WS_MINIMIZEBOX | Native.WS_MAXIMIZEBOX | Native.WS_SYSMENU);
        style |= Native.WS_CHILD | Native.WS_VISIBLE;
        Native.SetWindowLongPtr(hwnd, Native.GWL_STYLE, new IntPtr(style));
        var w = Math.Max(1, host.ClientSize.Width);
        var h = Math.Max(1, host.ClientSize.Height);
        Native.SetWindowPos(hwnd, IntPtr.Zero, 0, 0, w, h,
            Native.SWP_NOZORDER | Native.SWP_FRAMECHANGED | Native.SWP_NOACTIVATE | Native.SWP_ASYNCWINDOWPOS);
        Native.ShowWindow(hwnd, Native.SW_SHOW);
        Log?.Invoke("scrcpy 窗口已嵌入");
    }

    public void ResizeToHost()
    {
        if (_childHwnd == IntPtr.Zero || _host == null || !_host.IsHandleCreated) return;
        if (!Native.IsWindow(_childHwnd)) return;
        var w = Math.Max(1, _host.ClientSize.Width);
        var h = Math.Max(1, _host.ClientSize.Height);
        Native.SetWindowPos(_childHwnd, IntPtr.Zero, 0, 0, w, h,
            Native.SWP_NOZORDER | Native.SWP_NOACTIVATE | Native.SWP_ASYNCWINDOWPOS);
    }

    public void Stop()
    {
        _embedCts?.Cancel();
        _embedCts = null;
        _childHwnd = IntPtr.Zero;

        var process = _process;
        _process = null;
        if (process == null) return;
        Log?.Invoke("停止 scrcpy");
        try
        {
            if (!process.HasExited) process.Kill(entireProcessTree: true);
        }
        catch
        {
        }
        try { process.Dispose(); } catch { }
    }

    public void Dispose() => Stop();
}
