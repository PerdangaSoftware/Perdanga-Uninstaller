use crate::bridge::AppItem;
use crate::modal::open_uninstall_modal;
use crate::props::open_properties_modal;
use crate::settings::{load_settings, save_settings, UiSettings};
use crate::state::{
    format_size, get_window_text_string, open_folder_safely, scale, to_wide, unscale,
    CategoryFilter, HDN_ENDDRAG, HDN_ENDTRACKW, ID_CTX_LOCATION, ID_CTX_PROPERTIES,
    ID_CTX_QUIET_UNINSTALL, ID_CTX_UNINSTALL, LVM_GETCOLUMNORDERARRAY, LVM_GETCOLUMNWIDTH,
    LVM_GETHEADER, LVM_SETCOLUMNORDERARRAY, LVM_SETCOLUMNWIDTH, MAIN_STATE, WM_SETREDRAW,
};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::InvalidateRect;
use windows::Win32::UI::Controls::{
    LVCFMT_LEFT, LVCFMT_RIGHT, LVCOLUMNW, LVCOLUMNW_FORMAT, LVCF_FMT,
    LVCF_TEXT, LVCF_WIDTH, LVIF_IMAGE, LVIF_PARAM, LVIF_STATE, LVIF_TEXT, LVITEMW,
    LVM_DELETEALLITEMS, LVM_GETITEMCOUNT, LVM_GETNEXTITEM, LVM_INSERTCOLUMNW, LVM_INSERTITEMW,
    LVM_SETITEMSTATE, LVM_SETITEMW, LVNI_SELECTED, LVIS_SELECTED, NMHDR, NM_CUSTOMDRAW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::Shell::DefSubclassProc;
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, GetParent, SendMessageW,
    SetForegroundWindow, SetWindowTextW, TrackPopupMenu, MF_GRAYED, MF_SEPARATOR, MF_STRING,
    TPM_LEFTALIGN, TPM_RETURNCMD, TPM_TOPALIGN, WM_NOTIFY,
};

pub unsafe extern "system" fn listview_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _uid: usize,
    _ref_data: usize,
) -> LRESULT {
    if msg == WM_NOTIFY && lparam.0 != 0 {
        let nmhdr = &*(lparam.0 as *const NMHDR);
        if nmhdr.code == NM_CUSTOMDRAW || nmhdr.code == HDN_ENDTRACKW || nmhdr.code == HDN_ENDDRAG {
            let hwnd_header = HWND(SendMessageW(hwnd, LVM_GETHEADER, None, None).0 as *mut _);
            if !hwnd_header.0.is_null() && nmhdr.hwndFrom == hwnd_header {
                if let Ok(parent) = GetParent(hwnd) {
                    let res = SendMessageW(parent, WM_NOTIFY, Some(wparam), Some(lparam));
                    if nmhdr.code == NM_CUSTOMDRAW {
                        return res;
                    }
                }
            }
        }
    }
    DefSubclassProc(hwnd, msg, wparam, lparam)
}

pub unsafe fn insert_column(hwnd_list: HWND, index: i32, title: &str, width: i32, fmt: i32) {
    let mut wide = to_wide(title);
    let col = LVCOLUMNW {
        mask: LVCF_FMT | LVCF_WIDTH | LVCF_TEXT,
        fmt: LVCOLUMNW_FORMAT(fmt),
        cx: width,
        pszText: windows::core::PWSTR(wide.as_mut_ptr()),
        ..Default::default()
    };
    SendMessageW(
        hwnd_list,
        LVM_INSERTCOLUMNW,
        Some(WPARAM(index as usize)),
        Some(LPARAM(&col as *const _ as isize)),
    );
}

pub unsafe fn init_main_columns(hwnd_list: HWND, dpi: u32, widths_96: [i32; 5], order: [i32; 5]) {
    insert_column(hwnd_list, 0, "Application", scale(widths_96[0], dpi), LVCFMT_LEFT.0);
    insert_column(hwnd_list, 1, "Publisher", scale(widths_96[1], dpi), LVCFMT_LEFT.0);
    insert_column(hwnd_list, 2, "Version", scale(widths_96[2], dpi), LVCFMT_LEFT.0);
    insert_column(hwnd_list, 3, "Size", scale(widths_96[3], dpi), LVCFMT_RIGHT.0);
    insert_column(hwnd_list, 4, "Install Date", scale(widths_96[4], dpi), LVCFMT_LEFT.0);
    SendMessageW(
        hwnd_list,
        LVM_SETCOLUMNORDERARRAY,
        Some(WPARAM(5)),
        Some(LPARAM(order.as_ptr() as isize)),
    );
}

pub unsafe fn apply_saved_column_widths(hwnd_list: HWND, dpi: u32, widths_96: [i32; 5]) {
    for (idx, w96) in widths_96.into_iter().enumerate() {
        let w = scale(w96.max(40), dpi);
        SendMessageW(hwnd_list, LVM_SETCOLUMNWIDTH, Some(WPARAM(idx)), Some(LPARAM(w as isize)));
    }
}

pub unsafe fn fit_main_columns(hwnd_list: HWND, dpi: u32) {
    let custom = MAIN_STATE.with(|c| c.try_borrow().ok().and_then(|g| g.as_ref().map(|s| s.custom_columns)).unwrap_or(false));
    if custom {
        return;
    }
    let mut rc = windows::Win32::Foundation::RECT::default();
    if windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd_list, &mut rc).is_err() {
        return;
    }
    let client_w = rc.right - rc.left - scale(2, dpi);
    if client_w <= 0 {
        return;
    }
    let mut w_pub = scale(210, dpi);
    let mut w_ver = scale(125, dpi);
    let mut w_size = scale(100, dpi);
    let mut w_date = scale(115, dpi);
    let min_app = scale(210, dpi);
    let fixed_sum = w_pub + w_ver + w_size + w_date;

    let w_app = if client_w >= fixed_sum + min_app {
        client_w - fixed_sum
    } else {
        let ratio = (client_w as f32 / (fixed_sum + min_app) as f32).clamp(0.55, 1.0);
        w_pub = ((w_pub as f32 * ratio).round() as i32).max(scale(105, dpi));
        w_ver = ((w_ver as f32 * ratio).round() as i32).max(scale(80, dpi));
        w_size = ((w_size as f32 * ratio).round() as i32).max(scale(74, dpi));
        w_date = ((w_date as f32 * ratio).round() as i32).max(scale(88, dpi));
        (client_w - w_pub - w_ver - w_size - w_date).max(scale(150, dpi))
    };

    let widths = [w_app, w_pub, w_ver, w_size, w_date];
    for (idx, w) in widths.into_iter().enumerate() {
        SendMessageW(hwnd_list, LVM_SETCOLUMNWIDTH, Some(WPARAM(idx)), Some(LPARAM(w as isize)));
    }
}

pub unsafe fn capture_and_save_table_settings(hwnd_main: HWND) {
    let mut win_rc = windows::Win32::Foundation::RECT::default();
    let has_win_rc = windows::Win32::UI::WindowsAndMessaging::GetWindowRect(hwnd_main, &mut win_rc).is_ok();

    let settings_opt = MAIN_STATE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let state = guard.as_mut()?;

        let mut widths_96 = state.column_widths_96;
        for (idx, slot) in widths_96.iter_mut().enumerate() {
            let px = SendMessageW(state.hwnd_list, LVM_GETCOLUMNWIDTH, Some(WPARAM(idx)), None).0 as i32;
            if px > 20 {
                *slot = unscale(px, state.dpi).max(40);
            }
        }
        state.column_widths_96 = widths_96;

        let mut order = state.column_order;
        let ok = SendMessageW(
            state.hwnd_list,
            LVM_GETCOLUMNORDERARRAY,
            Some(WPARAM(5)),
            Some(LPARAM(order.as_mut_ptr() as isize)),
        )
        .0;
        if ok != 0 {
            state.column_order = order;
        }

        let (win_w, win_h) = if has_win_rc {
            let w = unscale(win_rc.right - win_rc.left, state.dpi);
            let h = unscale(win_rc.bottom - win_rc.top, state.dpi);
            if w >= 600 && h >= 400 {
                (Some(w), Some(h))
            } else {
                (None, None)
            }
        } else {
            (None, None)
        };

        Some(UiSettings {
            column_widths_96: if state.custom_columns { Some(state.column_widths_96) } else { None },
            column_order: Some(state.column_order),
            sort_col: Some(state.sort_col),
            sort_asc: Some(state.sort_asc),
            window_width: win_w,
            window_height: win_h,
            create_restore_point: load_settings().create_restore_point,
            highlight_enabled: Some(state.highlight_enabled),
        })
    });

    if let Some(settings) = settings_opt {
        save_settings(&settings);
    }
}

pub unsafe fn set_subitem_text(hwnd_list: HWND, row: i32, col: i32, text: &str) {
    let mut wide = to_wide(text);
    let item = LVITEMW {
        mask: LVIF_TEXT,
        iItem: row,
        iSubItem: col,
        pszText: windows::core::PWSTR(wide.as_mut_ptr()),
        ..Default::default()
    };
    SendMessageW(
        hwnd_list,
        LVM_SETITEMW,
        Some(WPARAM(0)),
        Some(LPARAM(&item as *const _ as isize)),
    );
}

pub fn switch_category(cat: CategoryFilter) {
    let tabs = MAIN_STATE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let state = guard.as_mut()?;
        if state.category == cat {
            return None;
        }
        state.category = cat;
        Some([
            state.hwnd_tab_apps,
            state.hwnd_tab_windows,
            state.hwnd_tab_drivers,
            state.hwnd_tab_components,
            state.hwnd_tab_all,
        ])
    });
    if let Some(tabs) = tabs {
        unsafe {
            for tab in tabs {
                let _ = InvalidateRect(Some(tab), None, false);
            }
        }
    }
    refresh_list_filter_and_sort();
    update_selection_ui();
}

pub fn update_tab_labels() {
    MAIN_STATE.with(|cell| {
        if let Some(state) = cell.borrow().as_ref() {
            let mut count_apps = 0usize;
            let mut count_win = 0usize;
            let mut count_drv = 0usize;
            let mut count_comp = 0usize;
            for app in &state.apps {
                match app.category.as_str() {
                    "windows" => count_win += 1,
                    "drivers" => count_drv += 1,
                    "components" => count_comp += 1,
                    _ => count_apps += 1,
                }
            }
            let total = state.apps.len();
            let labels = [
                (state.hwnd_tab_apps, format!("Apps ({count_apps})")),
                (state.hwnd_tab_windows, format!("Windows ({count_win})")),
                (state.hwnd_tab_drivers, format!("Drivers ({count_drv})")),
                (state.hwnd_tab_components, format!("Components ({count_comp})")),
                (state.hwnd_tab_all, format!("All ({total})")),
            ];
            unsafe {
                for (hwnd, text) in labels {
                    let _ = SetWindowTextW(hwnd, PCWSTR(to_wide(&text).as_ptr()));
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
        }
    });
}

pub fn refresh_list_filter_and_sort() {
    let updated = MAIN_STATE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some(state) = guard.as_mut() else {
            return false;
        };

        let query = get_window_text_string(state.hwnd_search).trim().to_lowercase();
        let cat = state.category;
        let mut indices: Vec<usize> = state
            .apps
            .iter()
            .enumerate()
            .filter(|(_, app)| {
                let cat_match = match cat {
                    CategoryFilter::Apps => app.category == "apps",
                    CategoryFilter::Windows => app.category == "windows",
                    CategoryFilter::Drivers => app.category == "drivers",
                    CategoryFilter::Components => app.category == "components",
                    CategoryFilter::All => true,
                };
                if !cat_match {
                    return false;
                }
                query.is_empty()
                    || app.name.to_lowercase().contains(&query)
                    || app.publisher.to_lowercase().contains(&query)
                    || app.version.to_lowercase().contains(&query)
            })
            .map(|(i, _)| i)
            .collect();

        let col = state.sort_col;
        let asc = state.sort_asc;
        indices.sort_by(|&a_idx, &b_idx| {
            let a = &state.apps[a_idx];
            let b = &state.apps[b_idx];
            let ord = match col {
                1 => a.publisher.to_lowercase().cmp(&b.publisher.to_lowercase()),
                2 => a.version.to_lowercase().cmp(&b.version.to_lowercase()),
                3 => a.size_kb.cmp(&b.size_kb),
                4 => a.install_date.cmp(&b.install_date),
                _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            };
            if asc { ord } else { ord.reverse() }
        });

        state.visible_indices = indices;
        true
    });

    if !updated {
        return;
    }

    MAIN_STATE.with(|cell| {
        let guard = cell.borrow();
        let Some(state) = guard.as_ref() else {
            return;
        };
        unsafe {
            SendMessageW(state.hwnd_list, WM_SETREDRAW, Some(WPARAM(0)), Some(LPARAM(0)));
            SendMessageW(state.hwnd_list, LVM_DELETEALLITEMS, Some(WPARAM(0)), Some(LPARAM(0)));

            for (row_idx, &app_idx) in state.visible_indices.iter().enumerate() {
                let app = &state.apps[app_idx];
                let icon_idx = *state.app_icon_indices.get(app_idx).unwrap_or(&-1);

                let mut name_w = to_wide(&app.name);
                let item = LVITEMW {
                    mask: LVIF_TEXT | LVIF_IMAGE | LVIF_PARAM,
                    iItem: row_idx as i32,
                    iSubItem: 0,
                    pszText: windows::core::PWSTR(name_w.as_mut_ptr()),
                    iImage: icon_idx,
                    lParam: LPARAM(app_idx as isize),
                    ..Default::default()
                };
                SendMessageW(
                    state.hwnd_list,
                    LVM_INSERTITEMW,
                    Some(WPARAM(0)),
                    Some(LPARAM(&item as *const _ as isize)),
                );

                set_subitem_text(
                    state.hwnd_list,
                    row_idx as i32,
                    1,
                    if app.publisher.is_empty() { "—" } else { &app.publisher },
                );
                set_subitem_text(
                    state.hwnd_list,
                    row_idx as i32,
                    2,
                    if app.version.is_empty() { "—" } else { &app.version },
                );
                let size_str = format_size(app.size_kb);
                set_subitem_text(state.hwnd_list, row_idx as i32, 3, &size_str);
                set_subitem_text(
                    state.hwnd_list,
                    row_idx as i32,
                    4,
                    if app.install_date.is_empty() { "—" } else { &app.install_date },
                );
            }

            SendMessageW(state.hwnd_list, WM_SETREDRAW, Some(WPARAM(1)), Some(LPARAM(0)));
            fit_main_columns(state.hwnd_list, state.dpi);
        }
    });

    update_selection_ui();
}

pub fn get_selected_rows(hwnd_list: HWND) -> Vec<i32> {
    let mut rows = Vec::new();
    let mut current: isize = -1;
    unsafe {
        loop {
            let next = SendMessageW(
                hwnd_list,
                LVM_GETNEXTITEM,
                Some(WPARAM(current as usize)),
                Some(LPARAM(LVNI_SELECTED as isize)),
            )
            .0;
            if next < 0 {
                break;
            }
            rows.push(next as i32);
            current = next;
        }
    }
    rows
}

pub fn get_selected_apps() -> Vec<AppItem> {
    MAIN_STATE.with(|cell| {
        let Ok(guard) = cell.try_borrow() else {
            return Vec::new();
        };
        let Some(state) = guard.as_ref() else {
            return Vec::new();
        };
        get_selected_rows(state.hwnd_list)
            .into_iter()
            .filter_map(|row| {
                let app_idx = *state.visible_indices.get(row as usize)?;
                state.apps.get(app_idx).cloned()
            })
            .collect()
    })
}

pub fn get_app_by_row(row_idx: i32) -> Option<AppItem> {
    MAIN_STATE.with(|cell| {
        let guard = cell.borrow();
        let state = guard.as_ref()?;
        let app_idx = *state.visible_indices.get(row_idx as usize)?;
        state.apps.get(app_idx).cloned()
    })
}

pub unsafe fn select_all_rows(hwnd_list: HWND) {
    let count = SendMessageW(hwnd_list, LVM_GETITEMCOUNT, None, None).0 as i32;
    let item = LVITEMW {
        mask: LVIF_STATE,
        state: LVIS_SELECTED,
        stateMask: LVIS_SELECTED,
        ..Default::default()
    };
    for i in 0..count {
        SendMessageW(
            hwnd_list,
            LVM_SETITEMSTATE,
            Some(WPARAM(i as usize)),
            Some(LPARAM(&item as *const _ as isize)),
        );
    }
    update_selection_ui();
}

pub fn update_selection_ui() {
    MAIN_STATE.with(|cell| {
        if let Ok(guard) = cell.try_borrow() {
            if let Some(state) = guard.as_ref() {
                let selected_rows = get_selected_rows(state.hwnd_list);
                let mut uninstallable = 0usize;
                let mut total_selected_kb = 0i64;
                for row in &selected_rows {
                    if let Some(&idx) = state.visible_indices.get(*row as usize) {
                        if let Some(app) = state.apps.get(idx) {
                            if app.uninstall_possible {
                                uninstallable += 1;
                            }
                            total_selected_kb += app.size_kb.max(0);
                        }
                    }
                }

                let btn_label = if uninstallable > 1 {
                    format!("Uninstall ({uninstallable})")
                } else {
                    "Uninstall".to_string()
                };

                unsafe {
                    let _ = SetWindowTextW(state.hwnd_uninstall, PCWSTR(to_wide(&btn_label).as_ptr()));
                    let _ = EnableWindow(state.hwnd_uninstall, !state.busy && uninstallable > 0);
                    let _ = InvalidateRect(Some(state.hwnd_uninstall), None, false);

                    if !state.busy {
                        let status_str = if selected_rows.is_empty() {
                            format!("Showing {} of {} programs", state.visible_indices.len(), state.apps.len())
                        } else {
                            format!(
                                "Selected {} ({})  |  Showing {} of {}",
                                selected_rows.len(),
                                format_size(total_selected_kb),
                                state.visible_indices.len(),
                                state.apps.len()
                            )
                        };
                        let _ = SetWindowTextW(state.hwnd_status, PCWSTR(to_wide(&status_str).as_ptr()));
                    }
                }
            }
        }
    });
}

pub unsafe fn uninstall_selected_rows(hwnd_main: HWND, quiet: bool) {
    let apps: Vec<AppItem> = get_selected_apps()
        .into_iter()
        .filter(|a| a.uninstall_possible)
        .collect();
    if !apps.is_empty() {
        open_uninstall_modal(hwnd_main, apps, quiet);
    }
}

pub unsafe fn show_row_context_menu(hwnd_main: HWND, row_idx: i32) {
    let mut selected = get_selected_apps();
    let clicked_app = get_app_by_row(row_idx);
    if let Some(ref clicked) = clicked_app {
        if !selected.iter().any(|a| a.id == clicked.id) {
            selected = vec![clicked.clone()];
        }
    }
    if selected.is_empty() {
        return;
    }

    let uninstallable: Vec<AppItem> = selected.iter().filter(|a| a.uninstall_possible).cloned().collect();
    let quiet_possible = uninstallable.iter().any(|a| a.quiet_uninstall_possible);
    let single_location = if selected.len() == 1 {
        let loc = selected[0].install_location.trim();
        if !loc.is_empty() && std::path::Path::new(loc).exists() {
            Some(loc.to_string())
        } else {
            None
        }
    } else {
        None
    };

    let Ok(hmenu) = CreatePopupMenu() else {
        return;
    };

    let uninstall_label = if uninstallable.len() > 1 {
        format!("Uninstall selected ({})", uninstallable.len())
    } else {
        "Uninstall".to_string()
    };
    let flags_uninstall = if uninstallable.is_empty() {
        MF_STRING | MF_GRAYED
    } else {
        MF_STRING
    };
    let _ = AppendMenuW(
        hmenu,
        flags_uninstall,
        ID_CTX_UNINSTALL as usize,
        PCWSTR(to_wide(&uninstall_label).as_ptr()),
    );

    let quiet_label = if uninstallable.len() > 1 {
        format!("Quiet uninstall ({})", uninstallable.len())
    } else {
        "Quiet uninstall".to_string()
    };
    let flags_quiet = if quiet_possible {
        MF_STRING
    } else {
        MF_STRING | MF_GRAYED
    };
    let _ = AppendMenuW(
        hmenu,
        flags_quiet,
        ID_CTX_QUIET_UNINSTALL as usize,
        PCWSTR(to_wide(&quiet_label).as_ptr()),
    );

    if single_location.is_some() || selected.len() == 1 {
        let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
    }
    if single_location.is_some() {
        let _ = AppendMenuW(
            hmenu,
            MF_STRING,
            ID_CTX_LOCATION as usize,
            PCWSTR(to_wide("Open install location").as_ptr()),
        );
    }
    if selected.len() == 1 {
        let _ = AppendMenuW(
            hmenu,
            MF_STRING,
            ID_CTX_PROPERTIES as usize,
            PCWSTR(to_wide("Properties").as_ptr()),
        );
    }

    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    let _ = SetForegroundWindow(hwnd_main);
    let cmd = TrackPopupMenu(
        hmenu,
        TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD,
        pt.x,
        pt.y,
        Some(0),
        hwnd_main,
        None,
    );
    let _ = DestroyMenu(hmenu);

    match cmd.0 as u32 {
        ID_CTX_UNINSTALL if !uninstallable.is_empty() => {
            open_uninstall_modal(hwnd_main, uninstallable, false);
        }
        ID_CTX_QUIET_UNINSTALL if !uninstallable.is_empty() => {
            open_uninstall_modal(hwnd_main, uninstallable, true);
        }
        ID_CTX_LOCATION => {
            if let Some(loc) = single_location {
                open_folder_safely(&loc);
            }
        }
        ID_CTX_PROPERTIES if selected.len() == 1 => {
            open_properties_modal(hwnd_main, &selected[0]);
        }
        _ => {}
    }
}
