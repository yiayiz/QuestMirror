using System.Text;

namespace QuestMirror;

internal static class SelfTest
{
    public static void Run()
    {
        var sb = new StringBuilder();
        var failed = 0;

        void Check(string name, bool ok, string detail = "")
        {
            if (!ok) failed++;
            sb.AppendLine($"{(ok ? "PASS" : "FAIL")} {name}{(detail.Length > 0 ? " :: " + detail : "")}");
        }

        var devices = Adb.ParseDevices(
            "List of devices attached\n" +
            "192.168.1.50:5555 device product:hollywood model:Quest_3 device:hollywood transport_id:3\n" +
            "ABC123 unauthorized usb:1-1 transport_id:1\n");
        Check("parse devices count", devices.Count == 2, devices.Count.ToString());
        Check("parse devices model", devices.Count > 0 && devices[0].Model == "Quest 3", devices.FirstOrDefault()?.Model ?? "");
        Check("parse devices state", devices.Count > 1 && devices[1].State == "unauthorized");

        var mdns = Adb.ParseMdns(
            "List of discovered mdns services\n" +
            "adb-abc\t_adb-tls-connect._tcp\t192.168.1.50:37099\n" +
            "adb-abc\t_adb-tls-pairing._tcp\t192.168.1.50:37123\n");
        Check("parse mdns count", mdns.Count == 2, mdns.Count.ToString());
        Check("parse mdns connect", mdns.Any(m => m.Type.Contains("connect") && m.Port == 37099));
        Check("parse mdns pairing", mdns.Any(m => m.Type.Contains("pairing") && m.Port == 37123));

        var ip = Adb.ParseIpRoute("192.168.1.0/24 dev wlan0 proto kernel scope link src 192.168.1.50");
        Check("parse ip route", ip == "192.168.1.50", ip);

        var size = Adb.ParseWmSize("Physical size: 4128x2208");
        Check("parse wm size", size == (4128, 2208), size.ToString());

        Check("quest model", Adb.IsQuestModel("Quest 3") && Adb.IsQuestModel("Quest 3S") && !Adb.IsQuestModel("Pixel 8"));
        Check("profile kind q3", Profiles.Kind("Quest 3") == "quest3");
        Check("profile kind q3s", Profiles.Kind("Quest 3S") == "quest3s");

        var cfg = new AppConfig { Quality = "balanced", ViewMode = "eye169", Fps = 60 };
        var args = ScrcpyLauncher.BuildArgs("192.168.1.50:5555", "Quest 3", cfg);
        var joined = string.Join(" ", args);
        Check("args crop q3", joined.Contains("--crop=1792:1008:2200:600"), joined);
        Check("args angle q3", joined.Contains("--angle=-22"));
        Check("args bitrate", joined.Contains("--video-bit-rate=16M"));
        Check("args no-control", joined.Contains("--no-control"));
        Check("args serial", joined.Contains("-s 192.168.1.50:5555"));

        var argsBoth = ScrcpyLauncher.BuildArgs("192.168.1.50:5555", "Quest 3", new AppConfig { ViewMode = "both" });
        Check("args both", string.Join(" ", argsBoth).Contains("--max-size=1920") && !string.Join(" ", argsBoth).Contains("--crop"));

        var argsQ3s = ScrcpyLauncher.BuildArgs("192.168.1.50:5555", "Quest 3S", new AppConfig { ViewMode = "eye169" });
        Check("args crop q3s", string.Join(" ", argsQ3s).Contains("--crop=1680:946:62:456"));

        var argsFirst = string.Join(" ", ScrcpyLauncher.BuildArgs("serial", "Quest 3", cfg, "QuestMirrorVideo-A"));
        var argsSecond = string.Join(" ", ScrcpyLauncher.BuildArgs("serial", "Quest 3", cfg, "QuestMirrorVideo-B"));
        Check("window session titles differ", argsFirst != argsSecond);
        Check("window title passed", argsFirst.Contains("--window-title=QuestMirrorVideo-A"));
        Check("owned window allowed", ScrcpyLauncher.OwnsProcessWindow(101, 101));
        Check("foreign window denied", !ScrcpyLauncher.OwnsProcessWindow(999, 101));
        Check("invalid window denied", !ScrcpyLauncher.OwnsProcessWindow(0, 101) && !ScrcpyLauncher.OwnsProcessWindow(101, 0));
        Check("ADB cancellation is bounded", TestAdbCancellation());
        var outPath = Path.Combine(AppContext.BaseDirectory, "selftest.txt");
        sb.AppendLine(failed == 0 ? "ALL PASSED" : $"FAILED: {failed}");
        try
        {
            File.WriteAllText(outPath, sb.ToString());
        }
        catch
        {
        }
        Environment.ExitCode = failed == 0 ? 0 : 1;
    }

    private static bool TestAdbCancellation()
    {
        using var cts = new CancellationTokenSource(TimeSpan.FromMilliseconds(500));
        var sw = System.Diagnostics.Stopwatch.StartNew();
        try
        {
            _ = Adb.RunAsync("track-devices", 30000, cts.Token).GetAwaiter().GetResult();
            return false;
        }
        catch (OperationCanceledException)
        {
            return sw.Elapsed < TimeSpan.FromSeconds(5);
        }
        catch
        {
            return false;
        }
    }
}
