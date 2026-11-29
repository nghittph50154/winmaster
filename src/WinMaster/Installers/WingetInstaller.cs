using System.Diagnostics;
using WinMaster.Infrastructure;
using WinMaster.Models;

namespace WinMaster.Installers;

/// <summary>
/// Installs applications using the Windows Package Manager (winget).
/// Winget must be available on the system (Windows 10 1809+ / App Installer).
/// </summary>
public class WingetInstaller : IInstaller
{
    private readonly PowerShellRunner _psRunner;

    public WingetInstaller(PowerShellRunner psRunner)
    {
        _psRunner = psRunner;
    }

    public bool CanHandle(ApplicationEntry app)
        => app.Installer.InstallerTypeEnum is InstallerType.Winget or InstallerType.Store;

    public async Task<InstallResult> InstallAsync(
        ApplicationEntry app,
        string? customInstallPath = null,
        bool isInteractive = false,
        bool isDownloadOnly = false,
        IProgress<string>? outputProgress = null,
        CancellationToken cancellationToken = default)
    {
        var sw = Stopwatch.StartNew();
        var result = new InstallResult
        {
            ApplicationId = app.Id,
            ApplicationName = app.DisplayName
        };

        var wingetId = !string.IsNullOrWhiteSpace(app.Installer.WingetId)
            ? app.Installer.WingetId
            : app.Installer.StoreId;

        if (string.IsNullOrWhiteSpace(wingetId))
        {
            result.Status = InstallStatus.Failed;
            result.ErrorMessage = "No package ID or Store ID configured.";
            sw.Stop();
            result.Duration = sw.Elapsed;
            return result;
        }

        // Check if package is from msstore
        var isMsStore = string.Equals(app.Installer.Source, "msstore", StringComparison.OrdinalIgnoreCase)
                     || app.Installer.InstallerTypeEnum == InstallerType.Store
                     || wingetId.StartsWith("msstore:", StringComparison.OrdinalIgnoreCase);

        if (wingetId.StartsWith("msstore:", StringComparison.OrdinalIgnoreCase))
        {
            wingetId = wingetId.Substring("msstore:".Length);
        }

        var sourceArg = isMsStore ? "--source msstore" : "";
        var targetDir = !string.IsNullOrWhiteSpace(customInstallPath)
            ? customInstallPath
            : FileSystemHelper.GetDownloadsFolder();

        // 1. Download only mode (Chỉ tải file không cài đặt)
        if (isDownloadOnly)
        {
            if (isMsStore)
            {
                outputProgress?.Report($"Ứng dụng Microsoft Store không có file .exe rời. Đang mở Microsoft Store cho {app.DisplayName}...");
                try
                {
                    Process.Start(new ProcessStartInfo
                    {
                        FileName = $"ms-windows-store://pdp/?productid={wingetId}",
                        UseShellExecute = true
                    });
                    sw.Stop();
                    result.Duration = sw.Elapsed;
                    result.CompletedAt = DateTime.Now;
                    result.Status = InstallStatus.Success;
                    result.VerificationDetail = "Đã mở trang Microsoft Store để cài đặt.";
                    outputProgress?.Report($"✅ Đã mở Microsoft Store cho {app.DisplayName}. Vui lòng bấm 'Get' / 'Cài đặt'.");
                    return result;
                }
                catch (Exception ex)
                {
                    outputProgress?.Report($"Không thể mở Microsoft Store tự động: {ex.Message}");
                }
            }

            outputProgress?.Report($"Đang tải gói cài đặt {app.DisplayName} về: {targetDir}...");
            try { Directory.CreateDirectory(targetDir); } catch { }

            var startTime = DateTime.Now;
            var downloadArgs = $"download --id \"{wingetId}\" {sourceArg} -d \"{targetDir}\" --accept-package-agreements --accept-source-agreements";
            var psResult = await _psRunner.RunWingetAsync(downloadArgs, cancellationToken, outputProgress);

            // Tự động xóa sạch các file .yaml manifest do winget download sinh ra
            CleanupManifestYamlFiles(targetDir, startTime);

            sw.Stop();
            result.Duration = sw.Elapsed;
            result.ExitCode = psResult.ExitCode;
            result.CompletedAt = DateTime.Now;

            if (psResult.IsSuccess || psResult.ExitCode == 0)
            {
                result.Status = InstallStatus.Success;
                outputProgress?.Report($"✅ Đã tải file cài đặt {app.DisplayName} vào: {targetDir}");
            }
            else
            {
                result.Status = InstallStatus.Failed;
                result.ErrorMessage = string.IsNullOrWhiteSpace(psResult.Error)
                    ? $"Winget download returned exit code {psResult.ExitCode}"
                    : psResult.Error.Trim();
            }
            return result;
        }

        // 2. Regular Install mode
        if (isMsStore && isInteractive)
        {
            outputProgress?.Report($"Đang mở ứng dụng trên Microsoft Store: {app.DisplayName}...");
            try
            {
                Process.Start(new ProcessStartInfo
                {
                    FileName = $"ms-windows-store://pdp/?productid={wingetId}",
                    UseShellExecute = true
                });
                sw.Stop();
                result.Duration = sw.Elapsed;
                result.CompletedAt = DateTime.Now;
                result.Status = InstallStatus.Installing;
                return result;
            }
            catch { }
        }

        outputProgress?.Report($"Downloading and installing {app.DisplayName} via package manager...");

        var modeArgs = isInteractive ? "--interactive" : "--silent --disable-interactivity";
        var wingetArgs = $"install --id \"{wingetId}\" {sourceArg} {modeArgs} --accept-package-agreements --accept-source-agreements";
        var psInstallResult = await _psRunner.RunWingetAsync(wingetArgs, cancellationToken, outputProgress);

        sw.Stop();
        result.Duration = sw.Elapsed;
        result.ExitCode = psInstallResult.ExitCode;
        result.CompletedAt = DateTime.Now;

        if (psInstallResult.IsSuccess
            || psInstallResult.ExitCode == 0
            || psInstallResult.ExitCode == 3010
            || psInstallResult.ExitCode == 1641
            || psInstallResult.ExitCode == unchecked((int)0x8A15002B)
            || psInstallResult.ExitCode == unchecked((int)0x8A150061)
            || psInstallResult.ExitCode == unchecked((int)0x8A15010D))
        {
            if (psInstallResult.ExitCode is unchecked((int)0x8A15002B) or unchecked((int)0x8A150061))
                outputProgress?.Report($"{app.DisplayName} was already installed or is up to date.");
            result.Status = InstallStatus.Installing; // will be updated by verification
        }
        else if (isMsStore)
        {
            // Fallback: nếu winget install gặp lỗi Entra ID/Store policy, mở trực tiếp Microsoft Store
            outputProgress?.Report($"Mở trực tiếp Microsoft Store cho {app.DisplayName} (sử dụng tài khoản đã đăng nhập sẵn)...");
            try
            {
                Process.Start(new ProcessStartInfo
                {
                    FileName = $"ms-windows-store://pdp/?productid={wingetId}",
                    UseShellExecute = true
                });
                result.Status = InstallStatus.Installing;
            }
            catch
            {
                result.Status = InstallStatus.Failed;
                result.ErrorMessage = "Không thể mở Microsoft Store.";
            }
        }
        else if (!cancellationToken.IsCancellationRequested)
        {
            // Fallback: winget install thất bại -> tự động tải file qua winget download rồi chạy file cài đặt trực tiếp
            outputProgress?.Report($"winget install thất bại ({psInstallResult.Error}). Đang chuyển sang tải file cài đặt và chạy trực tiếp...");
            var fallbackResult = await TryDownloadAndRunFallbackAsync(app, wingetId, sourceArg, customInstallPath, isInteractive, outputProgress, cancellationToken);
            if (fallbackResult is not null)
            {
                sw.Stop();
                fallbackResult.Duration = sw.Elapsed;
                fallbackResult.CompletedAt = DateTime.Now;
                return fallbackResult;
            }

            result.Status = InstallStatus.Failed;
            result.ErrorMessage = string.IsNullOrWhiteSpace(psInstallResult.Error)
                ? $"Package manager returned exit code {psInstallResult.ExitCode}"
                : psInstallResult.Error.Trim();
        }
        else
        {
            result.Status = InstallStatus.Failed;
            result.ErrorMessage = "Operation was cancelled.";
        }

        return result;
    }

    private async Task<InstallResult?> TryDownloadAndRunFallbackAsync(
        ApplicationEntry app,
        string wingetId,
        string sourceArg,
        string? customInstallPath,
        bool isInteractive,
        IProgress<string>? outputProgress,
        CancellationToken cancellationToken)
    {
        var tempDownloadDir = Path.Combine(Path.GetTempPath(), $"WinMaster_Winget_{app.Id}");
        try
        {
            if (Directory.Exists(tempDownloadDir))
                Directory.Delete(tempDownloadDir, true);
            Directory.CreateDirectory(tempDownloadDir);

            var startTime = DateTime.Now;
            var downloadArgs = $"download --id \"{wingetId}\" {sourceArg} -d \"{tempDownloadDir}\" --accept-package-agreements --accept-source-agreements";
            var dlResult = await _psRunner.RunWingetAsync(downloadArgs, cancellationToken, outputProgress);

            CleanupManifestYamlFiles(tempDownloadDir, startTime);

            if (!dlResult.IsSuccess && dlResult.ExitCode != 0)
                return null;

            var installerFile = Directory.GetFiles(tempDownloadDir, "*.*", SearchOption.AllDirectories)
                .Where(f =>
                {
                    var ext = Path.GetExtension(f).ToLowerInvariant();
                    return ext is ".exe" or ".msi" or ".msix" or ".msixbundle" or ".appinstaller" or ".zip";
                })
                .OrderByDescending(f => new FileInfo(f).Length)
                .FirstOrDefault();

            if (string.IsNullOrEmpty(installerFile) || !File.Exists(installerFile))
                return null;

            outputProgress?.Report($"Đã tải {Path.GetFileName(installerFile)}. Đang khởi chạy trình cài đặt...");
            var result = new InstallResult
            {
                ApplicationId = app.Id,
                ApplicationName = app.DisplayName
            };
            var category = FileSystemHelper.GetFileCategory(installerFile);
            return await DirectInstaller.RunInstallerFile(installerFile, category, app, result, customInstallPath, isInteractive, outputProgress, cancellationToken);
        }
        catch
        {
            return null;
        }
    }

    /// <summary>
    /// Xóa các file .yaml manifest do Microsoft Winget tự động xuất ra khi tải gói,
    /// giữ cho thư mục tải về chỉ còn file cài đặt (.exe / .msi) sạch sẽ.
    /// </summary>
    private static void CleanupManifestYamlFiles(string targetDir, DateTime startTime)
    {
        try
        {
            if (!Directory.Exists(targetDir)) return;

            var threshold = startTime.AddSeconds(-10);
            var patterns = new[] { "*.yaml", "*.yml" };

            foreach (var pattern in patterns)
            {
                var files = Directory.GetFiles(targetDir, pattern, SearchOption.TopDirectoryOnly);
                foreach (var file in files)
                {
                    try
                    {
                        var info = new FileInfo(file);
                        if (info.LastWriteTime >= threshold || info.CreationTime >= threshold ||
                            info.Name.Contains("_inno_") || info.Name.Contains("_exe_") ||
                            info.Name.Contains("_User_") || info.Name.Contains("_Machine_"))
                        {
                            File.Delete(file);
                        }
                    }
                    catch
                    {
                        // File có thể đang bị tiến trình khác giữ khóa
                    }
                }
            }
        }
        catch
        {
        }
    }
}
