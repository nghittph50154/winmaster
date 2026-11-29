use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct AppRegistryRoot {
    #[serde(default)]
    pub applications: Vec<ApplicationEntry>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
pub struct ApplicationEntry {
    pub id: String,
    pub name: String,
    pub display_name: String,
    pub category: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tags: Vec<String>,
    pub installer: InstallerConfig,
    #[serde(default)]
    pub verification: VerificationConfig,
    #[serde(default)]
    pub requires_admin: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
pub struct InstallerConfig {
    #[serde(rename = "type")]
    pub installer_type: String,
    pub winget_id: Option<String>,
    pub direct_url: Option<String>,
    pub power_shell_script: Option<String>,
    pub source_dir: Option<String>,
    pub expected_pattern: Option<String>,
    pub store_id: Option<String>,
    pub source: Option<String>,
    pub silent_args: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(dead_code)]
pub struct VerificationConfig {
    #[serde(default)]
    pub strategies: Vec<String>,
    pub command: Option<String>,
    pub registry_key: Option<String>,
    pub executable_name: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallMode {
    Silent = 0,
    Interactive = 1,
    DownloadOnly = 2,
}

impl From<i32> for InstallMode {
    fn from(v: i32) -> Self {
        match v {
            1 => InstallMode::Interactive,
            2 => InstallMode::DownloadOnly,
            _ => InstallMode::Silent,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TweakConfig {
    pub id: String,
    pub title: String,
    pub description: String,
    pub online_command: String,
    pub offline_command: Option<String>,
    pub shell_type: String,
    pub show_code: bool,
    pub is_online: bool,
}

pub fn load_applications() -> Vec<ApplicationEntry> {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()));

    let mut candidates = Vec::new();
    if let Some(dir) = exe_dir {
        candidates.push(dir.join("config").join("applications.json"));
        candidates.push(dir.join("..").join("..").join("config").join("applications.json"));
    }
    candidates.push(std::path::PathBuf::from("config/applications.json"));

    for path in candidates {
        if let Ok(content) = std::fs::read_to_string(&path) {
            if let Ok(parsed) = serde_json::from_str::<AppRegistryRoot>(&content) {
                if !parsed.applications.is_empty() {
                    return parsed.applications;
                }
            }
        }
    }

    // Embedded fallback so a standalone WinMaster.exe always works anywhere
    let embedded = include_str!("../config/applications.json");
    serde_json::from_str::<AppRegistryRoot>(embedded)
        .map(|r| r.applications)
        .unwrap_or_default()
}

pub fn default_downloads_dir() -> String {
    dirs::download_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join("Downloads")))
        .unwrap_or_else(|| std::path::PathBuf::from("C:\\Downloads"))
        .to_string_lossy()
        .to_string()
}

pub fn default_tweaks() -> Vec<TweakConfig> {
    vec![
        TweakConfig {
            id: "win_office".into(),
            title: "Windows & Office Activation".into(),
            description: "Chạy script kích hoạt bản quyền Windows và Office qua MAS (Microsoft Activation Scripts).".into(),
            online_command: "powershell iex (irm https://get.activated.win)".into(),
            offline_command: None,
            shell_type: "cmd".into(),
            show_code: true,
            is_online: true,
        },
        TweakConfig {
            id: "winutil".into(),
            title: "WinUtil (Chris Titus Tech)".into(),
            description: "Mở công cụ WinUtil hỗ trợ Tweak, tối ưu hóa hệ thống Windows và cài đặt phần mềm.".into(),
            online_command: "irm \"https://christitus.com/win\" | iex".into(),
            offline_command: None,
            shell_type: "powershell".into(),
            show_code: true,
            is_online: true,
        },
        TweakConfig {
            id: "idm_act".into(),
            title: "IDM Activation (IAS)".into(),
            description: "Kích hoạt và tự động cập nhật bản quyền Internet Download Manager (IDM).".into(),
            online_command: "iwr -useb https://raw.githubusercontent.com/hanmaoye/IDM-Activation-Script/main/IAS.ps1 | iex".into(),
            offline_command: Some("& \".\\scripts\\IDM\\IAS.cmd\"".into()),
            shell_type: "powershell".into(),
            show_code: true,
            is_online: true,
        },
        TweakConfig {
            id: "win11_debloat".into(),
            title: "Win11Debloat".into(),
            description: "Gỡ bloatware, tắt telemetry và tối ưu hóa Windows 11 với công cụ Win11Debloat — đơn giản, an toàn và mã nguồn mở.".into(),
            online_command: "& ([scriptblock]::Create((irm \"https://debloat.raphi.re/\")))".into(),
            offline_command: None,
            shell_type: "powershell".into(),
            show_code: true,
            is_online: true,
        },
        TweakConfig {
            id: "winrar_act".into(),
            title: "WinRAR Activation".into(),
            description: "Tự động tải và cài đặt bản quyền rarreg.key vào thư mục WinRAR trên máy.".into(),
            online_command: "irm https://raw.githubusercontent.com/nghittph50154/winmaster/main/scripts/winrar.ps1 | iex".into(),
            offline_command: None,
            shell_type: "powershell".into(),
            show_code: false,
            is_online: true,
        },
    ]
}
