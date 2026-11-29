use std::fs::OpenOptions;
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::Mutex;

const CREATE_NEW_CONSOLE: u32 = 0x00000010;

pub struct LogService {
    log_path: PathBuf,
    viewer_proc: Mutex<Option<Child>>,
}

impl LogService {
    pub fn new() -> Self {
        let log_path = std::env::temp_dir().join("winmaster_live.log");
        let _ = std::fs::write(&log_path, "");
        Self {
            log_path,
            viewer_proc: Mutex::new(None),
        }
    }

    pub fn clear(&self) {
        let _ = std::fs::write(&self.log_path, "");
    }

    pub fn log(&self, level: &str, msg: &str) {
        if let Ok(mut f) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log_path)
        {
            let _ = writeln!(f, "[{}] {}", level, msg);
        }
    }

    pub fn open_powershell_window(&self) {
        let mut guard = self.viewer_proc.lock().unwrap();
        if let Some(child) = guard.as_mut() {
            if let Ok(None) = child.try_wait() {
                return; // Already open
            }
        }

        let pid = std::process::id();
        let path_str = self.log_path.to_string_lossy().replace('\'', "''");
        let ps_script = format!(
            "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; \
             $Host.UI.RawUI.WindowTitle = 'WinMaster v2.0.0 — Live Activity Log'; \
             Write-Host '=== WinMaster Live Log ===' -ForegroundColor Cyan; \
             $p = '{path_str}'; \
             $pos = 0; \
             while (Get-Process -Id {pid} -ErrorAction SilentlyContinue) {{ \
                 if (Test-Path $p) {{ \
                     $fs = [System.IO.File]::Open($p, 'Open', 'Read', 'ReadWrite'); \
                     if ($fs.Length -lt $pos) {{ $pos = 0 }}; \
                     $fs.Seek($pos, 'Begin') | Out-Null; \
                     $sr = New-Object System.IO.StreamReader($fs, [System.Text.Encoding]::UTF8); \
                     while (-not $sr.EndOfStream) {{ \
                         $line = $sr.ReadLine(); \
                         if ($line -match '^\\[ERROR\\]') {{ Write-Host $line -ForegroundColor Red }} \
                         elseif ($line -match '^\\[OK\\]') {{ Write-Host $line -ForegroundColor Green }} \
                         elseif ($line -match '^\\[WARN\\]') {{ Write-Host $line -ForegroundColor Yellow }} \
                         else {{ Write-Host $line -ForegroundColor Gray }} \
                     }} \
                     $pos = $fs.Position; \
                     $sr.Close(); $fs.Close(); \
                 }} \
                 Start-Sleep -Milliseconds 250; \
             }}"
        );

        if let Ok(child) = Command::new("powershell.exe")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps_script])
            .creation_flags(CREATE_NEW_CONSOLE)
            .spawn()
        {
            *guard = Some(child);
        }
    }

    pub fn close_powershell_window(&self) {
        if let Ok(mut guard) = self.viewer_proc.lock() {
            if let Some(mut child) = guard.take() {
                let _ = child.kill();
            }
        }
    }
}

impl Drop for LogService {
    fn drop(&mut self) {
        self.close_powershell_window();
    }
}
