using System.Text.Json;
using Microsoft.Win32;

namespace QuestMirror;

public sealed class AppConfig
{
    public string LastIp { get; set; } = "";
    public string Quality { get; set; } = "balanced";
    public string ViewMode { get; set; } = "eye169";
    public int Fps { get; set; } = 60;
    public bool AutoStart { get; set; }

    private static string? _dir;

    public static string Dir => _dir ??= ResolveDir();

    private static string ResolveDir()
    {
        var candidates = new[]
        {
            Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "QuestMirror"),
            Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "QuestMirror"),
            Path.Combine(AppContext.BaseDirectory, "data"),
        };
        foreach (var candidate in candidates)
        {
            try
            {
                Directory.CreateDirectory(candidate);
                var probe = Path.Combine(candidate, ".write-test");
                File.WriteAllText(probe, "ok");
                File.Delete(probe);
                return candidate;
            }
            catch
            {
            }
        }
        return candidates[^1];
    }

    private static string FilePath => Path.Combine(Dir, "config.json");

    public static AppConfig Load()
    {
        try
        {
            if (File.Exists(FilePath))
            {
                var cfg = JsonSerializer.Deserialize<AppConfig>(File.ReadAllText(FilePath));
                if (cfg != null)
                {
                    if (cfg.Quality is not ("smooth" or "balanced" or "high")) cfg.Quality = "balanced";
                    if (cfg.ViewMode is not ("eye169" or "eye11" or "both")) cfg.ViewMode = "eye169";
                    if (cfg.Fps is not (30 or 60)) cfg.Fps = 60;
                    return cfg;
                }
            }
        }
        catch
        {
        }
        return new AppConfig();
    }

    public void Save()
    {
        try
        {
            Directory.CreateDirectory(Dir);
            File.WriteAllText(FilePath, JsonSerializer.Serialize(this, new JsonSerializerOptions { WriteIndented = true }));
        }
        catch
        {
        }
    }

    public static void ApplyAutoStart(bool enable)
    {
        try
        {
            using var key = Registry.CurrentUser.OpenSubKey(
                @"Software\Microsoft\Windows\CurrentVersion\Run", writable: true);
            if (key == null) return;
            if (enable)
                key.SetValue("QuestMirror", $"\"{Application.ExecutablePath}\"");
            else
                key.DeleteValue("QuestMirror", throwOnMissingValue: false);
        }
        catch
        {
        }
    }
}
