#![windows_subsystem = "windows"]

mod installer;
mod logger;
mod models;
mod tweaks;

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use slint::{Image, Model, ModelRc, SharedString, VecModel};

use crate::installer::{install_single_app, AppOutcome};
use crate::logger::LogService;
use crate::models::{
    default_downloads_dir, default_tweaks, load_applications, ApplicationEntry, InstallMode,
    TweakConfig,
};
use crate::tweaks::execute_tweak;

slint::include_modules!();

thread_local! {
    static ICON_CACHE: RefCell<HashMap<String, Image>> = RefCell::new(HashMap::new());
}

#[derive(Clone)]
struct AppUiState {
    entry: ApplicationEntry,
    selected: bool,
    status_code: i32,
    status_text: String,
    visible: bool,
}

impl AppUiState {
    fn to_slint(&self) -> AppItem {
        AppItem {
            id: self.entry.id.clone().into(),
            name: self.entry.display_name.clone().into(),
            category: self.entry.category.clone().into(),
            description: self.entry.description.clone().into(),
            icon: get_cached_icon(&self.entry.id),
            selected: self.selected,
            status_code: self.status_code,
            status_text: self.status_text.clone().into(),
        }
    }
}

fn get_cached_icon(app_id: &str) -> Image {
    ICON_CACHE.with(|cache| {
        let mut map = cache.borrow_mut();
        if let Some(img) = map.get(app_id) {
            return img.clone();
        }
        let img = resolve_app_icon(app_id);
        map.insert(app_id.to_string(), img.clone());
        img
    })
}

fn empty_app_item() -> AppItem {
    AppItem {
        id: "".into(),
        name: "".into(),
        category: "".into(),
        description: "".into(),
        icon: Image::default(),
        selected: false,
        status_code: 0,
        status_text: "".into(),
    }
}

fn resolve_app_icon(app_id: &str) -> Image {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()));

    let mut base_dirs = Vec::new();
    if let Some(dir) = exe_dir {
        base_dirs.push(dir.join("assets").join("icons"));
        base_dirs.push(dir.join("..").join("..").join("assets").join("icons"));
    }
    base_dirs.push(PathBuf::from("assets/icons"));

    for dir in &base_dirs {
        for ext in ["png", "svg", "ico", "webp"] {
            let candidate = dir.join(format!("{app_id}.{ext}"));
            if candidate.exists() {
                if let Ok(img) = Image::load_from_path(&candidate) {
                    return img;
                }
            }
        }
    }

    for fallback in [
        Path::new("assets/icon_app.png"),
        Path::new("assets/WinMaster.ico"),
    ] {
        if fallback.exists() {
            if let Ok(img) = Image::load_from_path(fallback) {
                return img;
            }
        }
    }

    Image::default()
}

fn sync_app_rows(window: &MainWindow, states: &[AppUiState]) {
    let mut category_order: Vec<String> = Vec::new();
    let mut grouped: HashMap<String, Vec<&AppUiState>> = HashMap::new();

    for s in states.iter().filter(|s| s.visible) {
        if !grouped.contains_key(&s.entry.category) {
            category_order.push(s.entry.category.clone());
        }
        grouped
            .entry(s.entry.category.clone())
            .or_default()
            .push(s);
    }

    let mut rows = Vec::new();
    for cat in category_order {
        if let Some(items) = grouped.get(&cat) {
            rows.push(AppRow {
                is_header: true,
                header_title: format!("{} ({})", cat, items.len()).into(),
                has0: false,
                app0: empty_app_item(),
                has1: false,
                app1: empty_app_item(),
                has2: false,
                app2: empty_app_item(),
                has3: false,
                app3: empty_app_item(),
                has4: false,
                app4: empty_app_item(),
                has5: false,
                app5: empty_app_item(),
            });

            for chunk in items.chunks(6) {
                rows.push(AppRow {
                    is_header: false,
                    header_title: "".into(),
                    has0: !chunk.is_empty(),
                    app0: chunk.first().map(|s| s.to_slint()).unwrap_or_else(empty_app_item),
                    has1: chunk.len() > 1,
                    app1: chunk.get(1).map(|s| s.to_slint()).unwrap_or_else(empty_app_item),
                    has2: chunk.len() > 2,
                    app2: chunk.get(2).map(|s| s.to_slint()).unwrap_or_else(empty_app_item),
                    has3: chunk.len() > 3,
                    app3: chunk.get(3).map(|s| s.to_slint()).unwrap_or_else(empty_app_item),
                    has4: chunk.len() > 4,
                    app4: chunk.get(4).map(|s| s.to_slint()).unwrap_or_else(empty_app_item),
                    has5: chunk.len() > 5,
                    app5: chunk.get(5).map(|s| s.to_slint()).unwrap_or_else(empty_app_item),
                });
            }
        }
    }

    window.set_app_rows(ModelRc::from(std::rc::Rc::new(VecModel::from(rows))));
    let sel_count = states.iter().filter(|s| s.selected).count() as i32;
    window.set_selected_count(sel_count);
}

fn apply_filter(states: &mut [AppUiState], search: &str, active_category: &str) {
    let q = search.trim().to_lowercase();
    for s in states.iter_mut() {
        let cat_ok = active_category == "Tất cả" || s.entry.category == active_category;
        let search_ok = if q.is_empty() {
            true
        } else {
            s.entry.display_name.to_lowercase().contains(&q)
                || s.entry.category.to_lowercase().contains(&q)
                || s.entry.description.to_lowercase().contains(&q)
                || s.entry.tags.iter().any(|t| t.to_lowercase().contains(&q))
        };
        s.visible = cat_ok && search_ok;
    }
}

fn detect_system_dark_mode() -> bool {
    use winreg::enums::*;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok(key) = hkcu.open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize") {
        if let Ok(val) = key.get_value::<u32, _>("AppsUseLightTheme") {
            return val == 0;
        }
    }
    true // Default to Night if unknown
}

fn main() -> Result<(), slint::PlatformError> {
    let rt = Arc::new(
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("Failed to create Tokio runtime"),
    );

    let logger = Arc::new(LogService::new());
    let entries = Arc::new(load_applications());
    let tweaks_state = Arc::new(Mutex::new(default_tweaks()));
    let cancel_flag = Arc::new(Mutex::new(Arc::new(AtomicBool::new(false))));

    let app_states = Arc::new(Mutex::new(
        entries
            .iter()
            .map(|e| AppUiState {
                entry: e.clone(),
                selected: false,
                status_code: 0,
                status_text: String::new(),
                visible: true,
            })
            .collect::<Vec<_>>(),
    ));

    let window = MainWindow::new()?;
    window.global::<Palette>().set_dark(detect_system_dark_mode());
    let weak = window.as_weak();

    // Populate categories
    let mut cat_counts: BTreeMap<String, i32> = BTreeMap::new();
    for e in entries.iter() {
        *cat_counts.entry(e.category.clone()).or_insert(0) += 1;
    }
    let mut cat_chips = vec![CategoryChip {
        name: "Tất cả".into(),
        count: entries.len() as i32,
    }];
    for (name, count) in cat_counts {
        cat_chips.push(CategoryChip {
            name: name.into(),
            count,
        });
    }
    window.set_categories(ModelRc::from(std::rc::Rc::new(VecModel::from(cat_chips))));
    window.set_total_apps_count(entries.len() as i32);
    window.set_custom_path(default_downloads_dir().into());

    {
        let guard = app_states.lock().unwrap();
        sync_app_rows(&window, &guard);
    }

    // Populate tweaks
    let tweak_items: Vec<TweakItem> = {
        let guard = tweaks_state.lock().unwrap();
        guard
            .iter()
            .enumerate()
            .map(|(idx, t)| TweakItem {
                id: t.id.clone().into(),
                title: t.title.clone().into(),
                description: t.description.clone().into(),
                command: t.online_command.clone().into(),
                show_code: t.show_code,
                selected: idx == 0,
                has_toggle: t.offline_command.is_some(),
                is_online: t.is_online,
            })
            .collect()
    };
    let tweaks_model = std::rc::Rc::new(VecModel::from(tweak_items));
    window.set_tweaks(ModelRc::from(tweaks_model.clone()));

    // Search
    {
        let app_states = app_states.clone();
        let weak = weak.clone();
        window.on_search_changed(move |text| {
            if let Some(w) = weak.upgrade() {
                let cat = w.get_active_category();
                let mut guard = app_states.lock().unwrap();
                apply_filter(&mut guard, text.as_str(), cat.as_str());
                sync_app_rows(&w, &guard);
            }
        });
    }

    // Category filter
    {
        let app_states = app_states.clone();
        let weak = weak.clone();
        window.on_category_selected(move |cat| {
            if let Some(w) = weak.upgrade() {
                w.set_active_category(cat.clone());
                let search = w.get_search_text();
                let mut guard = app_states.lock().unwrap();
                apply_filter(&mut guard, search.as_str(), cat.as_str());
                sync_app_rows(&w, &guard);
            }
        });
    }

    // Toggle single app
    {
        let app_states = app_states.clone();
        let weak = weak.clone();
        window.on_toggle_app(move |id| {
            if let Some(w) = weak.upgrade() {
                let mut guard = app_states.lock().unwrap();
                if let Some(st) = guard.iter_mut().find(|s| s.entry.id == id.as_str()) {
                    st.selected = !st.selected;
                }
                sync_app_rows(&w, &guard);
            }
        });
    }

    // Select All (visible)
    {
        let app_states = app_states.clone();
        let weak = weak.clone();
        window.on_select_all(move || {
            if let Some(w) = weak.upgrade() {
                let mut guard = app_states.lock().unwrap();
                for s in guard.iter_mut() {
                    if s.visible {
                        s.selected = true;
                    }
                }
                sync_app_rows(&w, &guard);
            }
        });
    }

    // Clear Selection
    {
        let app_states = app_states.clone();
        let weak = weak.clone();
        window.on_clear_selection(move || {
            if let Some(w) = weak.upgrade() {
                let mut guard = app_states.lock().unwrap();
                for s in guard.iter_mut() {
                    s.selected = false;
                }
                sync_app_rows(&w, &guard);
            }
        });
    }

    // Browse / Reset folder
    {
        let weak = weak.clone();
        window.on_browse_folder(move || {
            if let Some(folder) = rfd::FileDialog::new()
                .set_title("Chọn thư mục lưu file cài đặt / tải xuống")
                .pick_folder()
            {
                if let Some(w) = weak.upgrade() {
                    w.set_custom_path(folder.to_string_lossy().to_string().into());
                }
            }
        });
    }
    {
        let weak = weak.clone();
        window.on_reset_folder(move || {
            if let Some(w) = weak.upgrade() {
                w.set_custom_path(default_downloads_dir().into());
            }
        });
    }

    // Open PowerShell Log
    {
        let logger = logger.clone();
        window.on_open_ps_log(move || {
            logger.open_powershell_window();
        });
    }

    // Cancel install
    {
        let cancel_flag = cancel_flag.clone();
        let logger = logger.clone();
        let weak = weak.clone();
        window.on_cancel_install(move || {
            if let Ok(guard) = cancel_flag.lock() {
                guard.store(true, Ordering::Relaxed);
            }
            logger.log("WARN", "Người dùng đã bấm dừng tiến trình.");
            if let Some(w) = weak.upgrade() {
                w.set_status_message("🛑 Đang dừng tiến trình...".into());
            }
        });
    }

    // Run Install Queue
    {
        let app_states = app_states.clone();
        let rt = rt.clone();
        let logger = logger.clone();
        let cancel_flag = cancel_flag.clone();
        let weak = weak.clone();

        window.on_run_install(move || {
            let Some(w) = weak.upgrade() else { return };
            if w.get_is_running() {
                return;
            }

            // 1. Snapshot selected apps & auto-uncheck immediately
            let queue: Vec<ApplicationEntry> = {
                let mut guard = app_states.lock().unwrap();
                let mut picked = Vec::new();
                for s in guard.iter_mut() {
                    if s.selected {
                        picked.push(s.entry.clone());
                        s.selected = false;
                        s.status_code = 1;
                        s.status_text = "Đang chờ...".into();
                    }
                }
                if picked.is_empty() {
                    w.set_status_message("Vui lòng chọn ít nhất một ứng dụng.".into());
                    return;
                }
                sync_app_rows(&w, &guard);
                picked
            };

            w.set_is_running(true);
            w.set_progress_percent(0.0);

            let mode = InstallMode::from(w.get_install_mode());
            let target_dir = PathBuf::from(w.get_custom_path().as_str());
            w.set_status_message(match mode {
                InstallMode::DownloadOnly => "Đang chuẩn bị tải file...".into(),
                InstallMode::Interactive => "Đang chuẩn bị mở Setup...".into(),
                InstallMode::Silent => "Đang chuẩn bị cài đặt...".into(),
            });

            let token = Arc::new(AtomicBool::new(false));
            if let Ok(mut guard) = cancel_flag.lock() {
                *guard = token.clone();
            }

            logger.clear();
            logger.open_powershell_window();
            logger.log("INFO", &format!("WinMaster v2.0.0 — Bắt đầu xử lý {} ứng dụng...", queue.len()));

            let weak_bg = weak.clone();
            let states_bg = app_states.clone();
            let logger_bg = logger.clone();

            rt.spawn(async move {
                let total = queue.len();
                let mut outcomes: Vec<AppOutcome> = Vec::with_capacity(total);

                for (idx, app) in queue.iter().enumerate() {
                    if token.load(Ordering::Relaxed) {
                        break;
                    }

                    let app_id = app.id.clone();
                    let app_name = app.display_name.clone();
                    let pct_start = (idx as f32 / total as f32) * 100.0;
                    let init_status = if mode == InstallMode::DownloadOnly {
                        (2, "Đang tải...")
                    } else {
                        (3, "Đang cài...")
                    };

                    {
                        let mut guard = states_bg.lock().unwrap();
                        if let Some(st) = guard.iter_mut().find(|s| s.entry.id == app_id) {
                            st.status_code = init_status.0;
                            st.status_text = init_status.1.into();
                        }
                    }

                    let w_ui = weak_bg.clone();
                    let s_ui = states_bg.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(w) = w_ui.upgrade() {
                            w.set_progress_percent(pct_start);
                            w.set_status_message(format!("[{}/{}] {}...", idx + 1, total, app_name).into());
                            let guard = s_ui.lock().unwrap();
                            sync_app_rows(&w, &guard);
                        }
                    });

                    let weak_prog = weak_bg.clone();
                    let states_prog = states_bg.clone();
                    let app_id_prog = app.id.clone();
                    let on_status = move |msg: &str| {
                        let msg_own = msg.to_string();
                        {
                            let mut guard = states_prog.lock().unwrap();
                            if let Some(st) = guard.iter_mut().find(|s| s.entry.id == app_id_prog) {
                                st.status_text = msg_own.clone();
                            }
                        }
                        let w_ui = weak_prog.clone();
                        let s_ui = states_prog.clone();
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(w) = w_ui.upgrade() {
                                w.set_status_message(SharedString::from(msg_own.as_str()));
                                let guard = s_ui.lock().unwrap();
                                sync_app_rows(&w, &guard);
                            }
                        });
                    };

                    let outcome = install_single_app(app, mode, &target_dir, &token, &logger_bg, &on_status).await;

                    {
                        let mut guard = states_bg.lock().unwrap();
                        if let Some(st) = guard.iter_mut().find(|s| s.entry.id == outcome.app_id) {
                            st.status_code = if outcome.success {
                                5
                            } else if outcome.skipped {
                                7
                            } else {
                                6
                            };
                            st.status_text = if outcome.success {
                                "Thành công ✓".into()
                            } else if outcome.skipped {
                                "Đã dừng".into()
                            } else {
                                format!("Lỗi: {}", outcome.message)
                            };
                        }
                    }

                    let w_done = weak_bg.clone();
                    let s_done = states_bg.clone();
                    let pct_end = ((idx + 1) as f32 / total as f32) * 100.0;
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(w) = w_done.upgrade() {
                            w.set_progress_percent(pct_end);
                            let guard = s_done.lock().unwrap();
                            sync_app_rows(&w, &guard);
                        }
                    });

                    outcomes.push(outcome);
                }

                let ok_count = outcomes.iter().filter(|o| o.success).count();
                let fail_count = outcomes.iter().filter(|o| !o.success && !o.skipped).count();

                let final_status = if token.load(Ordering::Relaxed) {
                    format!("Đã dừng ({ok_count}/{total} hoàn thành)")
                } else if fail_count == 0 {
                    format!("Hoàn thành ({ok_count}/{total} ứng dụng thành công)")
                } else {
                    format!("Hoàn thành có lỗi ({ok_count} thành công, {fail_count} lỗi)")
                };

                logger_bg.log("INFO", &format!("=== {final_status} ==="));

                let w_fin = weak_bg.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(w) = w_fin.upgrade() {
                        w.set_is_running(false);
                        w.set_progress_percent(100.0);
                        w.set_status_message(final_status.into());
                    }
                });
            });
        });
    }

    // Tweaks callbacks
    {
        let tweaks_model = tweaks_model.clone();
        window.on_select_tweak(move |id| {
            for i in 0..tweaks_model.row_count() {
                if let Some(mut item) = tweaks_model.row_data(i) {
                    item.selected = item.id == id;
                    tweaks_model.set_row_data(i, item);
                }
            }
        });
    }

    {
        let tweaks_model = tweaks_model.clone();
        let tweaks_state = tweaks_state.clone();
        window.on_toggle_tweak_online(move |id| {
            let mut new_cmd = None;
            let mut new_online = true;
            if let Ok(mut guard) = tweaks_state.lock() {
                if let Some(t) = guard.iter_mut().find(|t| t.id == id.as_str()) {
                    t.is_online = !t.is_online;
                    new_online = t.is_online;
                    new_cmd = Some(if t.is_online {
                        t.online_command.clone()
                    } else {
                        t.offline_command.clone().unwrap_or_else(|| t.online_command.clone())
                    });
                }
            }
            if let Some(cmd) = new_cmd {
                for i in 0..tweaks_model.row_count() {
                    if let Some(mut item) = tweaks_model.row_data(i) {
                        if item.id == id {
                            item.is_online = new_online;
                            item.command = cmd.into();
                            tweaks_model.set_row_data(i, item);
                            break;
                        }
                    }
                }
            }
        });
    }

    {
        let tweaks_model = tweaks_model.clone();
        let weak = weak.clone();
        window.on_copy_tweak_cmd(move |id| {
            for i in 0..tweaks_model.row_count() {
                if let Some(item) = tweaks_model.row_data(i) {
                    if item.id == id {
                        if let Ok(mut cb) = arboard::Clipboard::new() {
                            let _ = cb.set_text(item.command.to_string());
                        }
                        if let Some(w) = weak.upgrade() {
                            w.set_copied_tweak_id(id.clone());
                        }
                        break;
                    }
                }
            }
        });
    }

    {
        let tweaks_model = tweaks_model.clone();
        let tweaks_state = tweaks_state.clone();
        let logger = logger.clone();
        let weak = weak.clone();
        window.on_run_tweak(move || {
            let mut selected_id = None;
            for i in 0..tweaks_model.row_count() {
                if let Some(item) = tweaks_model.row_data(i) {
                    if item.selected {
                        selected_id = Some(item.id.to_string());
                        break;
                    }
                }
            }
            let Some(sel_id) = selected_id else { return };
            let tweak_opt: Option<TweakConfig> = tweaks_state
                .lock()
                .ok()
                .and_then(|g| g.iter().find(|t| t.id == sel_id).cloned());

            if let Some(tweak) = tweak_opt {
                if let Some(w) = weak.upgrade() {
                    w.set_tweaks_running(true);
                    w.set_tweaks_status(format!("Đang khởi chạy {}...", tweak.title).into());
                }
                let res = execute_tweak(&tweak, &logger);
                if let Some(w) = weak.upgrade() {
                    w.set_tweaks_running(false);
                    match res {
                        Ok(msg) => w.set_tweaks_status(msg.into()),
                        Err(err) => w.set_tweaks_status(err.into()),
                    }
                }
            }
        });
    }

    window.run()
}
