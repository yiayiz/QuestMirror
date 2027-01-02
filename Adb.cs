using System.Diagnostics;
using System.Text;
using System.Text.RegularExpressions;

namespace QuestMirror;

public sealed record AdbDevice(string Serial, string State, string Model);

public sealed record MdnsService(string Name, string Type, string Host, int Port);

public static class Adb
{
    public static string ScrcpyDir => Path.Combine(AppContext.BaseDirectory, "runtime", "scrcpy");
    public static string AdbExe => Path.Combine(ScrcpyDir, "adb.exe");
    public static string ScrcpyExe => Path.Combine(ScrcpyDir, "scrcpy.exe");

    public static async Task<(int Code, string Output)> RunAsync(string args, int timeoutMs = 15000, CancellationToken ct = default)
    {
        ct.ThrowIfCancellationRequested();
        var psi = new ProcessStartInfo
        {
            FileName = AdbExe,
            Arguments = args,
            WorkingDirectory = ScrcpyDir,
            UseShellExecute = false,
            RedirectStandardOutput = true,
            RedirectStandardError = true,
            CreateNoWindow = true,
            StandardOutputEncoding = Encoding.UTF8,
            StandardErrorEncoding = Encoding.UTF8,
        };

        using var process = new Process { StartInfo = psi };
        var output = new StringBuilder();
        process.OutputDataReceived += (_, e) => { if (e.Data != null) output.AppendLine(e.Data); };
        process.ErrorDataReceived += (_, e) => { if (e.Data != null) output.AppendLine(e.Data); };

        try
        {
            process.Start();
        }
        catch (Exception ex)
        {
            return (-1, ex.Message);
        }

        process.BeginOutputReadLine();
        process.BeginErrorReadLine();

        using var budget = new CancellationTokenSource(timeoutMs);
        using var cts = CancellationTokenSource.CreateLinkedTokenSource(ct, budget.Token);
        try
        {
            await process.WaitForExitAsync(cts.Token);
        }
        catch (OperationCanceledException) when (cts.IsCancellationRequested)
        {
            try { process.Kill(entireProcessTree: true); } catch { }
            ct.ThrowIfCancellationRequested();
            if (budget.IsCancellationRequested)
                return (-1, output + "\n[timeout]");
            return (-1, output.ToString());
        }

        process.WaitForExit();
        return (process.ExitCode, output.ToString());
    }

    public static List<AdbDevice> ParseDevices(string output)
    {
        var list = new List<AdbDevice>();
        foreach (var raw in output.Split('\n'))
        {
            var line = raw.Trim();
            if (line.Length == 0 || line.StartsWith("List of devices") || line.StartsWith("*")) continue;
            var parts = line.Split(new[] { ' ', '\t' }, StringSplitOptions.RemoveEmptyEntries);
            if (parts.Length < 2) continue;
            var serial = parts[0];
            var state = parts[1];
            var model = "";
            foreach (var part in parts.Skip(2))
            {
                if (part.StartsWith("model:", StringComparison.Ordinal))
                    model = part.Substring(6).Replace('_', ' ');
            }
            list.Add(new AdbDevice(serial, state, model));
        }
        return list;
    }

    public static async Task<List<AdbDevice>> DevicesAsync(CancellationToken ct = default)
    {
        var (_, output) = await RunAsync("devices -l", 8000, ct);
        return ParseDevices(output);
    }

    public static List<MdnsService> ParseMdns(string output)
    {
        var list = new List<MdnsService>();
        foreach (var raw in output.Split('\n'))
        {
            var line = raw.Trim();
            if (line.Length == 0 || line.StartsWith("List of discovered")) continue;
            var parts = line.Split(new[] { ' ', '\t' }, StringSplitOptions.RemoveEmptyEntries);
            if (parts.Length < 3) continue;
            var type = parts[1];
            if (!type.StartsWith("_adb", StringComparison.Ordinal)) continue;
            var hostPort = parts[2];
            var idx = hostPort.LastIndexOf(':');
            if (idx <= 0) continue;
            if (!int.TryParse(hostPort[(idx + 1)..], out var port)) continue;
            list.Add(new MdnsService(parts[0], type, hostPort[..idx], port));
        }
        return list;
    }

    public static async Task<List<MdnsService>> MdnsAsync(CancellationToken ct = default)
    {
        var (_, output) = await RunAsync("mdns services", 6000, ct);
        return ParseMdns(output);
    }

    public static string ParseIpRoute(string output)
    {
        string? fallback = null;
        foreach (var raw in output.Split('\n'))
        {
            var line = raw.Trim();
            var match = Regex.Match(line, @"\bsrc\s+(\d+\.\d+\.\d+\.\d+)");
            if (!match.Success) continue;
            var ip = match.Groups[1].Value;
            if (ip.StartsWith("127.")) continue;
            if (line.Contains("wlan", StringComparison.OrdinalIgnoreCase) ||
                line.Contains("wifi", StringComparison.OrdinalIgnoreCase))
                return ip;
            fallback ??= ip;
        }
        return fallback ?? "";
    }

    public static (int Width, int Height) ParseWmSize(string output)
    {
        var match = Regex.Match(output, @"(\d+)\s*x\s*(\d+)");
        if (!match.Success) return (0, 0);
        return (int.Parse(match.Groups[1].Value), int.Parse(match.Groups[2].Value));
    }

    public static async Task<string> ShellAsync(string serial, string command, CancellationToken ct = default)
    {
        var (_, output) = await RunAsync($"-s {serial} shell {command}", 8000, ct);
        return output.Trim();
    }

    public static async Task<string> ModelAsync(string serial, CancellationToken ct = default)
    {
        var model = await ShellAsync(serial, "getprop ro.product.model", ct);
        return model.Replace("\r", "").Trim();
    }

    public static async Task<string> WifiIpAsync(string serial, CancellationToken ct = default)
    {
        var route = await ShellAsync(serial, "ip route", ct);
        var ip = ParseIpRoute(route);
        if (!string.IsNullOrEmpty(ip)) return ip;

        var addr = await ShellAsync(serial, "ip -f inet addr show wlan0", ct);
        var match = Regex.Match(addr, @"inet\s+(\d+\.\d+\.\d+\.\d+)");
        return match.Success ? match.Groups[1].Value : "";
    }

    public static async Task<(int Width, int Height)> DisplaySizeAsync(string serial, CancellationToken ct = default)
    {
        var size = await ShellAsync(serial, "wm size", ct);
        return ParseWmSize(size);
    }

    public static async Task<bool> ConnectAsync(string hostPort, CancellationToken ct = default)
    {
        var (_, output) = await RunAsync($"connect {hostPort}", 8000, ct);
        return output.Contains("connected to", StringComparison.OrdinalIgnoreCase);
    }

    public static async Task DisconnectAsync(string hostPort, CancellationToken ct = default)
    {
        await RunAsync($"disconnect {hostPort}", 5000, ct);
    }

    public static async Task<bool> PairAsync(string hostPort, string code, CancellationToken ct = default)
    {
        var (_, output) = await RunAsync($"pair {hostPort} {code}", 15000, ct);
        return output.Contains("Successfully paired", StringComparison.OrdinalIgnoreCase);
    }

    public static async Task TcpipAsync(string serial, int port = 5555, CancellationToken ct = default)
    {
        await RunAsync($"-s {serial} tcpip {port}", 10000, ct);
    }

    public static bool IsQuestModel(string model)
    {
        return model.Contains("Quest", StringComparison.OrdinalIgnoreCase) ||
               model.Contains("Oculus", StringComparison.OrdinalIgnoreCase);
    }

    public static async Task<string?> VerifyQuestAsync(string serial, CancellationToken ct = default)
    {
        var devices = await DevicesAsync(ct);
        var device = devices.FirstOrDefault(d => d.Serial == serial);
        if (device == null || device.State != "device") return null;
        var model = await ModelAsync(serial, ct);
        return IsQuestModel(model) ? model : null;
    }
}
