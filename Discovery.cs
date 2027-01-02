using System.Net;
using System.Net.NetworkInformation;
using System.Net.Sockets;
using System.Text.RegularExpressions;

namespace QuestMirror;

public sealed record DiscoveryResult(string Serial, string Model, string Ip, bool ViaUsb);

public static class Discovery
{
    public static async Task<DiscoveryResult?> FindAsync(AppConfig cfg, Action<string> progress, CancellationToken ct)
    {
        progress("正在启动 ADB…");
        await Adb.RunAsync("start-server", 10000, ct);

        var devices = await Adb.DevicesAsync(ct);
        var sawUnauthorized = false;

        foreach (var device in devices)
        {
            ct.ThrowIfCancellationRequested();
            if (device.State == "unauthorized")
            {
                sawUnauthorized = true;
                continue;
            }
            if (device.State != "device") continue;

            var model = string.IsNullOrEmpty(device.Model) ? await Adb.ModelAsync(device.Serial, ct) : device.Model;
            if (!Adb.IsQuestModel(model)) continue;

            if (device.Serial.Contains(':'))
                return new DiscoveryResult(device.Serial, model, device.Serial.Split(':')[0], false);

            progress("检测到 USB 连接的 Quest，正在开启无线调试…");
            await Adb.TcpipAsync(device.Serial, 5555, ct);
            var ip = await Adb.WifiIpAsync(device.Serial, ct);
            if (!string.IsNullOrEmpty(ip))
            {
                var wirelessSerial = $"{ip}:5555";
                for (var i = 0; i < 6; i++)
                {
                    ct.ThrowIfCancellationRequested();
                    progress($"正在通过 WiFi 连接 {ip}…（头显里如弹出“允许无线调试”，请点允许）");
                    if (await Adb.ConnectAsync(wirelessSerial, ct))
                    {
                        var wirelessModel = await Adb.VerifyQuestAsync(wirelessSerial, ct);
                        if (wirelessModel != null)
                            return new DiscoveryResult(wirelessSerial, wirelessModel, ip, false);
                    }
                    await Task.Delay(1000, ct);
                }
            }
            return new DiscoveryResult(device.Serial, model, ip, true);
        }

        if (sawUnauthorized)
            progress("请在头显里点“允许 USB 调试”");

        progress("正在通过 mDNS 查找…");
        var services = await Adb.MdnsAsync(ct);
        foreach (var service in services.Where(s => s.Type.Contains("_adb-tls-connect", StringComparison.Ordinal)))
        {
            ct.ThrowIfCancellationRequested();
            var hostPort = $"{service.Host}:{service.Port}";
            if (await Adb.ConnectAsync(hostPort, ct))
            {
                var model = await Adb.VerifyQuestAsync(hostPort, ct);
                if (model != null)
                    return new DiscoveryResult(hostPort, model, service.Host, false);
                await Adb.DisconnectAsync(hostPort, ct);
            }
        }

        if (!string.IsNullOrWhiteSpace(cfg.LastIp))
        {
            progress($"正在尝试上次连接的 {cfg.LastIp}…");
            var hostPort = $"{cfg.LastIp}:5555";
            if (await Adb.ConnectAsync(hostPort, ct))
            {
                var model = await Adb.VerifyQuestAsync(hostPort, ct);
                if (model != null)
                    return new DiscoveryResult(hostPort, model, cfg.LastIp, false);
                await Adb.DisconnectAsync(hostPort, ct);
            }
        }

        progress("正在局域网内查找 Quest…");
        var hosts = await Task.Run(LocalSubnetHosts, ct);
        var sw = System.Diagnostics.Stopwatch.StartNew();
        var open = await ScanPortAsync(hosts, 5555, 350, 64, ct);
        progress($"局域网扫描完成：{hosts.Count} 个地址，{open.Count} 个开放端口，用时 {sw.ElapsedMilliseconds}ms");
        foreach (var ip in open)
        {
            ct.ThrowIfCancellationRequested();
            var hostPort = $"{ip}:5555";
            if (await Adb.ConnectAsync(hostPort, ct))
            {
                var model = await Adb.VerifyQuestAsync(hostPort, ct);
                if (model != null)
                    return new DiscoveryResult(hostPort, model, ip, false);
                await Adb.DisconnectAsync(hostPort, ct);
            }
        }

        return null;
    }

    public static async Task<DiscoveryResult> PairAndConnectAsync(
        string pairingHostPort, string code, string? connectHostPort, Action<string> progress, CancellationToken ct)
    {
        progress($"正在配对 {pairingHostPort}…");
        var paired = await Adb.PairAsync(pairingHostPort, code, ct);
        if (!paired)
            throw new InvalidOperationException("配对失败：请确认配对码正确，且头显仍停留在“使用配对码配对设备”页面。");

        var ip = pairingHostPort.Split(':')[0];
        progress("配对成功，正在连接…");

        for (var i = 0; i < 8; i++)
        {
            ct.ThrowIfCancellationRequested();
            var services = await Adb.MdnsAsync(ct);
            foreach (var connect in services.Where(s =>
                         s.Type.Contains("_adb-tls-connect", StringComparison.Ordinal)))
            {
                var hostPort = $"{connect.Host}:{connect.Port}";
                if (await Adb.ConnectAsync(hostPort, ct))
                {
                    var model = await Adb.VerifyQuestAsync(hostPort, ct);
                    if (model != null)
                        return new DiscoveryResult(hostPort, model, connect.Host, false);
                }
            }
            await Task.Delay(700, ct);
        }

        var candidates = new List<string>();
        if (!string.IsNullOrWhiteSpace(connectHostPort)) candidates.Add(connectHostPort);
        candidates.Add($"{ip}:5555");
        foreach (var hostPort in candidates.Distinct())
        {
            if (await Adb.ConnectAsync(hostPort, ct))
            {
                var model = await Adb.VerifyQuestAsync(hostPort, ct);
                if (model != null)
                    return new DiscoveryResult(hostPort, model, ip, false);
            }
        }

        throw new InvalidOperationException("配对成功，但连接失败。请在头显“无线调试”页面查看“IP 地址和端口”，填入后重试。");
    }

    public static List<string> LocalSubnetHosts()
    {
        var result = new HashSet<string>();
        foreach (var ni in NetworkInterface.GetAllNetworkInterfaces())
        {
            if (ni.OperationalStatus != OperationalStatus.Up) continue;
            if (ni.NetworkInterfaceType == NetworkInterfaceType.Loopback) continue;
            var desc = ni.Name + " " + ni.Description;
            if (Regex.IsMatch(desc, "VMware|VirtualBox|vEthernet|Hyper-V|WSL|Loopback|Tailscale|ZeroTier|TAP-Windows|OpenVPN|Bluetooth",
                    RegexOptions.IgnoreCase))
                continue;

            foreach (var ua in ni.GetIPProperties().UnicastAddresses)
            {
                if (ua.Address.AddressFamily != AddressFamily.InterNetwork) continue;
                var bytes = ua.Address.GetAddressBytes();
                if (bytes[0] == 127 || (bytes[0] == 169 && bytes[1] == 254)) continue;
                for (var i = 1; i <= 254; i++)
                {
                    var host = $"{bytes[0]}.{bytes[1]}.{bytes[2]}.{i}";
                    if (host != ua.Address.ToString()) result.Add(host);
                }
            }
        }
        return result.ToList();
    }

    private static async Task<List<string>> ScanPortAsync(
        List<string> hosts, int port, int timeoutMs, int concurrency, CancellationToken ct)
    {
        var open = new List<string>();
        using var sem = new SemaphoreSlim(concurrency);
        var tasks = hosts.Select(async host =>
        {
            await sem.WaitAsync(ct);
            try
            {
                using var client = new TcpClient();
                using var cts = CancellationTokenSource.CreateLinkedTokenSource(ct);
                cts.CancelAfter(timeoutMs);
                try
                {
                    await client.ConnectAsync(host, port, cts.Token);
                    lock (open) open.Add(host);
                }
                catch
                {
                }
            }
            finally
            {
                sem.Release();
            }
        });
        await Task.WhenAll(tasks);
        return open;
    }
}
