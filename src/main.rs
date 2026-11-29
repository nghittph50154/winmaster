#![windows_subsystem = "windows"]

mod installer;
mod logger;
mod models;
mod tweaks;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use slint::{Model, ModelRc, SharedString, VecModel};

use crate::installer::{install_single_app, AppOutcome};
use crate::logger::LogService;
use crate::models::{
    default_downloads_dir, default_tweaks, load_applications, ApplicationEntry, InstallMode,
    TweakConfig,
};
use crate::tweaks::execute_tweak;

slint::include_modules!();

fn update_app_visibility(
    apps_model: &RcModel<AppItem>,
    entries: &[ApplicationEntry],
    search: &str,
    active_category: &str,
) {
    let q = search.trim().to_lowercase();
    for i in 0..apps_model.row_count() {
        if let Some(mut item) = apps_model.row_data(i) {
            let cat_ok = active_category == "Tất cả" || item.category.as_str() == active_category;
            let search_ok = if q.is_empty() {
                true
            } else {
                let entry_tags = entries
                    .iter()
                    .find(|e| e.id == item.id.as_str())
                    .map(|e| e.tags.iter().any(|t| t.to_lowercase().contains(&q)))
                    .unwrap_or(false);

                item.name.to_lowercase().contains(&q)
                    || item.category.to_lowercase().contains(&q)
                    || item.description.to_lowercase().contains(&q)
                    || entry_tags
            };
            item.visible = cat_ok && search_ok;
            apps_model.set_row_data(i, item);
        }
    }
}

fn recount_selected(apps_model: &RcModel<AppItem>) -> i32 {
    let mut count = 0;
    for i in 0..apps_model.row_count() {
        if let Some(item) = apps_model.row_data(i) {
            if item.selected {
                count += 1;
            }
        }
    }
    count
}

type RcModel<T> = std::rc::Rc<VecModel<T>>;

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

    let window = MainWindow::new()?;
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

    // Populate apps
    let app_items: Vec<AppItem> = entries
        .iter()
        .map(|e| AppItem {
            id: e.id.clone().into(),
            name: e.display_name.clone().into(),
            category: e.category.clone().into(),
            description: e.description.clone().into(),
            selected: false,
            status_code: 0,
            status_text: "".into(),
            visible: true,
        })
        .collect();
    let apps_model = std::rc::Rc::new(VecModel::from(app_items));
    window.set_apps(ModelRc::from(apps_model.clone()));
    window.set_custom_path(default_downloads_dir().into());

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
        let apps_model = apps_model.clone();
        let entries = entries.clone();
        let weak = weak.clone();
        window.on_search_changed(move |text| {
            if let Some(w) = weak.upgrade() {
                let cat = w.get_active_category();
                update_app_visibility(&apps_model, &entries, text.as_str(), cat.as_str());
            }
        });
    }

    // Category filter
    {
        let apps_model = apps_model.clone();
        let entries = entries.clone();
        let weak = weak.clone();
        window.on_category_selected(move |cat| {
            if let Some(w) = weak.upgrade() {
                w.set_active_category(cat.clone());
                let search = w.get_search_text();
                update_app_visibility(&apps_model, &entries, search.as_str(), cat.as_str());
            }
        });
    }

    // Toggle single app
    {
        let apps_model = apps_model.clone();
        let weak = weak.clone();
        window.on_toggle_app(move |id| {
            for i in 0..apps_model.row_count() {
                if let Some(mut item) = apps_model.row_data(i) {
                    if item.id == id {
                        item.selected = !item.selected;
                        apps_model.set_row_data(i, item);
                        break;
                    }
                }
            }
            if let Some(w) = weak.upgrade() {
                w.set_selected_count(recount_selected(&apps_model));
            }
        });
    }

    // Select All (visible)
    {
        let apps_model = apps_model.clone();
        let weak = weak.clone();
        window.on_select_all(move || {
            for i in 0..apps_model.row_count() {
                if let Some(mut item) = apps_model.row_data(i) {
                    if item.visible {
                        item.selected = true;
                        apps_model.set_row_data(i, item);
                    }
                }
            }
            if let Some(w) = weak.upgrade() {
                w.set_selected_count(recount_selected(&apps_model));
            }
        });
    }

    // Clear Selection
    {
        let apps_model = apps_model.clone();
        let weak = weak.clone();
        window.on_clear_selection(move || {
            for i in 0..apps_model.row_count() {
                if let Some(mut item) = apps_model.row_data(i) {
                    if item.selected {
                        item.selected = false;
                        apps_model.set_row_data(i, item);
                    }
                }
            }
            if let Some(w) = weak.upgrade() {
                w.set_selected_count(0);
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

    // Dismiss summary
    {
        let weak = weak.clone();
        window.on_dismiss_summary(move || {
            if let Some(w) = weak.upgrade() {
                w.set_show_summary(false);
            }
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
        let apps_model = apps_model.clone();
        let entries = entries.clone();
        let rt = rt.clone();
        let logger = logger.clone();
        let cancel_flag = cancel_flag.clone();
        let weak = weak.clone();

        window.on_run_install(move || {
            let Some(w) = weak.upgrade() else { return };
            if w.get_is_running() {
                return;
            }

            // 1. Snapshot selected apps
            let mut selected_ids = Vec::new();
            for i in 0..apps_model.row_count() {
                if let Some(item) = apps_model.row_data(i) {
                    if item.selected {
                        selected_ids.push(item.id.to_string());
                    }
                }
            }

            if selected_ids.is_empty() {
                w.set_status_message("Vui lòng chọn ít nhất một ứng dụng.".into());
                return;
            }

            // 2. Auto-uncheck all selected apps immediately & reset their status
            for i in 0..apps_model.row_count() {
                if let Some(mut item) = apps_model.row_data(i) {
                    if item.selected {
                        item.selected = false;
                        item.status_code = 1;
                        item.status_text = "Đang chờ".into();
                        apps_model.set_row_data(i, item);
                    }
                }
            }
            w.set_selected_count(0);
            w.set_show_summary(false);
            w.set_summary_text("".into());
            w.set_is_running(true);
            w.set_progress_percent(0.0);

            let mode = InstallMode::from(w.get_install_mode());
            let target_dir = PathBuf::from(w.get_custom_path().as_str());
            w.set_status_message(match mode {
                InstallMode::DownloadOnly => "Đang chuẩn bị tải file...".into(),
                InstallMode::Interactive => "Đang chuẩn bị mở Setup...".into(),
                InstallMode::Silent => "Đang chuẩn bị cài đặt...".into(),
            });

            let queue: Vec<ApplicationEntry> = selected_ids
                .iter()
                .filter_map(|id| entries.iter().find(|e| &e.id == id).cloned())
                .collect();

            let token = Arc::new(AtomicBool::new(false));
            if let Ok(mut guard) = cancel_flag.lock() {
                *guard = token.clone();
            }

            logger.clear();
            logger.log("INFO", &format!("Bắt đầu xử lý {} ứng dụng...", queue.len()));

            let weak_bg = weak.clone();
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
                        (2, "Đang tải")
                    } else {
                        (3, "Đang cài")
                    };

                    let w_ui = weak_bg.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(w) = w_ui.upgrade() {
                            w.set_progress_percent(pct_start);
                            w.set_status_message(format!("[{}/{}] Đang xử lý {}...", idx + 1, total, app_name).into());
                            let model = w.get_apps();
                            for i in 0..model.row_count() {
                                if let Some(mut row) = model.row_data(i) {
                                    if row.id.as_str() == app_id {
                                        row.status_code = init_status.0;
                                        row.status_text = init_status.1.into();
                                        model.set_row_data(i, row);
                                        break;
                                    }
                                }
                            }
                        }
                    });

                    let weak_prog = weak_bg.clone();
                    let app_id_prog = app.id.clone();
                    let on_status = move |msg: &str| {
                        let msg_own = msg.to_string();
                        let w_ui = weak_prog.clone();
                        let id_own = app_id_prog.clone();
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(w) = w_ui.upgrade() {
                                w.set_status_message(SharedString::from(msg_own.as_str()));
                                let model = w.get_apps();
                                for i in 0..model.row_count() {
                                    if let Some(mut row) = model.row_data(i) {
                                        if row.id.as_str() == id_own {
                                            row.status_text = SharedString::from(msg_own.as_str());
                                            model.set_row_data(i, row);
                                            break;
                                        }
                                    }
                                }
                            }
                        });
                    };

                    let outcome = install_single_app(app, mode, &target_dir, &token, &logger_bg, &on_status).await;

                    let w_done = weak_bg.clone();
                    let out_clone = outcome.clone();
                    let pct_end = ((idx + 1) as f32 / total as f32) * 100.0;
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(w) = w_done.upgrade() {
                            w.set_progress_percent(pct_end);
                            let model = w.get_apps();
                            for i in 0..model.row_count() {
                                if let Some(mut row) = model.row_data(i) {
                                    if row.id.as_str() == out_clone.app_id {
                                        row.status_code = if out_clone.success {
                                            5
                                        } else if out_clone.skipped {
                                            7
                                        } else {
                                            6
                                        };
                                        row.status_text = if out_clone.success {
                                            "Thành công ✓".into()
                                        } else if out_clone.skipped {
                                            "Đã dừng".into()
                                        } else {
                                            format!("Lỗi: {}", out_clone.message).into()
                                        };
                                        model.set_row_data(i, row);
                                        break;
                                    }
                                }
                            }
                        }
                    });

                    outcomes.push(outcome);
                }

                let ok_count = outcomes.iter().filter(|o| o.success).count();
                let fail_list: Vec<&AppOutcome> = outcomes.iter().filter(|o| !o.success && !o.skipped).collect();
                let fail_count = fail_list.len();

                let mut summary_lines = vec![format!("✓ Thành công: {ok_count} / {total}")];
                if fail_count > 0 {
                    summary_lines.push(format!("✗ Thất bại: {fail_count}"));
                    for f in fail_list {
                        summary_lines.push(format!("  • {}: {}", f.app_name, f.message));
                    }
                }
                if token.load(Ordering::Relaxed) {
                    summary_lines.push("⏹ Đã dừng hàng đợi theo yêu cầu.".into());
                }

                let summary_str = summary_lines.join("\n");
                let final_status = if token.load(Ordering::Relaxed) {
                    format!("Đã dừng ({ok_count}/{total} hoàn thành)")
                } else if fail_count == 0 {
                    format!("Hoàn thành ({ok_count}/{total} ứng dụng thành công)")
                } else {
                    format!("Hoàn thành có lỗi ({ok_count} thành công, {fail_count} lỗi)")
                };

                let w_fin = weak_bg.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(w) = w_fin.upgrade() {
                        w.set_is_running(false);
                        w.set_progress_percent(100.0);
                        w.set_status_message(final_status.into());
                        w.set_summary_text(summary_str.into());
                        w.set_show_summary(true);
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
