fn main() {
    slint_build::compile("ui/app.slint").expect("Slint UI compilation failed");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winres::WindowsResource::new();
        if std::path::Path::new("assets/WinMaster.ico").exists() {
            res.set_icon("assets/WinMaster.ico");
        }
        res.set("ProductName", "WinMaster");
        res.set("FileDescription", "WinMaster - Windows Utility & Software Installer");
        res.set("LegalCopyright", "© 2026 WinMaster");
        let _ = res.compile();
    }
}
