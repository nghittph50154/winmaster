# WinMaster

<div align="center">
  <h1>🔧 WinMaster v2.0.0</h1>
  <p><strong>Windows Utility & Software Installer (Rust + Slint Native Edition)</strong></p>
  <p><em>TICK → RUN → DONE</em></p>
  
  ![Version](https://img.shields.io/badge/version-2.0.0-6C63FF?style=flat-square)
  ![Platform](https://img.shields.io/badge/platform-Windows%2010%20%E2%80%94%2011-blue?style=flat-square)
  ![Rust](https://img.shields.io/badge/Rust-Native-orange?style=flat-square)
  ![Slint](https://img.shields.io/badge/UI-Slint-00D4AA?style=flat-square)
  ![License](https://img.shields.io/badge/license-MIT-green?style=flat-square)
</div>

---

## What is WinMaster?

**WinMaster** là công cụ cài đặt phần mềm và tiện ích tối ưu hóa hệ thống tất-cả-trong-một (All-in-One) dành cho Windows. Giúp bạn cài đặt đầy đủ các ứng dụng thiết yếu cho một máy tính mới chỉ trong vài phút — chỉ cần tích chọn những phần mềm cần dùng và bấm **RUN**.

**Triết lý thiết kế:** Người dùng không cần phải bận tâm *làm cách nào* để tải hay cài đặt một phần mềm — chỉ cần biết rằng phần mềm đó *đã được cài đặt thành công*. Mọi sự phức tạp ở tầng hệ thống (winget, direct downloads, AppInstaller, PowerShell scripts, kiểm tra tính toàn vẹn) đều được xử lý mượt mà đằng sau giao diện Dark UI hiện đại.

---

## ⚡ Cài đặt nhanh (Quick Launch)

Mở PowerShell (Windows Terminal hoặc PowerShell) và dán lệnh sau để tải và khởi chạy WinMaster ngay lập tức:

```powershell
irm bit.ly/phongvntv | iex
```

> 💡 **Mẹo:** Lệnh trên sẽ tự động kiểm tra phiên bản mới nhất từ kho lưu trữ chính thức, tự tải về bộ cài đặt được tối ưu và khởi động ứng dụng với đầy đủ quyền hệ thống.

---

## ✨ Tính năng nổi bật

- **Hơn 60+ ứng dụng chọn lọc hàng đầu** thuộc các danh mục: Trình duyệt, Liên lạc, Lập trình, Soạn thảo văn phòng, Game & Giải trí, Tiện ích, Media, Drivers...
- **3 Chế độ thực thi linh hoạt** (Single Selection):
  - ⚡ **Cài tự động (Silent)**: Tự động tải và cài đặt im lặng vào máy theo thư mục chuẩn của hệ thống (`Program Files`, `%LocalAppData%`).
  - 🖥️ **Hiện Setup (Interactive)**: Mở giao diện trình cài đặt (Setup Wizard) để người dùng tự do lựa chọn cấu hình.
  - 💾 **Chỉ tải file (Download Only)**: Chỉ tải file cài đặt gốc (`.exe`, `.msi`, `.zip`, `.appinstaller`) về thư mục người dùng chỉ định mà không chạy cài đặt.
- **Thư mục lưu trữ riêng biệt**: Ô đường dẫn trên giao diện được tối ưu hóa chuyên biệt cho chế độ *Chỉ tải file*, không can thiệp hay làm lệch đường dẫn cài đặt chuẩn của ứng dụng.
- **💻 Cửa sổ PowerShell Live Log đồng bộ**: Cửa sổ terminal phụ độc lập hiển thị luồng thông tin chi tiết thời gian thực với định dạng màu sắc trực quan (tương tự Chris Titus WinUtil), có mặt trên cả hai tab INSTALL và TWEAKS, đồng thời **tự động dừng và đóng ngay lập tức khi tắt ứng dụng WinMaster**.
- **Giao diện tràn viền tối giản (Không còn bảng Log chiếm chỗ)**: Loại bỏ các bảng log nhúng rườm rà ở cả hai tab INSTALL và TWEAKS, mang lại không gian thao tác rộng rãi, thoáng đãng và trực quan.
- **🧹 Tự động dọn dẹp hệ thống**: Tự động quét và dọn sạch các tệp tin tạm và tệp cấu hình `.yaml` sau mỗi phiên làm việc.
- **⚙️ TWEAKS Menu**: 
  - Tích hợp công cụ tối ưu hóa hệ thống hàng đầu **WinUtil (Chris Titus Tech)**.
  - Kích hoạt bản quyền Windows & Microsoft Office qua **MAS (Microsoft Activation Scripts)**.
  - Kích hoạt và cập nhật bản quyền Internet Download Manager (IDM) qua **IAS (IDM Activation Script)** với công tắc chuyển đổi linh hoạt chế độ **Online / Offline**.
  - Tối ưu hóa & gỡ bỏ bloatware Windows 11 với **Win11Debloat**.
  - Tự động kích hoạt bản quyền WinRAR chỉ với 1 cú click.
- **Giao diện Light / Night linh hoạt**: Mặc định tự động đồng bộ theo giao diện sáng/tối của Windows, hỗ trợ công tắc gạt chuyển đổi tức thì giữa chế độ **Light** và **Night** với bo góc hiện đại, tối ưu không gian hiển thị.
- **Tìm kiếm & Bộ lọc tức thì**: Tìm nhanh ứng dụng theo tên, mô tả hoặc tag.
- **Cài đặt tuần tự (Sequential Installation)**: Tiến trình chạy lần lượt an toàn, nếu một ứng dụng gặp sự cố sẽ không làm gián đoạn các ứng dụng còn lại.
- **Hỗ trợ định dạng gói ứng dụng hiện đại**: Hỗ trợ `.exe`, `.msi`, `.zip`, `.appinstaller`, `.msixbundle`.

---

## 🏛️ Cấu trúc dự án (Architecture)

```
WinMaster/
├── ui/
│   └── app.slint           ← Giao diện Dark Theme hiện đại (Slint)
├── src/
│   ├── main.rs             ← Điểm khởi chạy, gắn kết UI & Tokio runtime
│   ├── models.rs           ← Cấu trúc dữ liệu & nạp applications.json
│   ├── installer.rs        ← Động cơ tải/cài đặt (Winget, Direct, Archive, UAC)
│   ├── tweaks.rs           ← Thực thi Tweaks (MAS, WinUtil, IDM Online/Offline, WinRAR)
│   └── logger.rs           ← Nhật ký thời gian thực qua PowerShell Live Log
│
├── assets/
│   ├── icons/              ← Bộ icon ứng dụng (60+ app)
│   ├── WinMaster.ico       ← Icon ứng dụng chính
│   └── icon_app.png
│
├── config/
│   └── applications.json   ← Cơ sở dữ liệu danh mục phần mềm (Single Source of Truth)
│
├── publish_out/
│   └── WinMaster.zip       ← Gói ứng dụng biên dịch sẵn phục vụ cài đặt nhanh
│
├── scripts/
│   ├── IDM/                ← Bộ script kích hoạt IDM ngoại tuyến (IAS.cmd, IAS.ps1)
│   ├── install.ps1         ← Script cài đặt từ xa chính thức
│   ├── pack_release.ps1    ← Script đóng gói WinMaster.zip tự động
│   └── winrar.ps1          ← Script kích hoạt bản quyền WinRAR
│
├── sources/                ← Nguồn cài đặt cố định ngoại tuyến (Python, CapCut, Drivers...)
├── run.ps1                 ← Script khởi chạy và tự động cập nhật WinMaster
└── README.md               ← Tài liệu hướng dẫn sử dụng và lịch sử phiên bản
```

---

## 📋 Yêu cầu hệ thống

- **Hệ điều hành:** Windows 10 (bản 1809 trở lên, hỗ trợ cả LTSC/Ghost) hoặc Windows 11.
- **Nền tảng thực thi:** Biên dịch thuần native bằng Rust + Slint (`WinMaster.exe`), **không cần cài đặt .NET, Python hay WebView2**.
- **Trình quản lý gói:** Hỗ trợ tốt nhất khi có `winget` (mặc định có sẵn trên Windows 11 và Windows 10 mới).
- **Kết nối mạng:** Kết nối Internet ổn định để tải phần mềm.

---

## 🛠️ Hướng dẫn phát triển & Biên dịch

### Chuẩn bị môi trường
- [Rust Toolchain (`rustup` / `cargo`)](https://rustup.rs/) (`x86_64-pc-windows-msvc`)
- Visual Studio 2022 / Build Tools with C++ (MSVC linker)
- Hệ điều hành Windows

### Clone và chạy thử
```powershell
git clone https://github.com/nghittph50154/winmaster.git
cd winmaster
cargo run --release
```

### Đóng gói bản phát hành (Build & Package)
```powershell
# 1. Biên dịch bản tối ưu Release
cargo build --release

# 2. Chép file thực thi & đóng gói vào WinMaster.zip
Copy-Item target\release\WinMaster.exe publish_out\WinMaster.exe -Force
powershell -ExecutionPolicy Bypass -File scripts\pack_release.ps1
```

---

## 📝 Nhật ký thay đổi (Changelog)

### [v2.0.0] — 30/11/2026 *(Phiên bản hiện tại)*
- **Viết lại toàn bộ bằng Rust + Slint (Native Edition):**
  - **Siêu nhẹ & chạy mọi Windows 10 – 11:** Đóng gói `WinMaster.zip` giảm từ **65.4 MB** xuống chỉ còn **~10.4 MB** (đã bao gồm trọn bộ icon 60+ ứng dụng), chạy độc lập hoàn toàn mà không cần .NET hay WebView2 (hỗ trợ cả bản LTSC/Ghost).
  - **Giao diện trực quan & Light / Night:** Lưới thẻ hình chữ nhật đứng kèm icon & tên căn giữa tách riêng theo từng **Category**, thanh tìm kiếm với icon vector SVG, thanh lọc Category cuộn ngang mượt bằng con lăn chuột, và công tắc gạt chuyển đổi **LIGHT / NIGHT** (tự động nhận diện theo giao diện Windows lúc khởi động).
  - **Hiệu năng & trải nghiệm thực thi:** Stream log `winget` trực tiếp từng giây sang cửa sổ **PowerShell Live Log**, nút **■ DỪNG** ngắt ngay tiến trình đang chạy và không tự cài lại khi người dùng bấm Hủy, 3 chế độ cài đặt (Cài tự động / Hiện Setup / Chỉ tải file) với icon SVG sắc nét, tự động bỏ chọn hàng đợi, fallback tự động khi `winget install` lỗi, xử lý UAC & tham số silent thông minh.
  - **Tweaks đầy đủ:** MAS (Windows/Office), WinUtil, IDM Activation (IAS với công tắc **ONLINE / OFFLINE**), Win11Debloat và WinRAR.
- **Cập nhật WinPE → `v3.0`:**
  - Nâng cấp mục WinPE lên phiên bản **v3.0**.

---

### [v1.1.8] — 29/11/2026 *(Bản sao lưu WPF tại nhánh `backup/v1.1.8-wpf` / tag `v1.1.8`)*
- **Nâng cấp Tweaks IDM Activation (IAS):**
  - Chuyển lệnh Online sang nguồn chính thức mới nhất: `iwr -useb https://raw.githubusercontent.com/hanmaoye/IDM-Activation-Script/main/IAS.ps1 | iex`
  - Tích hợp trọn bộ script kích hoạt Offline độc lập mới nhất từ `hanmaoye/IDM-Activation-Script` (`IAS.cmd`), cho phép kích hoạt hoàn toàn ngoại tuyến không cần mạng.
  - Hỗ trợ công tắc gạt **ONLINE / OFFLINE** trực tiếp trên giao diện:
    - Khi ở chế độ **ONLINE**: Tải và thực thi phiên bản trực tiếp từ GitHub qua Internet.
    - Khi ở chế độ **OFFLINE**: Khởi chạy trực tiếp file `IAS.cmd` trong thư mục `scripts/IDM/` với đầy đủ quyền Administrator.
- **Cải tiến cơ chế chọn ứng dụng (Checkbox Queue):**
  - Cơ chế chọn ứng dụng bằng checkbox độc lập: chỉ xử lý những ứng dụng được tick.
  - Tự động bỏ chọn (uncheck) các ứng dụng ngay sau khi tiếp nhận lệnh để tránh chạy lặp lại.
  - Bổ sung nút **⏹ DỪNG** nổi bật màu đỏ cho phép hủy ngay hàng đợi cài đặt khi đang chạy.
- **Cập nhật phần cứng:**
  - Cập nhật thông tin và đường dẫn tải driver chính thức cho dòng bảng vẽ **XP-Pen Deco 640**.

---

### [v1.1.7] — 30/10/2026
- **Thêm mục Win11Debloat vào menu Tweaks:**
  - Tích hợp công cụ **Win11Debloat** giúp gỡ bỏ bloatware, tắt telemetry và tối ưu hóa Windows 11 một cách nhanh chóng, an toàn.
  - Script chạy trực tiếp qua PowerShell: ` & ([scriptblock]::Create((irm "https://debloat.raphi.re/"))) `

---

### [v1.1.6] — 14/10/2026
- **Loại bỏ hoàn toàn bảng Tweaks Log nhúng trong giao diện:**
  - Bỏ hẳn cột "TWEAKS LOG" bên phải, đưa giao diện tab TWEAKS về bố cục tràn viền (full-width) sạch sẽ, thoáng đãng và rộng rãi tương tự như tab INSTALL.
  - Tích hợp nút **"💻 PowerShell Log"** ngay tại thanh công cụ dưới đáy để người dùng có thể tùy ý mở xem nhật ký thời gian thực khi cần.
- **Tự động tắt PowerShell Log khi tắt WinMaster:**
  - Đồng bộ chặt chẽ vòng đời của tiến trình PowerShell Activity Log với ứng dụng WinMaster (xử lý sự kiện `MainWindow.Closed`, `App.OnExit`, `ProcessExit` và cơ chế giám sát `ParentPid` ngầm).
  - Khi người dùng đóng ứng dụng WinMaster, cửa sổ PowerShell Log sẽ lập tức dừng và đóng lại ngay.
- **Chuẩn hóa thư mục cài đặt mặc định:**
  - Loại bỏ hoàn toàn việc ép cờ `--location` vào trình cài đặt hệ thống của winget.
  - Mọi ứng dụng khi cài đặt (ở cả chế độ *Cài tự động* và *Hiện Setup*) đều cài vào thư mục chuẩn của ứng dụng (`Program Files`, `%LocalAppData%`).
  - Thư mục tùy chỉnh tại ô **"Vị trí lưu file exe:"** được phân định rõ ràng và chỉ áp dụng riêng cho chế độ **"Chỉ tải file"**.
- **Hỗ trợ tệp gói `.appinstaller`:**
  - Tích hợp bộ parser đọc và giải quyết manifest XML của định dạng `.appinstaller`, tự động tải gói `.msix`/`.appx` và kích hoạt `Add-AppxPackage` mượt mà.
  - Cập nhật **Minecraft X (XMCL)** sang gói `xmcl.appinstaller` chính thức siêu nhẹ, loại bỏ hoàn toàn tình trạng tải nhầm file nén nặng nề.
- **Tối ưu hóa Launcher:**
  - Cập nhật launcher một dòng lệnh duy nhất: `irm bit.ly/phongvntv | iex`.
  - Khắc phục triệt để lỗi khóa tệp (`IOException: Access Denied`) khi launcher cập nhật phiên bản mới đè lên thư mục đang chạy.

---

### [v1.1.5] — 14/10/2026
- **3 Chế độ thực thi phần mềm độc lập:**
  - Bổ sung thanh chọn chế độ: *⚡ Cài tự động*, *🖥️ Hiện Setup*, *💾 Chỉ tải file*.
  - Cho phép chọn thư mục lưu trữ file cài đặt tải về cho người dùng thích lưu trữ bộ cài offline.
- **Cửa sổ PowerShell Live Log thời gian thực:**
  - Tích hợp cửa sổ dòng lệnh PowerShell stream toàn bộ tiến trình cài đặt với mã màu chuyên nghiệp tương tự WinUtil.
- **Tự động làm sạch tệp tin rác:**
  - Tự động quét và xóa sạch các tệp cấu hình `.yaml` sinh ra trong quá trình winget tải manifest.
- **Nâng cấp toàn diện 13 phần mềm cốt lõi:**
  - **Zalo PC**: Chuyển sang nguồn tải trực tiếp chuẩn `https://zalo.me/download/zalo-pc`, lưu đúng định dạng `.exe`.
  - **Steam**: Thêm cơ chế dự phòng tải trực tiếp từ CDN khi DNS bị chặn.
  - **Genshin Impact**: Nâng cấp sang trình khởi chạy hợp nhất HoYoPlay PC chính thức.
  - **Office 365, Python, AnyDesk, UltraViewer, EVKey, RevoltG**: Cập nhật link tải và cơ chế cài đặt mới nhất.
  - **ChatGPT, Codex, GoodNotes**: Tích hợp sâu vào Microsoft Store qua Winget msstore source.

---

### [v1.1.0 – v1.1.4] — 13/10/2026
- **Ra mắt Menu TWEAKS & ACTIVATION:**
  - Bổ sung công cụ tinh chỉnh hệ thống Chris Titus WinUtil.
  - Tích hợp công cụ kích hoạt bản quyền mã nguồn mở MAS (Windows/Office) và IAS (IDM).
  - Tích hợp script tự động kích hoạt WinRAR bằng registry key bản quyền.
- **Cải tiến giao diện & Điều hướng:**
  - Nâng cấp giao diện Dark Theme tràn viền cao cấp.
  - Thêm thanh tìm kiếm ứng dụng tức thì và bộ lọc theo nhóm danh mục.
  - Bổ sung các phím thao tác nhanh *Select All* và *Clear*.
- **Tự động nâng quyền Administrator:**
  - Ứng dụng tự động phát hiện và kích hoạt chế độ quản trị viên khi cần thực thi các tác vụ hệ thống.

---

### [v1.0.0] — 12/10/2026 *(Bản phát hành đầu tiên)*
- Ra mắt công cụ **WinMaster** với mục tiêu đơn giản hóa quy trình cài đặt máy tính Windows mới.
- Hơn 60 ứng dụng được phân loại rõ ràng trong tệp cấu hình `applications.json`.
- Cơ chế cài đặt tuần tự thông minh (Sequential Installer) ngăn chặn xung đột tiến trình cài đặt.
- Tích hợp bộ kiểm tra tính toàn vẹn (Verification Engine) xác nhận ứng dụng đã được cài đặt thành công sau mỗi bước.

---

## 🗺️ Lộ trình phát triển (Roadmap)

| Phiên bản | Trọng tâm & Tính năng | Trạng thái |
|:---:|---|:---:|
| **v1.0.0** | Giao diện cài đặt một chạm, kiến trúc tuần tự, tích hợp winget & nguồn cố định | ✅ Hoàn thành |
| **v1.1.0** | Menu TWEAKS, tối ưu hóa hệ điều hành, kích hoạt Windows / Office / IDM / WinRAR | ✅ Hoàn thành |
| **v1.1.5** | 3 chế độ cài đặt, PowerShell Live Log, dọn dẹp YAML, chuẩn hóa 13 ứng dụng | ✅ Hoàn thành |
| **v1.1.6** | Chuẩn hóa vị trí cài đặt mặc định, nút xóa log Tweak, hỗ trợ gói .appinstaller | ✅ Hoàn thành |
| **v1.1.7** | Thêm Win11Debloat vào menu Tweaks | ✅ Hoàn thành |
| **v1.1.8** | Cập nhật Tweaks IDM Activation (Online/Offline) và bộ IAS mới (Sao lưu WPF) | ✅ Hoàn thành |
| **v2.0.0** | Đập đi xây lại toàn bộ bằng **Rust + Slint** siêu nhẹ (~6.7 MB), hỗ trợ mọi Win 10–11 | ✅ Hoàn thành |
| **v3.0.0** | **WinPE v3.0**: Bộ công cụ tạo USB cứu hộ, sao lưu và khôi phục Windows | 🚀 Kế hoạch |
---

## 🛡️ Cam kết an toàn & Bảo mật

- **Minh bạch mã nguồn:** WinMaster mã nguồn mở 100%, bạn có thể tự kiểm tra mọi dòng code và script trong repository.
- **Nguồn tải chính thống:** Chỉ tải phần mềm từ các trang chủ chính thức của nhà phát triển, CDN xác thực hoặc kho lưu trữ winget của Microsoft.
- **Không Telemetry:** Hoàn toàn không thu thập thông tin người dùng, không gửi dữ liệu ra bên ngoài.
- **Quyền hạn tối thiểu:** Chỉ yêu cầu quyền Administrator đối với các tác vụ can thiệp vào hệ thống cần thiết.

---

## 📄 Bản quyền (License)

Dự án được phân phối dưới giấy phép **MIT License**. Chi tiết xem tại tệp [LICENSE](LICENSE).

<div align="center">
  <br/>
  <p>Được phát triển với tất cả tâm huyết dành cho cộng đồng người dùng Windows.</p>
  <p><strong>WinMaster</strong> — TICK → RUN → DONE</p>
</div>
