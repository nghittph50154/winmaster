use std::fs::{self, File};
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use futures_util::StreamExt;
use regex::Regex;
use reqwest::header::CONTENT_DISPOSITION;
use winreg::enums::*;
use winreg::RegKey;

use crate::logger::LogService;
use crate::models::{ApplicationEntry, InstallMode};

const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct AppOutcome {
    pub app_id: String,
    pub app_name: String,
    pub success: bool,
    pub skipped: bool,
    pub message: String,
}

fn is_winget_success_code(code: i32) -> bool {
    code == 0
        || code == 3010
        || code == 1641
        || code == 0x8A15002Bu32 as i32
        || code == 0x8A150061u32 as i32
        || code == 0x8A15010Du32 as i32
}

fn is_exe_success_code(code: i32) -> bool {
    code == 0 || code == 3010 || code == 1641
}

static WINGET_READY: AtomicBool = AtomicBool::new(false);

fn can_execute_winget(exe: &str) -> bool {
    std::process::Command::new(exe)
        .arg("--version")
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn find_working_winget_exe() -> Option<String> {
    if let Some(local) = dirs::data_local_dir() {
        let standalone = local.join("WinMaster").join("winget").join("winget.exe");
        if standalone.exists() {
            let s = standalone.to_string_lossy().to_string();
            if can_execute_winget(&s) {
                return Some(s);
            }
        }
        let alias = local.join("Microsoft").join("WindowsApps").join("winget.exe");
        if alias.exists() {
            let s = alias.to_string_lossy().to_string();
            if can_execute_winget(&s) {
                return Some(s);
            }
        }
    }
    if can_execute_winget("winget") {
        return Some("winget".to_string());
    }
    None
}

async fn ensure_winget_installed(
    cancel: &Arc<AtomicBool>,
    logger: &LogService,
    on_status: &(dyn Fn(&str) + Send + Sync),
) -> Result<String, String> {
    if WINGET_READY.load(Ordering::Relaxed) {
        if let Some(exe) = find_working_winget_exe() {
            return Ok(exe);
        }
    }

    if let Some(exe) = find_working_winget_exe() {
        WINGET_READY.store(true, Ordering::Relaxed);
        return Ok(exe);
    }

    if cancel.load(Ordering::Relaxed) {
        return Err("Đã hủy bởi người dùng.".into());
    }

    on_status("⚡ WinGet chưa sẵn sàng. Đang tự động cài đặt WinGet...");
    logger.log("WARN", "WinGet chưa có sẵn hoặc bị lỗi (1920). Đang tự động cài đặt WinGet...");

    // Step 1: Repair-WinGetPackageManager / Register existing Appx
    let ps_repair = r#"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12 -bor [Net.SecurityProtocolType]::Tls13
try {
    Get-AppxPackage -AllUsers *DesktopAppInstaller* -ErrorAction SilentlyContinue | ForEach-Object {
        Add-AppxPackage -DisableDevelopmentMode -Register "$($_.InstallLocation)\AppxManifest.xml" -ErrorAction SilentlyContinue
    }
} catch {}
try {
    Install-PackageProvider -Name NuGet -Force -Confirm:$false -ErrorAction SilentlyContinue | Out-Null
    Install-Module -Name Microsoft.WinGet.Client -Force -Confirm:$false -ErrorAction SilentlyContinue | Out-Null
    Repair-WinGetPackageManager -AllUsers -ErrorAction SilentlyContinue | Out-Null
} catch {}
"#;
    let _ = tokio::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", ps_repair])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .await;

    if let Some(exe) = find_working_winget_exe() {
        logger.log("OK", "Kích hoạt WinGet thành công!");
        WINGET_READY.store(true, Ordering::Relaxed);
        return Ok(exe);
    }

    if cancel.load(Ordering::Relaxed) {
        return Err("Đã hủy bởi người dùng.".into());
    }

    // Step 2: Download VCLibs + Official WinGet msixbundle & install/extract standalone
    on_status("Đang tải WinGet chính thức từ Microsoft...");
    logger.log("INFO", "Đang tải Microsoft.DesktopAppInstaller và VCLibs từ Microsoft...");

    let ps_install = r#"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12 -bor [Net.SecurityProtocolType]::Tls13
$ProgressPreference = 'SilentlyContinue'
try {
    $vclibs = "$env:TEMP\Microsoft.VCLibs.x64.14.00.Desktop.appx"
    Invoke-WebRequest -Uri "https://aka.ms/Microsoft.VCLibs.x64.14.00.Desktop.appx" -OutFile $vclibs -UseBasicParsing -ErrorAction SilentlyContinue
    if (Test-Path $vclibs) {
        Add-AppxPackage -Path $vclibs -ErrorAction SilentlyContinue
        Remove-Item $vclibs -Force -ErrorAction SilentlyContinue
    }
} catch {}
try {
    $bundle = "$env:TEMP\Microsoft.DesktopAppInstaller.msixbundle"
    Invoke-WebRequest -Uri "https://github.com/microsoft/winget-cli/releases/latest/download/Microsoft.DesktopAppInstaller_8wekyb3d8bbwe.msixbundle" -OutFile $bundle -UseBasicParsing
    if (Test-Path $bundle) {
        try { Add-AppxPackage -Path $bundle -ForceApplicationShutdown -ErrorAction Stop } catch {}
        Add-Type -AssemblyName System.IO.Compression.FileSystem -ErrorAction SilentlyContinue
        $zip = [System.IO.Compression.ZipFile]::OpenRead($bundle)
        $x64 = $zip.Entries | Where-Object { $_.Name -like "*x64.msix" } | Select-Object -First 1
        if ($x64) {
            $tempMsix = "$env:TEMP\AppInstaller_x64.msix"
            [System.IO.Compression.ZipFileExtensions]::ExtractToFile($x64, $tempMsix, $true)
            $zip.Dispose()
            $wingetDir = "$env:LOCALAPPDATA\WinMaster\winget"
            if (-not (Test-Path $wingetDir)) { New-Item -ItemType Directory -Path $wingetDir -Force | Out-Null }
            [System.IO.Compression.ZipFile]::ExtractToDirectory($tempMsix, $wingetDir, $true)
            Remove-Item $tempMsix -Force -ErrorAction SilentlyContinue
            Get-ChildItem -Path $wingetDir -Recurse | Unblock-File -ErrorAction SilentlyContinue
        } else {
            $zip.Dispose()
        }
        Remove-Item $bundle -Force -ErrorAction SilentlyContinue
    }
} catch {}
"#;
    let _ = tokio::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", ps_install])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .await;

    if let Some(exe) = find_working_winget_exe() {
        logger.log("OK", "Cài đặt WinGet thành công!");
        WINGET_READY.store(true, Ordering::Relaxed);
        return Ok(exe);
    }

    Err("Không thể tự động cài đặt WinGet trên bản Windows này (AtomOS/LTSC). Hãy thử ứng dụng tải trực tiếp hoặc cài App Installer từ Microsoft Store.".into())
}

fn cleanup_yaml_manifests(dir: &Path) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                if ext.eq_ignore_ascii_case("yaml") || ext.eq_ignore_ascii_case("yml") {
                    let _ = fs::remove_file(path);
                }
            }
        }
    }
}

fn open_ms_store(product_id: &str) -> Result<(), String> {
    let uri = format!("ms-windows-store://pdp/?productid={product_id}");
    std::process::Command::new("cmd.exe")
        .args(["/c", "start", "", &uri])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Không thể mở Microsoft Store: {e}"))?;
    Ok(())
}

async fn run_winget_cmd(
    args: &[String],
    cancel: &Arc<AtomicBool>,
    logger: &LogService,
    on_status: &(dyn Fn(&str) + Send + Sync),
) -> Result<(i32, String), String> {
    use tokio::io::AsyncReadExt;

    if cancel.load(Ordering::Relaxed) {
        return Err("Đã hủy bởi người dùng.".into());
    }

    let winget = ensure_winget_installed(cancel, logger, on_status).await?;
    let mut cmd = tokio::process::Command::new(&winget);
    cmd.args(args);
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Không thể chạy winget ({winget}): {e}"))?;

    let mut stdout = child.stdout.take();
    let mut stderr = child.stderr.take();

    let mut captured = String::new();
    let mut buf = [0u8; 2048];
    let mut line_buf = String::new();
    let mut last_log = std::time::Instant::now();

    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill().await;
            return Err("Đã hủy bởi người dùng.".into());
        }

        if let Some(ref mut out_stream) = stdout {
            tokio::select! {
                read_res = out_stream.read(&mut buf) => {
                    match read_res {
                        Ok(0) => break,
                        Ok(n) => {
                            let chunk = String::from_utf8_lossy(&buf[..n]);
                            captured.push_str(&chunk);
                            for ch in chunk.chars() {
                                if ch == '\r' || ch == '\n' {
                                    let trimmed = line_buf.trim();
                                    if trimmed.len() > 2 && !trimmed.chars().all(|c| matches!(c, '-' | '\\' | '|' | '/' | ' ')) {
                                        if last_log.elapsed().as_millis() >= 350 || !trimmed.contains('%') {
                                            last_log = std::time::Instant::now();
                                            logger.log("INFO", trimmed);
                                            on_status(trimmed);
                                        }
                                    }
                                    line_buf.clear();
                                } else {
                                    line_buf.push(ch);
                                }
                            }
                        }
                        Err(_) => break,
                    }
                }
                _ = tokio::time::sleep(std::time::Duration::from_millis(200)) => {}
            }
        } else {
            break;
        }
    }

    if let Some(mut err_stream) = stderr.take() {
        let mut err_bytes = Vec::new();
        let _ = err_stream.read_to_end(&mut err_bytes).await;
        if !err_bytes.is_empty() {
            let err_str = String::from_utf8_lossy(&err_bytes).trim().to_string();
            if !err_str.is_empty() {
                logger.log("WARN", &err_str);
                captured.push('\n');
                captured.push_str(&err_str);
            }
        }
    }

    let status = child
        .wait()
        .await
        .map_err(|e| format!("Lỗi chờ tiến trình winget: {e}"))?;

    Ok((status.code().unwrap_or(-1), captured))
}

fn resolve_silent_exe_args(file_path: &Path, app: &ApplicationEntry) -> String {
    if let Some(ref custom) = app.installer.silent_args {
        if !custom.trim().is_empty() {
            return custom.clone();
        }
    }

    let fname = file_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_lowercase();

    if fname.starts_with("python-") || app.id.starts_with("python") {
        return "/quiet InstallAllUsers=1 PrependPath=1".into();
    }
    if fname.contains("vmware") || app.id == "vmware" {
        return "/s /v\"/qn EULAS_AGREED=1 AUTOSOFTWAREUPDATE=0 DATACOLLECTION=0 REBOOT=ReallySuppress\"".into();
    }
    if fname.contains("ultraviewer") || app.id == "ultraviewer" {
        return "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART".into();
    }

    "/S".into()
}

fn escape_ps_single(s: &str) -> String {
    s.replace('\'', "''")
}

async fn run_process_elevated(
    executable: &str,
    arguments: &str,
    working_dir: &Path,
    is_interactive: bool,
    cancel: &Arc<AtomicBool>,
) -> Result<i32, String> {
    if cancel.load(Ordering::Relaxed) {
        return Err("Đã hủy bởi người dùng.".into());
    }

    let exe_esc = escape_ps_single(executable);
    let wd_esc = escape_ps_single(&working_dir.to_string_lossy());
    let win_style = if is_interactive { "Normal" } else { "Hidden" };

    let arg_part = if arguments.trim().is_empty() {
        String::new()
    } else {
        let a_esc = escape_ps_single(arguments);
        format!("-ArgumentList '{a_esc}'")
    };

    let ps_cmd = format!(
        "try {{ \
            $p = Start-Process -FilePath '{exe_esc}' {arg_part} -WorkingDirectory '{wd_esc}' -WindowStyle {win_style} -Wait -PassThru -ErrorAction Stop; \
            exit $p.ExitCode \
        }} catch {{ \
            Write-Error $_.Exception.Message; \
            exit -1 \
        }}"
    );

    let mut child = tokio::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps_cmd])
        .creation_flags(CREATE_NO_WINDOW)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("Không thể khởi chạy trình cài đặt: {e}"))?;

    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill().await;
            return Err("Đã hủy bởi người dùng.".into());
        }
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => tokio::time::sleep(std::time::Duration::from_millis(200)).await,
            Err(e) => return Err(format!("Lỗi tiến trình cài đặt: {e}")),
        }
    }

    let output = child
        .wait_with_output()
        .await
        .map_err(|e| format!("Lỗi đọc kết quả trình cài đặt: {e}"))?;

    let code = output.status.code().unwrap_or(-1);
    if code == -1 {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if err.contains("canceled by the user") || err.contains("1223") {
            return Err("Người dùng đã hủy cấp quyền Administrator (UAC).".into());
        }
        if !err.is_empty() {
            return Err(err);
        }
    }
    Ok(code)
}

async fn run_installer_file(
    file_path: &Path,
    app: &ApplicationEntry,
    target_dir: &Path,
    is_interactive: bool,
    cancel: &Arc<AtomicBool>,
    logger: &LogService,
    on_status: &(dyn Fn(&str) + Send + Sync),
) -> Result<String, String> {
    let ext = file_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    // 1. AppInstaller / MSIX
    if ext == "appinstaller" || ext == "msix" || ext == "msixbundle" {
        on_status(&format!("Đang cài gói {}...", file_path.file_name().unwrap_or_default().to_string_lossy()));
        let fp = escape_ps_single(&file_path.to_string_lossy());
        if !is_interactive {
            let ps_cmd = if ext == "appinstaller" {
                format!("Add-AppxPackage -AppInstallerFile '{fp}'")
            } else {
                format!("Add-AppxPackage -Path '{fp}'")
            };
            let out = tokio::process::Command::new("powershell.exe")
                .args(["-NoProfile", "-NonInteractive", "-Command", &ps_cmd])
                .creation_flags(CREATE_NO_WINDOW)
                .output()
                .await
                .map_err(|e| e.to_string())?;
            if out.status.success() {
                return Ok("Đã cài đặt gói AppInstaller".into());
            }
        }
        std::process::Command::new("cmd.exe")
            .args(["/c", "start", "", &file_path.to_string_lossy()])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Không thể mở App Installer: {e}"))?;
        return Ok("Đã mở Windows App Installer".into());
    }

    // 2. ZIP Archive
    if ext == "zip" {
        let stem = file_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(&app.id);
        let extract_dir = target_dir.join(stem);
        on_status(&format!("Đang giải nén {}...", stem));
        logger.log("INFO", &format!("Extracting to {}", extract_dir.display()));

        if extract_dir.exists() {
            let _ = fs::remove_dir_all(&extract_dir);
        }

        let file = File::open(file_path).map_err(|e| format!("Lỗi mở file zip: {e}"))?;
        let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("Lỗi đọc zip: {e}"))?;
        archive
            .extract(&extract_dir)
            .map_err(|e| format!("Lỗi giải nén zip: {e}"))?;

        let mut exe_files = Vec::new();
        collect_exes(&extract_dir, &mut exe_files);

        // Find setup/installer exe
        let setup_exe = exe_files.iter().find(|p| {
            let name = p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase();
            name == "setup"
                || name == "installer"
                || name == "install"
                || name.ends_with("_setup")
                || name.ends_with("-setup")
                || name.ends_with("_install")
                || name.ends_with("-installer")
        });

        if let Some(setup) = setup_exe {
            on_status(&format!("Đang chạy {}...", setup.file_name().unwrap_or_default().to_string_lossy()));
            return run_exe_or_msi(setup, app, is_interactive, cancel, logger, on_status).await;
        }

        // Portable app detection (e.g. EVKey, CapCut)
        let target_exec_stem = app
            .verification
            .executable_name
            .as_deref()
            .and_then(|n| Path::new(n).file_stem()?.to_str())
            .unwrap_or("")
            .to_lowercase();

        let main_app = exe_files.iter().find(|p| {
            let name = p
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase();
            name == "capcut"
                || name == app.display_name.replace(' ', "").to_lowercase()
                || name == app.id.replace('-', "").to_lowercase()
                || (!target_exec_stem.is_empty() && name == target_exec_stem)
        });

        if let Some(main_exe) = main_app {
            let final_dir = if let Some(local) = dirs::data_local_dir() {
                let dest = local.join("Programs").join(&app.display_name);
                if dest.exists() {
                    let _ = fs::remove_dir_all(&dest);
                }
                if fs::create_dir_all(dest.parent().unwrap()).is_ok()
                    && fs::rename(&extract_dir, &dest).is_ok()
                {
                    dest
                } else {
                    extract_dir.clone()
                }
            } else {
                extract_dir.clone()
            };

            let mut moved_exes = Vec::new();
            collect_exes(&final_dir, &mut moved_exes);
            let final_exe = moved_exes
                .iter()
                .find(|p| p.file_name() == main_exe.file_name())
                .cloned()
                .unwrap_or_else(|| main_exe.clone());

            create_desktop_shortcut(&app.display_name, &final_exe);

            if is_interactive {
                let _ = std::process::Command::new(&final_exe)
                    .current_dir(final_exe.parent().unwrap_or(&final_dir))
                    .spawn();
            }

            return Ok(format!("Đã cài portable vào {}", final_dir.display()));
        }

        return Ok(format!("Đã giải nén vào {}", extract_dir.display()));
    }

    // 3. EXE / MSI
    run_exe_or_msi(file_path, app, is_interactive, cancel, logger, on_status).await
}

async fn run_exe_or_msi(
    file_path: &Path,
    app: &ApplicationEntry,
    is_interactive: bool,
    cancel: &Arc<AtomicBool>,
    logger: &LogService,
    on_status: &(dyn Fn(&str) + Send + Sync),
) -> Result<String, String> {
    let ext = file_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    let working_dir = file_path
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(std::env::temp_dir);

    let is_msi = ext == "msi";
    let (executable, initial_args) = if is_msi {
        let args = if is_interactive {
            format!("/i \"{}\"", file_path.to_string_lossy())
        } else {
            format!("/i \"{}\" /quiet /norestart", file_path.to_string_lossy())
        };
        ("msiexec.exe".to_string(), args)
    } else {
        let args = if is_interactive {
            String::new()
        } else {
            resolve_silent_exe_args(file_path, app)
        };
        (file_path.to_string_lossy().to_string(), args)
    };

    on_status(&format!(
        "{} {}...",
        if is_interactive { "Đang mở Setup" } else { "Đang cài tự động" },
        app.display_name
    ));

    let mut code = run_process_elevated(&executable, &initial_args, &working_dir, is_interactive, cancel).await?;

    // Retry common silent flags if default "/S" failed
    if !is_interactive
        && !is_msi
        && !is_exe_success_code(code)
        && initial_args == "/S"
        && app.installer.silent_args.is_none()
        && !cancel.load(Ordering::Relaxed)
    {
        for fallback in ["/VERYSILENT /SUPPRESSMSGBOXES /NORESTART", "/quiet /norestart"] {
            logger.log("WARN", &format!("Thử lại {} với tham số {}", app.display_name, fallback));
            code = run_process_elevated(&executable, fallback, &working_dir, false, cancel).await?;
            if is_exe_success_code(code) {
                break;
            }
        }
    }

    if is_exe_success_code(code) {
        Ok(if code == 3010 || code == 1641 {
            "Cài đặt xong (cần khởi động lại)".into()
        } else {
            "Cài đặt thành công".into()
        })
    } else {
        Err(format!("Trình cài đặt thoát với mã lỗi {code}"))
    }
}

fn collect_exes(dir: &Path, out: &mut Vec<PathBuf>) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                collect_exes(&p, out);
            } else if p
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("exe"))
                .unwrap_or(false)
            {
                out.push(p);
            }
        }
    }
}

fn create_desktop_shortcut(name: &str, target: &Path) {
    if let Some(desktop) = dirs::desktop_dir() {
        let lnk = desktop.join(format!("{name}.lnk"));
        let lnk_esc = escape_ps_single(&lnk.to_string_lossy());
        let tgt_esc = escape_ps_single(&target.to_string_lossy());
        let wd_esc = escape_ps_single(
            &target
                .parent()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_default(),
        );
        let cmd = format!(
            "$ws = New-Object -ComObject WScript.Shell; \
             $s = $ws.CreateShortcut('{lnk_esc}'); \
             $s.TargetPath = '{tgt_esc}'; \
             $s.WorkingDirectory = '{wd_esc}'; \
             $s.Save()"
        );
        let _ = std::process::Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", &cmd])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }
}

fn convert_google_drive_url(url: &str) -> String {
    if !url.contains("drive.google.com") && !url.contains("docs.google.com") {
        return url.to_string();
    }
    let re1 = Regex::new(r"/file/d/([a-zA-Z0-9_-]+)").unwrap();
    if let Some(cap) = re1.captures(url) {
        return format!("https://drive.google.com/uc?export=download&id={}", &cap[1]);
    }
    let re2 = Regex::new(r"[?&]id=([a-zA-Z0-9_-]+)").unwrap();
    if let Some(cap) = re2.captures(url) {
        return format!("https://drive.google.com/uc?export=download&id={}", &cap[1]);
    }
    url.to_string()
}

async fn download_direct_file(
    raw_url: &str,
    app: &ApplicationEntry,
    target_dir: &Path,
    cancel: &Arc<AtomicBool>,
    on_status: &(dyn Fn(&str) + Send + Sync),
) -> Result<PathBuf, String> {
    let url = convert_google_drive_url(raw_url);
    let client = reqwest::Client::builder()
        .cookie_store(true)
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36")
        .build()
        .map_err(|e| format!("Lỗi HTTP client: {e}"))?;

    on_status(&format!("Đang kết nối tải {}...", app.display_name));

    let mut resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Lỗi tải xuống: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Máy chủ trả về lỗi HTTP {}", resp.status()));
    }

    let mut resolved_name: Option<String> = None;

    // Handle Google Drive large-file HTML confirmation page
    let is_html = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.contains("text/html"))
        .unwrap_or(false);

    if is_html {
        let html = resp.text().await.map_err(|e| format!("Lỗi đọc trang xác nhận: {e}"))?;
        let name_re = Regex::new(r#"<span class="uc-name-size"><a [^>]+>([^<]+)</a>"#).unwrap();
        if let Some(cap) = name_re.captures(&html) {
            resolved_name = Some(cap[1].trim().to_string());
        }

        let form_re = Regex::new(r#"<form[^>]+action="([^"]+)""#).unwrap();
        if let Some(fcap) = form_re.captures(&html) {
            let action = &fcap[1];
            let inp_re = Regex::new(r#"<input[^>]+type="hidden"[^>]+name="([^"]+)"[^>]+value="([^"]*)""#).unwrap();
            let mut params = Vec::new();
            for icap in inp_re.captures_iter(&html) {
                params.push(format!("{}={}", &icap[1], &icap[2]));
            }
            let confirm_url = format!("{action}?{}", params.join("&"));
            on_status(&format!("Đang xác nhận tải {}...", app.display_name));
            resp = client
                .get(&confirm_url)
                .send()
                .await
                .map_err(|e| format!("Lỗi tải xác nhận: {e}"))?;
            if !resp.status().is_success() {
                return Err(format!("Lỗi xác nhận HTTP {}", resp.status()));
            }
        } else {
            return Err("Link tải trả về trang HTML thay vì file cài đặt.".into());
        }
    }

    // Resolve filename
    if let Some(cd) = resp.headers().get(CONTENT_DISPOSITION).and_then(|v| v.to_str().ok()) {
        let cd_re = Regex::new(r#"filename\*?=(?:UTF-8'')?"?([^";\r\n]+)"?"#).unwrap();
        if let Some(cap) = cd_re.captures(cd) {
            resolved_name = Some(cap[1].trim().trim_matches('"').to_string());
        }
    }

    if resolved_name.as_deref().map(|s| Path::new(s).extension().is_none()).unwrap_or(true) {
        if let Some(seg) = resp.url().path_segments().and_then(|mut s| s.next_back()) {
            if !seg.is_empty() && Path::new(seg).extension().is_some() {
                resolved_name = Some(seg.to_string());
            }
        }
    }

    let mut filename = resolved_name.unwrap_or_else(|| format!("{}-installer.exe", app.id));
    for c in ['<', '>', ':', '"', '/', '\\', '|', '?', '*'] {
        filename = filename.replace(c, "_");
    }
    if Path::new(&filename).extension().is_none() {
        filename.push_str(".exe");
    }

    let _ = fs::create_dir_all(target_dir);
    let dest_path = target_dir.join(&filename);
    let total = resp.content_length();

    let mut file = File::create(&dest_path).map_err(|e| format!("Không thể tạo file {}: {e}", dest_path.display()))?;
    let mut stream = resp.bytes_stream();
    let mut downloaded: u64 = 0;
    let mut last_tick = std::time::Instant::now();

    while let Some(chunk) = stream.next().await {
        if cancel.load(Ordering::Relaxed) {
            drop(file);
            let _ = fs::remove_file(&dest_path);
            return Err("Đã hủy tải xuống.".into());
        }
        let bytes = chunk.map_err(|e| format!("Lỗi stream tải file: {e}"))?;
        file.write_all(&bytes).map_err(|e| format!("Lỗi ghi file: {e}"))?;
        downloaded += bytes.len() as u64;

        if last_tick.elapsed().as_millis() >= 600 {
            last_tick = std::time::Instant::now();
            let mb = downloaded as f64 / (1024.0 * 1024.0);
            if let Some(tot) = total.filter(|&t| t > 0) {
                let tot_mb = tot as f64 / (1024.0 * 1024.0);
                let pct = (downloaded * 100 / tot) as u64;
                on_status(&format!("Đang tải {}: {:.1}/{:.1} MB ({}%)", filename, mb, tot_mb, pct));
            } else {
                on_status(&format!("Đang tải {}: {:.1} MB", filename, mb));
            }
        }
    }

    Ok(dest_path)
}

fn verify_installed(app: &ApplicationEntry) -> bool {
    for strat in &app.verification.strategies {
        match strat.to_lowercase().as_str() {
            "registry" => {
                if let Some(ref key) = app.verification.registry_key {
                    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
                    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
                    if let Some(sub) = key.strip_prefix("HKLM:\\") {
                        if hklm.open_subkey(sub).is_ok() {
                            return true;
                        }
                    } else if let Some(sub) = key.strip_prefix("HKCU:\\") {
                        if hkcu.open_subkey(sub).is_ok() {
                            return true;
                        }
                    }
                }
            }
            "executable" => {
                if let Some(ref exec_name) = app.verification.executable_name {
                    let mut roots = Vec::new();
                    if let Ok(pf) = std::env::var("ProgramFiles") {
                        roots.push(PathBuf::from(pf));
                    }
                    if let Ok(pf86) = std::env::var("ProgramFiles(x86)") {
                        roots.push(PathBuf::from(pf86));
                    }
                    if let Some(local) = dirs::data_local_dir() {
                        roots.push(local.join("Programs"));
                    }
                    for root in roots {
                        if let Ok(entries) = fs::read_dir(&root) {
                            for e in entries.flatten() {
                                let p = e.path();
                                if p.is_dir() && p.join(exec_name).exists() {
                                    return true;
                                }
                            }
                        }
                    }
                }
            }
            _ => {}
        }
    }
    false
}

pub async fn install_single_app(
    app: &ApplicationEntry,
    mode: InstallMode,
    target_dir: &Path,
    cancel: &Arc<AtomicBool>,
    logger: &LogService,
    on_status: &(dyn Fn(&str) + Send + Sync),
) -> AppOutcome {
    if cancel.load(Ordering::Relaxed) {
        return AppOutcome {
            app_id: app.id.clone(),
            app_name: app.display_name.clone(),
            success: false,
            skipped: true,
            message: "Đã hủy".into(),
        };
    }

    let is_interactive = mode == InstallMode::Interactive;
    let is_download_only = mode == InstallMode::DownloadOnly;
    let itype = app.installer.installer_type.to_lowercase();

    logger.log("INFO", &format!("Bắt đầu xử lý {} ({})", app.display_name, itype));

    let res: Result<String, String> = match itype.as_str() {
        "winget" | "store" => {
            let raw_id = app
                .installer
                .winget_id
                .as_deref()
                .or(app.installer.store_id.as_deref())
                .unwrap_or("");
            if raw_id.is_empty() {
                Err("Thiếu wingetId / storeId trong cấu hình.".into())
            } else {
                let is_msstore = app
                    .installer
                    .source
                    .as_deref()
                    .map(|s| s.eq_ignore_ascii_case("msstore"))
                    .unwrap_or(false)
                    || itype == "store"
                    || raw_id.to_lowercase().starts_with("msstore:");

                let winget_id = raw_id
                    .strip_prefix("msstore:")
                    .or_else(|| raw_id.strip_prefix("MSSTORE:"))
                    .unwrap_or(raw_id);

                if is_download_only {
                    if is_msstore {
                        match open_ms_store(winget_id) {
                            Ok(()) => Ok("Đã mở Microsoft Store".into()),
                            Err(e) => Err(e),
                        }
                    } else {
                        on_status(&format!("Đang tải {} qua winget...", app.display_name));
                        let _ = fs::create_dir_all(target_dir);
                        let mut args = vec![
                            "download".into(),
                            "--id".into(),
                            winget_id.into(),
                        ];
                        if is_msstore {
                            args.push("--source".into());
                            args.push("msstore".into());
                        }
                        args.extend([
                            "-d".into(),
                            target_dir.to_string_lossy().to_string(),
                            "--accept-package-agreements".into(),
                            "--accept-source-agreements".into(),
                        ]);

                        match run_winget_cmd(&args, cancel, logger, on_status).await {
                            Ok((code, out)) => {
                                cleanup_yaml_manifests(target_dir);
                                if code == 0 {
                                    Ok(format!("Đã tải vào {}", target_dir.display()))
                                } else {
                                    Err(format!("winget download lỗi ({code}): {}", out.lines().last().unwrap_or("")))
                                }
                            }
                            Err(e) => Err(e),
                        }
                    }
                } else if is_msstore && is_interactive {
                    match open_ms_store(winget_id) {
                        Ok(()) => Ok("Đã mở Microsoft Store".into()),
                        Err(e) => Err(e),
                    }
                } else {
                    on_status(&format!(
                        "{} {}...",
                        if is_interactive { "Đang mở Setup" } else { "Đang cài tự động" },
                        app.display_name
                    ));
                    let mut args = vec![
                        "install".into(),
                        "--id".into(),
                        winget_id.into(),
                    ];
                    if is_msstore {
                        args.push("--source".into());
                        args.push("msstore".into());
                    }
                    if is_interactive {
                        args.push("--interactive".into());
                    } else {
                        args.push("--silent".into());
                        args.push("--disable-interactivity".into());
                    }
                    args.extend([
                        "--accept-package-agreements".into(),
                        "--accept-source-agreements".into(),
                    ]);

                    match run_winget_cmd(&args, cancel, logger, on_status).await {
                        Ok((code, _)) if is_winget_success_code(code) => {
                            let _ = verify_installed(app);
                            Ok("Đã cài đặt thành công".into())
                        }
                        Ok((code, out)) => {
                            let user_cancelled = code == 0x8A15010Cu32 as i32
                                || code == 1602
                                || code == 1223
                                || out.to_lowercase().contains("cancelled");

                            if user_cancelled {
                                Err("Người dùng đã hủy cài đặt.".into())
                            } else if is_msstore {
                                match open_ms_store(winget_id) {
                                    Ok(()) => Ok("Đã mở Microsoft Store".into()),
                                    Err(e) => Err(e),
                                }
                            } else if !cancel.load(Ordering::Relaxed) {
                                // Fallback: winget download + direct installer execution
                                logger.log(
                                    "WARN",
                                    &format!("winget install lỗi ({code}), chuyển sang tải file chạy trực tiếp..."),
                                );
                                on_status(&format!("Tải dự phòng cho {}...", app.display_name));
                                let tmp_dir = std::env::temp_dir().join(format!("WinMaster_Winget_{}", app.id));
                                if tmp_dir.exists() {
                                    let _ = fs::remove_dir_all(&tmp_dir);
                                }
                                let _ = fs::create_dir_all(&tmp_dir);
                                let dl_args = vec![
                                    "download".into(),
                                    "--id".into(),
                                    winget_id.into(),
                                    "-d".into(),
                                    tmp_dir.to_string_lossy().to_string(),
                                    "--accept-package-agreements".into(),
                                    "--accept-source-agreements".into(),
                                ];
                                match run_winget_cmd(&dl_args, cancel, logger, on_status).await {
                                    Ok((0, _)) => {
                                        cleanup_yaml_manifests(&tmp_dir);
                                        let mut found_file: Option<PathBuf> = None;
                                        if let Ok(entries) = fs::read_dir(&tmp_dir) {
                                            for e in entries.flatten() {
                                                let p = e.path();
                                                if p.is_file() {
                                                    found_file = Some(p);
                                                    break;
                                                }
                                            }
                                        }
                                        if let Some(f) = found_file {
                                            run_installer_file(&f, app, target_dir, is_interactive, cancel, logger, on_status).await
                                        } else {
                                            Err(format!("winget install lỗi ({code}): {}", out.lines().last().unwrap_or("")))
                                        }
                                    }
                                    _ => Err(format!("winget install lỗi (0x{:X})", code)),
                                }
                            } else {
                                Err("Đã hủy".into())
                            }
                        }
                        Err(e) => Err(e),
                    }
                }
            }
        }
        "direct" => {
            if let Some(ref url) = app.installer.direct_url {
                match download_direct_file(url, app, target_dir, cancel, on_status).await {
                    Ok(file_path) => {
                        if is_download_only {
                            Ok(format!("Đã tải: {}", file_path.file_name().unwrap_or_default().to_string_lossy()))
                        } else {
                            run_installer_file(&file_path, app, target_dir, is_interactive, cancel, logger, on_status).await
                        }
                    }
                    Err(e) => Err(e),
                }
            } else {
                Err("Thiếu directUrl trong cấu hình.".into())
            }
        }
        "powershell" => {
            if is_download_only {
                Ok("Chế độ chỉ tải file: dùng script PowerShell".into())
            } else if let Some(ref script) = app.installer.power_shell_script {
                let path = Path::new("scripts").join("applications").join(script);
                if !path.exists() {
                    Err(format!("Không tìm thấy script {}", path.display()))
                } else {
                    match tokio::process::Command::new("powershell.exe")
                        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", &path.to_string_lossy()])
                        .creation_flags(CREATE_NO_WINDOW)
                        .output()
                        .await
                    {
                        Ok(out) if out.status.success() => Ok("Cài đặt hoàn tất".into()),
                        Ok(out) => Err(format!("Script thoát với mã {}", out.status.code().unwrap_or(-1))),
                        Err(e) => Err(e.to_string()),
                    }
                }
            } else {
                Err("Thiếu powerShellScript".into())
            }
        }
        _ => Err(format!("Loại trình cài đặt '{itype}' chưa được cấu hình.")),
    };

    match res {
        Ok(msg) => {
            logger.log("OK", &format!("{} — {}", app.display_name, msg));
            AppOutcome {
                app_id: app.id.clone(),
                app_name: app.display_name.clone(),
                success: true,
                skipped: false,
                message: msg,
            }
        }
        Err(err) => {
            logger.log("ERROR", &format!("{} — {}", app.display_name, err));
            AppOutcome {
                app_id: app.id.clone(),
                app_name: app.display_name.clone(),
                success: false,
                skipped: cancel.load(Ordering::Relaxed),
                message: err,
            }
        }
    }
}
