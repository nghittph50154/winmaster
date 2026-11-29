use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

use crate::logger::LogService;
use crate::models::TweakConfig;

const CREATE_NEW_CONSOLE: u32 = 0x00000010;

fn find_idm_local_script() -> Option<PathBuf> {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()));

    let mut candidates = Vec::new();
    if let Some(dir) = exe_dir {
        candidates.push(dir.join("scripts").join("IDM").join("IAS.cmd"));
        candidates.push(dir.join("..").join("..").join("scripts").join("IDM").join("IAS.cmd"));
        candidates.push(dir.join("scripts").join("IDM").join("IAS.ps1"));
        candidates.push(dir.join("..").join("..").join("scripts").join("IDM").join("IAS.ps1"));
    }
    candidates.push(PathBuf::from("scripts/IDM/IAS.cmd"));
    candidates.push(PathBuf::from("scripts/IDM/IAS.ps1"));

    for c in candidates {
        if c.exists() {
            return Some(c);
        }
    }
    None
}

pub fn execute_tweak(tweak: &TweakConfig, logger: &LogService) -> Result<String, String> {
    logger.log("INFO", &format!("Khởi chạy Tweak: {}", tweak.title));

    let cmd_text = if tweak.id == "idm_act" && !tweak.is_online {
        if let Some(script_path) = find_idm_local_script() {
            let work_dir = script_path
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or_else(std::env::temp_dir);

            let ext = script_path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_lowercase();

            if ext == "cmd" || ext == "bat" {
                let path_str = script_path.to_string_lossy().to_string();
                Command::new("cmd.exe")
                    .args(["/c", &format!("\"{}\"", path_str)])
                    .current_dir(&work_dir)
                    .creation_flags(CREATE_NEW_CONSOLE)
                    .spawn()
                    .map_err(|e| format!("Không thể mở CMD: {e}"))?;
            } else {
                Command::new("powershell.exe")
                    .args([
                        "-NoProfile",
                        "-ExecutionPolicy",
                        "Bypass",
                        "-File",
                        &script_path.to_string_lossy(),
                    ])
                    .current_dir(&work_dir)
                    .creation_flags(CREATE_NEW_CONSOLE)
                    .spawn()
                    .map_err(|e| format!("Không thể mở PowerShell: {e}"))?;
            }

            logger.log("OK", &format!("Đã mở {} (Offline)!", tweak.title));
            return Ok(format!("Đã mở {} (Offline)", tweak.title));
        } else {
            return Err("Không tìm thấy thư mục scripts/IDM/IAS.cmd trên máy.".into());
        }
    } else {
        tweak.online_command.clone()
    };

    let temp_dir = std::env::temp_dir();
    let spawn_res = if tweak.shell_type.eq_ignore_ascii_case("cmd") {
        Command::new("cmd.exe")
            .args(["/k", &cmd_text])
            .current_dir(&temp_dir)
            .creation_flags(CREATE_NEW_CONSOLE)
            .spawn()
    } else {
        Command::new("powershell.exe")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &cmd_text])
            .current_dir(&temp_dir)
            .creation_flags(CREATE_NEW_CONSOLE)
            .spawn()
    };

    match spawn_res {
        Ok(_) => {
            logger.log("OK", &format!("Đã khởi chạy {} thành công!", tweak.title));
            Ok(format!("Đã khởi chạy {}", tweak.title))
        }
        Err(e) => {
            let msg = format!("Lỗi khi chạy {}: {e}", tweak.title);
            logger.log("ERROR", &msg);
            Err(msg)
        }
    }
}
