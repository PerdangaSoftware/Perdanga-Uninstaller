use crate::bridge::{
    AppItem, DeleteFailure, DeleteLeftoversResult, LeftoverItem, ScanLeftoversResponse,
};
use crate::layout::layout_modal_window;
use crate::listview::{insert_column, listview_subclass_proc, set_subitem_text};
use crate::regtree::{
    collect_checked_tree_ids, create_registry_tree, handle_tree_checkbox_click,
    handle_tree_custom_draw, populate_registry_tree, set_all_tree_checked,
};
use crate::settings::{load_settings, save_settings};
use crate::start_load_apps;
use crate::state::{
    create_dpi_font, create_owner_button, delete_font_if_valid, format_bytes, format_size,
    get_window_dpi, open_folder_safely, post_string_message, scale, to_wide, LeftoverTab,
    ModalPhase, ModalState, UninstallCompletePayload, HDN_ENDTRACKW, ID_MODAL_CANCEL,
    ID_MODAL_DELETE, ID_MODAL_DONE, ID_MODAL_LIST_FILES, ID_MODAL_LIST_REGISTRY,
    ID_MODAL_OPEN_BACKUP, ID_MODAL_PATH_BAR, ID_MODAL_RESTORE_TOGGLE, ID_MODAL_SAFE_ONLY,
    ID_MODAL_SCAN_ANYWAY, ID_MODAL_SELECT_ALL, ID_MODAL_SKIP, ID_MODAL_START_UNINSTALL,
    ID_MODAL_STATUS, ID_MODAL_TAB_FILES, ID_MODAL_TAB_REGISTRY, ID_MODAL_TAB_SUMMARY,
    ID_MODAL_TITLE, LVM_GETHEADER, MAIN_STATE, TIMER_MODAL_PROGRESS, WM_APP_DELETE_DONE,
    WM_APP_MODAL_PROGRESS, WM_APP_SCAN_DONE, WM_APP_UNINSTALL_DONE, WM_SETREDRAW,
};
use crate::theme::{
    apply_dark_listview_theme, draw_button, draw_header_cell, draw_indeterminate_progress,
    draw_modal_summary_card, draw_rounded_card, draw_row_accent_bar, enable_dark_title_bar,
    install_header_dark_subclass, row_highlight_colors, ButtonStyle, COLOR_BG, COLOR_BORDER,
    COLOR_BORDER_SUB, COLOR_CARD, COLOR_CYAN, COLOR_INPUT, COLOR_ROW_ALT, COLOR_ROW_SELECTED,
    COLOR_SUCCESS, COLOR_TEXT, COLOR_TEXT_MUTED, COLOR_WARN,
};
use std::sync::Arc;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect, InvalidateRect,
    SelectObject, SetBkColor, SetBkMode, SetTextColor, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX,
    DT_SINGLELINE, DT_VCENTER, HBRUSH, HFONT, HGDIOBJ, PAINTSTRUCT, TRANSPARENT,
};
use windows::Win32::UI::Controls::{
    CDDS_ITEMPREPAINT, CDDS_PREPAINT, CDIS_SELECTED, CDRF_DODEFAULT, CDRF_NOTIFYITEMDRAW,
    CDRF_SKIPDEFAULT, DRAWITEMSTRUCT, ImageList_Create, ImageList_Destroy, ILC_COLOR32,
    LIST_VIEW_ITEM_STATE_FLAGS, LVCFMT_LEFT, LVCFMT_RIGHT, LVIF_STATE, LVIF_TEXT, LVITEMW,
    LVM_DELETEALLITEMS, LVM_GETITEMCOUNT, LVM_GETITEMSTATE, LVM_INSERTITEMW,
    LVM_GETNEXTITEM, LVM_SETEXTENDEDLISTVIEWSTYLE, LVM_SETIMAGELIST, LVM_SETITEMSTATE,
    LVN_ITEMCHANGED, LVNI_SELECTED, LVSIL_SMALL, LVIS_SELECTED, LVIS_STATEIMAGEMASK,
    LVS_EX_CHECKBOXES, LVS_EX_DOUBLEBUFFER, LVS_EX_FULLROWSELECT, LVS_EX_HEADERDRAGDROP,
    LVS_EX_INFOTIP, LVS_EX_LABELTIP, LVS_REPORT, LVS_SHOWSELALWAYS, LVS_SINGLESEL, NMCUSTOMDRAW,
    NMHDR, NMLISTVIEW, NMLVCUSTOMDRAW, NMTREEVIEWW, NM_CLICK, NM_CUSTOMDRAW, TVM_SETITEMHEIGHT,
    TVN_SELCHANGEDW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::Shell::SetWindowSubclass;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetWindowLongPtrW,
    GetWindowRect, KillTimer, LoadCursorW, LoadIconW, MessageBoxW, PostMessageW, RegisterClassW,
    SendMessageW, SetForegroundWindow, SetTimer, SetWindowLongPtrW, SetWindowPos, SetWindowTextW,
    ShowWindow, SystemParametersInfoW, CW_USEDEFAULT, ES_AUTOHSCROLL, ES_READONLY, GWLP_USERDATA,
    HMENU, IDC_ARROW, MB_ICONERROR, MB_OK, MINMAXINFO, SPI_GETWORKAREA, SWP_NOACTIVATE,
    SWP_NOZORDER, SW_HIDE, SW_SHOW, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WINDOW_STYLE, WM_CLOSE,
    WM_COMMAND, WM_CTLCOLOREDIT, WM_CTLCOLORSTATIC, WM_DESTROY, WM_DPICHANGED, WM_DRAWITEM,
    WM_ERASEBKGND, WM_GETMINMAXINFO, WM_KEYDOWN, WM_NCDESTROY, WM_NOTIFY, WM_PAINT, WM_SETFONT,
    WM_SIZE, WM_TIMER, WNDCLASSW, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN, WS_MAXIMIZEBOX,
    WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP, WS_THICKFRAME, WS_VISIBLE,
};

unsafe fn create_modal_listview(parent: HWND, id: usize, font: windows::Win32::Graphics::Gdi::HFONT, img_list: windows::Win32::UI::Controls::HIMAGELIST) -> (HWND, HWND) {
    let hwnd_list = CreateWindowExW(
        Default::default(),
        w!("SysListView32"),
        w!(""),
        WS_CHILD | WS_TABSTOP | WINDOW_STYLE(LVS_REPORT | LVS_SHOWSELALWAYS),
        0,
        0,
        100,
        100,
        Some(parent),
        Some(HMENU(id as *mut _)),
        None,
        None,
    )
    .unwrap();
    SendMessageW(hwnd_list, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
    SendMessageW(
        hwnd_list,
        LVM_SETEXTENDEDLISTVIEWSTYLE,
        Some(WPARAM(0)),
        Some(LPARAM(
            (LVS_EX_CHECKBOXES
                | LVS_EX_FULLROWSELECT
                | LVS_EX_DOUBLEBUFFER
                | LVS_EX_HEADERDRAGDROP
                | LVS_EX_LABELTIP
                | LVS_EX_INFOTIP) as isize,
        )),
    );
    let hwnd_header = HWND(SendMessageW(hwnd_list, LVM_GETHEADER, None, None).0 as *mut _);
    apply_dark_listview_theme(hwnd_list, hwnd_header);
    install_header_dark_subclass(hwnd_header);
    let _ = SetWindowSubclass(hwnd_list, Some(listview_subclass_proc), 1, 0);
    SendMessageW(
        hwnd_list,
        LVM_SETIMAGELIST,
        Some(WPARAM(LVSIL_SMALL as usize)),
        Some(LPARAM(img_list.0)),
    );
    (hwnd_list, hwnd_header)
}

pub unsafe fn open_uninstall_modal(main_hwnd: HWND, apps: Vec<AppItem>, quiet: bool) {
    let tuple = MAIN_STATE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let state = guard.as_mut()?;
        if state.busy || apps.is_empty() {
            return None;
        }
        state.busy = true;
        Some((Arc::clone(&state.bridge), state.dpi))
    });

    let Some((bridge, main_dpi)) = tuple else {
        return;
    };

    let _ = EnableWindow(main_hwnd, false);

    let title_str = if apps.len() == 1 {
        format!("Uninstall — {}", apps[0].name)
    } else {
        format!("Uninstall — {} applications", apps.len())
    };
    let heading_str = if apps.len() == 1 {
        apps[0].name.clone()
    } else {
        format!("{} applications selected", apps.len())
    };

    let hinstance = windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap();
    let modal_hwnd = CreateWindowExW(
        Default::default(),
        w!("PerdangaModalWindow"),
        PCWSTR(to_wide(&title_str).as_ptr()),
        WS_CAPTION
            | WS_SYSMENU
            | WS_THICKFRAME
            | WS_MINIMIZEBOX
            | WS_MAXIMIZEBOX
            | WS_CLIPCHILDREN
            | WS_VISIBLE,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        scale(820, main_dpi),
        scale(560, main_dpi),
        Some(main_hwnd),
        None,
        Some(hinstance.into()),
        None,
    )
    .expect("Failed to create modal window");
    enable_dark_title_bar(modal_hwnd);

    let dpi = get_window_dpi(modal_hwnd);
    let font_title = create_dpi_font(13, 600, dpi);
    let font_body = create_dpi_font(10, 400, dpi);
    let font_small = create_dpi_font(9, 400, dpi);
    let font_semibold = create_dpi_font(10, 600, dpi);

    let modal_title = CreateWindowExW(
        Default::default(),
        w!("STATIC"),
        PCWSTR(to_wide(&heading_str).as_ptr()),
        WS_CHILD | WS_VISIBLE,
        0,
        0,
        100,
        24,
        Some(modal_hwnd),
        Some(HMENU(ID_MODAL_TITLE as *mut _)),
        None,
        None,
    )
    .unwrap();
    SendMessageW(modal_title, WM_SETFONT, Some(WPARAM(font_title.0 as usize)), Some(LPARAM(1)));

    let initial_status = if quiet {
        "Confirm quiet uninstallation"
    } else {
        "Confirm uninstallation"
    };
    let modal_status = CreateWindowExW(
        Default::default(),
        w!("STATIC"),
        PCWSTR(to_wide(initial_status).as_ptr()),
        WS_CHILD | WS_VISIBLE,
        0,
        0,
        100,
        20,
        Some(modal_hwnd),
        Some(HMENU(ID_MODAL_STATUS as *mut _)),
        None,
        None,
    )
    .unwrap();
    SendMessageW(modal_status, WM_SETFONT, Some(WPARAM(font_body.0 as usize)), Some(LPARAM(1)));

    let hwnd_tab_files = create_owner_button(modal_hwnd, ID_MODAL_TAB_FILES, "Files (0)", font_semibold);
    let hwnd_tab_registry = create_owner_button(modal_hwnd, ID_MODAL_TAB_REGISTRY, "Registry (0)", font_semibold);
    let hwnd_tab_summary = CreateWindowExW(
        Default::default(),
        w!("STATIC"),
        w!(""),
        WS_CHILD | WINDOW_STYLE(0x0002),
        0,
        0,
        200,
        20,
        Some(modal_hwnd),
        Some(HMENU(ID_MODAL_TAB_SUMMARY as *mut _)),
        None,
        None,
    )
    .unwrap();
    SendMessageW(hwnd_tab_summary, WM_SETFONT, Some(WPARAM(font_small.0 as usize)), Some(LPARAM(1)));

    let modal_img_list = ImageList_Create(1, scale(24, dpi).max(18), ILC_COLOR32, 1, 1);

    let (hwnd_list_files, hwnd_header_files) =
        create_modal_listview(modal_hwnd, ID_MODAL_LIST_FILES, font_body, modal_img_list);
    insert_column(hwnd_list_files, 0, "Path", scale(480, dpi), LVCFMT_LEFT.0);
    insert_column(hwnd_list_files, 1, "Size", scale(92, dpi), LVCFMT_RIGHT.0);
    insert_column(hwnd_list_files, 2, "Modified", scale(134, dpi), LVCFMT_LEFT.0);

    let hwnd_tree_registry = create_registry_tree(modal_hwnd, ID_MODAL_LIST_REGISTRY, font_body, dpi);

    let hwnd_path_bar = CreateWindowExW(
        Default::default(),
        w!("EDIT"),
        w!(""),
        WS_CHILD | WS_TABSTOP | WINDOW_STYLE((ES_AUTOHSCROLL | ES_READONLY) as u32),
        0,
        0,
        400,
        18,
        Some(modal_hwnd),
        Some(HMENU(ID_MODAL_PATH_BAR as *mut _)),
        None,
        None,
    )
    .unwrap();
    SendMessageW(hwnd_path_bar, WM_SETFONT, Some(WPARAM(font_small.0 as usize)), Some(LPARAM(1)));

    let create_restore_point = load_settings().create_restore_point.unwrap_or(false);
    let restore_label = format_restore_toggle_label(create_restore_point);

    let modal_delete = create_owner_button(modal_hwnd, ID_MODAL_DELETE, "Delete selected", font_semibold);
    let modal_skip = create_owner_button(modal_hwnd, ID_MODAL_SKIP, "Skip", font_semibold);
    let modal_done = create_owner_button(modal_hwnd, ID_MODAL_DONE, "Done", font_semibold);
    let modal_scan_anyway = create_owner_button(modal_hwnd, ID_MODAL_SCAN_ANYWAY, "Scan leftovers anyway", font_semibold);
    let modal_select_all = create_owner_button(modal_hwnd, ID_MODAL_SELECT_ALL, "Select all", font_semibold);
    let modal_safe_only = create_owner_button(modal_hwnd, ID_MODAL_SAFE_ONLY, "Deselect all", font_semibold);
    let modal_open_backup = create_owner_button(modal_hwnd, ID_MODAL_OPEN_BACKUP, "Open backups", font_semibold);
    let modal_cancel = create_owner_button(modal_hwnd, ID_MODAL_CANCEL, "Cancel", font_semibold);
    let modal_restore_toggle = create_owner_button(modal_hwnd, ID_MODAL_RESTORE_TOGGLE, &restore_label, font_semibold);
    let modal_start = create_owner_button(modal_hwnd, ID_MODAL_START_UNINSTALL, "Start Uninstall", font_semibold);

    let confirm_detail = build_confirm_detail(&apps, quiet);

    let mut state = Box::new(ModalState {
        bridge: Arc::clone(&bridge),
        dpi,
        main_hwnd,
        apps: apps.clone(),
        hwnd_title: modal_title,
        hwnd_status: modal_status,
        hwnd_tab_files,
        hwnd_tab_registry,
        hwnd_tab_summary,
        hwnd_list_files,
        hwnd_header_files,
        hwnd_tree_registry,
        hwnd_path_bar,
        hwnd_delete: modal_delete,
        hwnd_skip: modal_skip,
        hwnd_done: modal_done,
        hwnd_scan_anyway: modal_scan_anyway,
        hwnd_select_all: modal_select_all,
        hwnd_safe_only: modal_safe_only,
        hwnd_open_backup: modal_open_backup,
        hwnd_cancel: modal_cancel,
        hwnd_restore_toggle: modal_restore_toggle,
        hwnd_start: modal_start,
        quiet,
        create_restore_point,
        font_title,
        font_body,
        font_small,
        font_semibold,
        brush_bg: CreateSolidBrush(COLOR_BG),
        brush_input: CreateSolidBrush(COLOR_INPUT),
        image_list: modal_img_list,
        card_rect: RECT::default(),
        path_rect: RECT::default(),
        progress_rect: RECT::default(),
        phase: ModalPhase::ConfirmUninstall,
        active_tab: LeftoverTab::Files,
        custom_file_cols: false,
        syncing_checks: false,
        progress_phase: 0,
        file_leftovers: Vec::new(),
        registry_leftovers: Vec::new(),
        registry_bindings: Vec::new(),
        tree_node_paths: Vec::new(),
        total_folders: 0,
        total_files: 0,
        total_file_bytes: 0,
        reg_keys_count: 0,
        reg_values_count: 0,
        max_content_chars: 60,
        backup_dir: String::new(),
        summary_heading: "Ready to uninstall?".to_string(),
        summary_detail: confirm_detail,
        show_failed_list: false,
    });

    layout_modal_window(modal_hwnd, &mut state);
    sync_modal_controls(&state);

    let raw_state = Box::into_raw(state);
    SetWindowLongPtrW(modal_hwnd, GWLP_USERDATA, raw_state as isize);

    MAIN_STATE.with(|cell| {
        if let Some(main_state) = cell.borrow_mut().as_mut() {
            main_state.hwnd_modal = Some(modal_hwnd);
        }
    });
}

fn format_restore_toggle_label(enabled: bool) -> String {
    if enabled {
        "[✓] Create Restore Point".to_string()
    } else {
        "[  ] Create Restore Point".to_string()
    }
}

fn build_confirm_detail(apps: &[AppItem], quiet: bool) -> String {
    let mode = if quiet { "Quiet mode (no installer UI if supported)" } else { "Standard uninstaller" };
    if apps.len() == 1 {
        let app = &apps[0];
        let pub_str = if app.publisher.is_empty() { "—" } else { &app.publisher };
        let ver_str = if app.version.is_empty() { "—" } else { &app.version };
        let size_str = format_size(app.size_kb);
        format!(
            "Publisher: {pub_str}\r\nVersion: {ver_str}  ·  Size: {size_str}\r\nMode: {mode}\r\n\r\nAfter the built-in uninstaller finishes, Perdanga Uninstaller will scan for remaining files and registry entries."
        )
    } else {
        let total_kb: i64 = apps.iter().map(|a| a.size_kb.max(0)).sum();
        format!(
            "Selected applications: {}  ·  Total size: {}\r\nMode: {mode}\r\n\r\nAfter the built-in uninstallers finish, Perdanga Uninstaller will scan for remaining files and registry entries.",
            apps.len(),
            format_size(total_kb)
        )
    }
}

unsafe fn begin_uninstall_execution(hwnd: HWND, state: &mut ModalState) {
    state.phase = ModalPhase::Uninstalling;
    state.progress_phase = 0;
    state.summary_heading = if state.create_restore_point {
        "Creating System Restore Point...".to_string()
    } else {
        "Running uninstaller...".to_string()
    };
    state.summary_detail = "Waiting for the operation to complete. Please follow any prompts shown by the installer.".to_string();

    let status_text = if state.create_restore_point {
        "Creating Windows System Restore Point..."
    } else if state.quiet {
        "Starting quiet uninstaller..."
    } else {
        "Running uninstaller..."
    };
    let _ = SetWindowTextW(state.hwnd_status, PCWSTR(to_wide(status_text).as_ptr()));
    sync_modal_controls(state);
    SetTimer(Some(hwnd), TIMER_MODAL_PROGRESS, 35, None);
    let _ = InvalidateRect(Some(hwnd), None, true);

    let bridge = Arc::clone(&state.bridge);
    let app_ids: Vec<String> = state.apps.iter().map(|a| a.id.clone()).collect();
    let quiet = state.quiet;
    let create_restore_point = state.create_restore_point;
    let modal_hwnd_raw = hwnd.0 as isize;

    std::thread::spawn(move || {
        let modal_hwnd = HWND(modal_hwnd_raw as *mut _);
        let payload = match bridge.uninstall_and_wait(&app_ids, quiet, create_restore_point, |stage| {
            post_string_message(modal_hwnd, WM_APP_MODAL_PROGRESS, stage.to_string());
        }) {
            Ok(res) if res.success => UninstallCompletePayload {
                success: true,
                summary_error: None,
            },
            Ok(res) => UninstallCompletePayload {
                success: false,
                summary_error: Some(
                    res.error
                        .unwrap_or_else(|| format!("Uninstallation did not complete ({}).", res.status)),
                ),
            },
            Err(err) => UninstallCompletePayload {
                success: false,
                summary_error: Some(err),
            },
        };

        let raw = Box::into_raw(Box::new(payload));
        if PostMessageW(Some(modal_hwnd), WM_APP_UNINSTALL_DONE, WPARAM(0), LPARAM(raw as isize)).is_err() {
            drop(Box::from_raw(raw));
        }
    });
}

unsafe fn start_leftovers_scan(hwnd: HWND, state: &mut ModalState) {
    state.phase = ModalPhase::Scanning;
    state.show_failed_list = false;
    state.progress_phase = 0;
    state.summary_heading = "Scanning for leftovers...".to_string();
    state.summary_detail = "Checking registry keys, values, shortcuts, and installation folders for remaining items.".to_string();
    let _ = SetWindowTextW(
        state.hwnd_status,
        PCWSTR(to_wide("Scanning registry and disk leftovers...").as_ptr()),
    );
    layout_modal_window(hwnd, state);
    sync_modal_controls(state);
    SetTimer(Some(hwnd), TIMER_MODAL_PROGRESS, 35, None);
    let _ = InvalidateRect(Some(hwnd), None, true);

    let bridge = Arc::clone(&state.bridge);
    let app_ids: Vec<String> = state.apps.iter().map(|a| a.id.clone()).collect();
    let modal_hwnd_raw = hwnd.0 as isize;
    std::thread::spawn(move || {
        let modal_hwnd = HWND(modal_hwnd_raw as *mut _);
        let leftovers = bridge.scan_leftovers(&app_ids, |stage| {
            post_string_message(modal_hwnd, WM_APP_MODAL_PROGRESS, stage.to_string());
        });
        let raw = Box::into_raw(Box::new(leftovers));
        if PostMessageW(Some(modal_hwnd), WM_APP_SCAN_DONE, WPARAM(0), LPARAM(raw as isize)).is_err() {
            drop(Box::from_raw(raw));
        }
    });
}

unsafe fn update_modal_tab_summary(state: &ModalState) {
    let summary = match state.active_tab {
        LeftoverTab::Files => {
            if state.total_file_bytes > 0 {
                format!(
                    "Folders: {}  ·  Files: {}  ·  {}",
                    state.total_folders,
                    state.total_files,
                    format_bytes(state.total_file_bytes)
                )
            } else {
                format!("Folders: {}  ·  Files: {}", state.total_folders, state.total_files)
            }
        }
        LeftoverTab::Registry => {
            format!("Keys: {}  ·  Values: {}", state.reg_keys_count, state.reg_values_count)
        }
    };
    let _ = SetWindowTextW(state.hwnd_tab_summary, PCWSTR(to_wide(&summary).as_ptr()));
    let _ = InvalidateRect(Some(state.hwnd_tab_summary), None, true);
}

unsafe fn refresh_default_path_bar(state: &ModalState) {
    let text = match state.active_tab {
        LeftoverTab::Files => state
            .file_leftovers
            .first()
            .map(|i| format!("Path: {}", i.path))
            .unwrap_or_default(),
        LeftoverTab::Registry => state
            .registry_leftovers
            .first()
            .map(|i| {
                if i.value_name.is_empty() {
                    format!("Path: {}", i.path)
                } else {
                    format!("Path: {}\\{}", i.path, i.value_name)
                }
            })
            .unwrap_or_default(),
    };
    let _ = SetWindowTextW(state.hwnd_path_bar, PCWSTR(to_wide(&text).as_ptr()));
}

unsafe fn sync_modal_controls(state: &ModalState) {
    let show = |h: HWND, visible: bool| {
        let _ = ShowWindow(h, if visible { SW_SHOW } else { SW_HIDE });
    };

    let show_path_bar = matches!(state.phase, ModalPhase::ShowingLeftovers | ModalPhase::Deleting);
    show(state.hwnd_path_bar, show_path_bar);
    show(state.hwnd_restore_toggle, state.phase == ModalPhase::ConfirmUninstall);
    show(state.hwnd_start, state.phase == ModalPhase::ConfirmUninstall);

    match state.phase {
        ModalPhase::ConfirmUninstall => {
            show(state.hwnd_tab_files, false);
            show(state.hwnd_tab_registry, false);
            show(state.hwnd_tab_summary, false);
            show(state.hwnd_list_files, false);
            show(state.hwnd_tree_registry, false);
            show(state.hwnd_delete, false);
            show(state.hwnd_skip, false);
            show(state.hwnd_done, false);
            show(state.hwnd_scan_anyway, false);
            show(state.hwnd_select_all, false);
            show(state.hwnd_safe_only, false);
            show(state.hwnd_open_backup, false);
            show(state.hwnd_cancel, true);
            let _ = EnableWindow(state.hwnd_cancel, true);
            let _ = EnableWindow(state.hwnd_start, true);
            let _ = EnableWindow(state.hwnd_restore_toggle, true);
        }
        ModalPhase::Uninstalling => {
            show(state.hwnd_tab_files, false);
            show(state.hwnd_tab_registry, false);
            show(state.hwnd_tab_summary, false);
            show(state.hwnd_list_files, false);
            show(state.hwnd_tree_registry, false);
            show(state.hwnd_delete, false);
            show(state.hwnd_skip, false);
            show(state.hwnd_done, false);
            show(state.hwnd_scan_anyway, false);
            show(state.hwnd_select_all, false);
            show(state.hwnd_safe_only, false);
            show(state.hwnd_open_backup, false);
            show(state.hwnd_cancel, true);
            let _ = EnableWindow(state.hwnd_cancel, true);
        }
        ModalPhase::UninstallFailed => {
            show(state.hwnd_tab_files, false);
            show(state.hwnd_tab_registry, false);
            show(state.hwnd_tab_summary, false);
            show(state.hwnd_list_files, false);
            show(state.hwnd_tree_registry, false);
            show(state.hwnd_delete, false);
            show(state.hwnd_skip, false);
            show(state.hwnd_done, true);
            show(state.hwnd_scan_anyway, true);
            show(state.hwnd_select_all, false);
            show(state.hwnd_safe_only, false);
            show(state.hwnd_open_backup, false);
            show(state.hwnd_cancel, false);
            let _ = SetWindowTextW(state.hwnd_done, PCWSTR(to_wide("Close").as_ptr()));
        }
        ModalPhase::Scanning => {
            show(state.hwnd_tab_files, false);
            show(state.hwnd_tab_registry, false);
            show(state.hwnd_tab_summary, false);
            show(state.hwnd_list_files, false);
            show(state.hwnd_tree_registry, false);
            show(state.hwnd_delete, false);
            show(state.hwnd_skip, false);
            show(state.hwnd_done, false);
            show(state.hwnd_scan_anyway, false);
            show(state.hwnd_select_all, false);
            show(state.hwnd_safe_only, false);
            show(state.hwnd_open_backup, false);
            show(state.hwnd_cancel, false);
        }
        ModalPhase::ShowingLeftovers => {
            show(state.hwnd_tab_files, true);
            show(state.hwnd_tab_registry, true);
            show(state.hwnd_tab_summary, true);
            show(state.hwnd_list_files, state.active_tab == LeftoverTab::Files);
            show(state.hwnd_tree_registry, state.active_tab == LeftoverTab::Registry);
            show(state.hwnd_delete, true);
            show(state.hwnd_skip, true);
            show(state.hwnd_done, false);
            show(state.hwnd_scan_anyway, false);
            show(state.hwnd_select_all, true);
            show(state.hwnd_safe_only, true);
            show(state.hwnd_open_backup, false);
            show(state.hwnd_cancel, false);
            let _ = EnableWindow(state.hwnd_tab_files, true);
            let _ = EnableWindow(state.hwnd_tab_registry, true);
            let _ = EnableWindow(state.hwnd_delete, true);
            let _ = EnableWindow(state.hwnd_skip, true);
            let _ = EnableWindow(state.hwnd_select_all, true);
            let _ = EnableWindow(state.hwnd_safe_only, true);
            update_modal_tab_summary(state);
        }
        ModalPhase::Deleting => {
            show(state.hwnd_tab_files, true);
            show(state.hwnd_tab_registry, true);
            show(state.hwnd_tab_summary, true);
            show(state.hwnd_list_files, state.active_tab == LeftoverTab::Files);
            show(state.hwnd_tree_registry, state.active_tab == LeftoverTab::Registry);
            show(state.hwnd_delete, true);
            show(state.hwnd_skip, true);
            show(state.hwnd_done, false);
            show(state.hwnd_scan_anyway, false);
            show(state.hwnd_select_all, true);
            show(state.hwnd_safe_only, true);
            show(state.hwnd_open_backup, false);
            show(state.hwnd_cancel, false);
            let _ = EnableWindow(state.hwnd_tab_files, false);
            let _ = EnableWindow(state.hwnd_tab_registry, false);
            let _ = EnableWindow(state.hwnd_delete, false);
            let _ = EnableWindow(state.hwnd_skip, false);
            let _ = EnableWindow(state.hwnd_select_all, false);
            let _ = EnableWindow(state.hwnd_safe_only, false);
        }
        ModalPhase::Completed => {
            show(state.hwnd_tab_files, false);
            show(state.hwnd_tab_registry, false);
            show(state.hwnd_tab_summary, false);
            show(state.hwnd_list_files, state.show_failed_list);
            show(state.hwnd_tree_registry, false);
            show(state.hwnd_delete, false);
            show(state.hwnd_skip, false);
            show(state.hwnd_done, true);
            show(state.hwnd_scan_anyway, false);
            show(state.hwnd_select_all, false);
            show(state.hwnd_safe_only, false);
            show(state.hwnd_open_backup, !state.backup_dir.is_empty());
            show(state.hwnd_cancel, false);
            let _ = SetWindowTextW(state.hwnd_done, PCWSTR(to_wide("Done").as_ptr()));
        }
    }
}

fn is_modal_busy(phase: ModalPhase) -> bool {
    matches!(phase, ModalPhase::Uninstalling | ModalPhase::Scanning | ModalPhase::Deleting)
}

pub unsafe extern "system" fn modal_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut ModalState;
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut client = RECT::default();
            let _ = GetClientRect(hwnd, &mut client);
            if !ptr.is_null() {
                let state = &*ptr;
                FillRect(hdc, &client, state.brush_bg);
                draw_rounded_card(hdc, state.card_rect, COLOR_CARD, COLOR_BORDER, scale(8, state.dpi));
                if matches!(state.phase, ModalPhase::ShowingLeftovers | ModalPhase::Deleting) {
                    draw_rounded_card(hdc, state.path_rect, COLOR_INPUT, COLOR_BORDER_SUB, scale(6, state.dpi));
                }

                let list_visible = matches!(state.phase, ModalPhase::ShowingLeftovers | ModalPhase::Deleting)
                    || (state.phase == ModalPhase::Completed && state.show_failed_list);
                if !list_visible {
                    let accent = match state.phase {
                        ModalPhase::UninstallFailed => COLOR_WARN,
                        ModalPhase::Completed => COLOR_SUCCESS,
                        _ => COLOR_CYAN,
                    };
                    draw_modal_summary_card(
                        hdc,
                        state.card_rect,
                        &state.summary_heading,
                        &state.summary_detail,
                        state.font_title,
                        state.font_body,
                        state.dpi,
                        accent,
                    );
                }

                if is_modal_busy(state.phase) {
                    draw_indeterminate_progress(hdc, state.progress_rect, state.progress_phase, state.dpi);
                }
            }
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_TIMER => {
            if wparam.0 == TIMER_MODAL_PROGRESS && !ptr.is_null() {
                let state = &mut *ptr;
                if is_modal_busy(state.phase) {
                    state.progress_phase = state.progress_phase.wrapping_add(1);
                    let _ = InvalidateRect(Some(hwnd), Some(&state.progress_rect), false);
                }
            }
            LRESULT(0)
        }
        WM_GETMINMAXINFO => {
            if !ptr.is_null() {
                let dpi = (*ptr).dpi;
                let mmi = &mut *(lparam.0 as *mut MINMAXINFO);
                mmi.ptMinTrackSize.x = scale(620, dpi);
                mmi.ptMinTrackSize.y = scale(420, dpi);
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_SIZE => {
            if !ptr.is_null() {
                layout_modal_window(hwnd, &mut *ptr);
            }
            LRESULT(0)
        }
        WM_DPICHANGED => {
            if !ptr.is_null() {
                let state = &mut *ptr;
                let new_dpi = (wparam.0 & 0xFFFF) as u32;
                if new_dpi >= 96 {
                    state.dpi = new_dpi;
                    delete_font_if_valid(state.font_title);
                    delete_font_if_valid(state.font_body);
                    delete_font_if_valid(state.font_small);
                    delete_font_if_valid(state.font_semibold);
                    state.font_title = create_dpi_font(13, 600, new_dpi);
                    state.font_body = create_dpi_font(10, 400, new_dpi);
                    state.font_small = create_dpi_font(9, 400, new_dpi);
                    state.font_semibold = create_dpi_font(10, 600, new_dpi);

                    SendMessageW(state.hwnd_title, WM_SETFONT, Some(WPARAM(state.font_title.0 as usize)), Some(LPARAM(1)));
                    SendMessageW(state.hwnd_status, WM_SETFONT, Some(WPARAM(state.font_body.0 as usize)), Some(LPARAM(1)));
                    SendMessageW(state.hwnd_tab_summary, WM_SETFONT, Some(WPARAM(state.font_small.0 as usize)), Some(LPARAM(1)));
                    SendMessageW(state.hwnd_path_bar, WM_SETFONT, Some(WPARAM(state.font_small.0 as usize)), Some(LPARAM(1)));
                    SendMessageW(state.hwnd_list_files, WM_SETFONT, Some(WPARAM(state.font_body.0 as usize)), Some(LPARAM(1)));
                    SendMessageW(state.hwnd_tree_registry, WM_SETFONT, Some(WPARAM(state.font_body.0 as usize)), Some(LPARAM(1)));
                    SendMessageW(state.hwnd_tree_registry, TVM_SETITEMHEIGHT, Some(WPARAM(scale(22, new_dpi).max(18) as usize)), None);
                    for btn in [
                        state.hwnd_tab_files,
                        state.hwnd_tab_registry,
                        state.hwnd_delete,
                        state.hwnd_skip,
                        state.hwnd_done,
                        state.hwnd_scan_anyway,
                        state.hwnd_select_all,
                        state.hwnd_safe_only,
                        state.hwnd_open_backup,
                        state.hwnd_cancel,
                        state.hwnd_restore_toggle,
                        state.hwnd_start,
                    ] {
                        SendMessageW(btn, WM_SETFONT, Some(WPARAM(state.font_semibold.0 as usize)), Some(LPARAM(1)));
                    }

                    let new_img = ImageList_Create(1, scale(24, new_dpi).max(18), ILC_COLOR32, 1, 1);
                    SendMessageW(state.hwnd_list_files, LVM_SETIMAGELIST, Some(WPARAM(LVSIL_SMALL as usize)), Some(LPARAM(new_img.0 as isize)));
                    if !state.image_list.is_invalid() {
                        let _ = ImageList_Destroy(Some(state.image_list));
                    }
                    state.image_list = new_img;

                    let suggested = &*(lparam.0 as *const RECT);
                    let _ = SetWindowPos(
                        hwnd,
                        None,
                        suggested.left,
                        suggested.top,
                        suggested.right - suggested.left,
                        suggested.bottom - suggested.top,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                    layout_modal_window(hwnd, state);
                }
            }
            LRESULT(0)
        }
        WM_CTLCOLOREDIT => {
            let hdc = windows::Win32::Graphics::Gdi::HDC(wparam.0 as *mut _);
            if !ptr.is_null() {
                let state = &*ptr;
                SetBkColor(hdc, COLOR_INPUT);
                SetTextColor(hdc, COLOR_TEXT);
                return LRESULT(state.brush_input.0 as isize);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_CTLCOLORSTATIC => {
            let hdc = windows::Win32::Graphics::Gdi::HDC(wparam.0 as *mut _);
            let ctrl = HWND(lparam.0 as *mut _);
            if !ptr.is_null() {
                let state = &*ptr;
                SetBkColor(hdc, COLOR_BG);
                if ctrl == state.hwnd_title {
                    SetTextColor(hdc, COLOR_CYAN);
                } else if ctrl == state.hwnd_status {
                    if state.phase == ModalPhase::UninstallFailed {
                        SetTextColor(hdc, COLOR_WARN);
                    } else {
                        SetTextColor(hdc, COLOR_TEXT_MUTED);
                    }
                } else {
                    SetTextColor(hdc, COLOR_TEXT_MUTED);
                }
                return LRESULT(state.brush_bg.0 as isize);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_DRAWITEM => {
            let dis = &*(lparam.0 as *const DRAWITEMSTRUCT);
            if !ptr.is_null() {
                let state = &*ptr;
                let style = match dis.CtlID as usize {
                    ID_MODAL_TAB_FILES => ButtonStyle::NavTab {
                        active: state.active_tab == LeftoverTab::Files,
                    },
                    ID_MODAL_TAB_REGISTRY => ButtonStyle::NavTab {
                        active: state.active_tab == LeftoverTab::Registry,
                    },
                    ID_MODAL_DELETE => ButtonStyle::Danger,
                    ID_MODAL_DONE | ID_MODAL_START_UNINSTALL => ButtonStyle::Primary,
                    ID_MODAL_RESTORE_TOGGLE => ButtonStyle::Toggle {
                        checked: state.create_restore_point,
                    },
                    ID_MODAL_SCAN_ANYWAY => ButtonStyle::Action,
                    ID_MODAL_SELECT_ALL | ID_MODAL_SAFE_ONLY | ID_MODAL_OPEN_BACKUP => ButtonStyle::Subtle,
                    _ => ButtonStyle::Action,
                };
                draw_button(dis, style, state.font_semibold, state.dpi, COLOR_BG);
                return LRESULT(1);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_NOTIFY => {
            let nmhdr = &*(lparam.0 as *const NMHDR);
            if !ptr.is_null() {
                let state = &mut *ptr;
                if nmhdr.hwndFrom == state.hwnd_header_files && nmhdr.code == HDN_ENDTRACKW {
                    state.custom_file_cols = true;
                    return LRESULT(0);
                }
                if nmhdr.hwndFrom == state.hwnd_header_files && nmhdr.code == NM_CUSTOMDRAW {
                    let nmcd = &*(lparam.0 as *const NMCUSTOMDRAW);
                    return match nmcd.dwDrawStage {
                        CDDS_PREPAINT => LRESULT(CDRF_NOTIFYITEMDRAW as isize),
                        CDDS_ITEMPREPAINT => {
                            let (title, right) = if state.show_failed_list {
                                match nmcd.dwItemSpec {
                                    0 => ("Failed Item & Error", false),
                                    _ => ("", false),
                                }
                            } else {
                                match nmcd.dwItemSpec {
                                    0 => ("Path", false),
                                    1 => ("Size", true),
                                    2 => ("Modified", false),
                                    _ => ("", false),
                                }
                            };
                            draw_header_cell(nmcd.hdc, nmcd.rc, title, state.font_semibold, right, false, state.dpi);
                            LRESULT(CDRF_SKIPDEFAULT as isize)
                        }
                        _ => LRESULT(CDRF_DODEFAULT as isize),
                    };
                }
                if nmhdr.idFrom == ID_MODAL_LIST_REGISTRY {
                    if nmhdr.code == NM_CUSTOMDRAW {
                        return handle_tree_custom_draw(lparam, state.font_body, state.font_semibold);
                    }
                    if nmhdr.code == NM_CLICK {
                        handle_tree_checkbox_click(state.hwnd_tree_registry);
                        return LRESULT(0);
                    }
                    if nmhdr.code == TVN_SELCHANGEDW {
                        let nmtv = &*(lparam.0 as *const NMTREEVIEWW);
                        let sel_h = nmtv.itemNew.hItem;
                        if let Some((_, full_p)) = state.tree_node_paths.iter().find(|(h, _)| *h == sel_h) {
                            let disp = format!("Path: {full_p}");
                            let _ = SetWindowTextW(state.hwnd_path_bar, PCWSTR(to_wide(&disp).as_ptr()));
                        }
                        return LRESULT(0);
                    }
                }
                if nmhdr.idFrom == ID_MODAL_LIST_FILES && nmhdr.code == LVN_ITEMCHANGED {
                    let nmlv = &*(lparam.0 as *const NMLISTVIEW);
                    if nmlv.iItem >= 0 {
                        let idx = nmlv.iItem as usize;
                        if (nmlv.uNewState & LVIS_SELECTED.0) != 0 {
                            if let Some(item) = state.file_leftovers.get(idx) {
                                let disp = format!("Path: {}", item.path);
                                let _ = SetWindowTextW(state.hwnd_path_bar, PCWSTR(to_wide(&disp).as_ptr()));
                            }
                        }
                        let old_chk = (nmlv.uOldState & LVIS_STATEIMAGEMASK.0) >> 12;
                        let new_chk = (nmlv.uNewState & LVIS_STATEIMAGEMASK.0) >> 12;
                        if !state.syncing_checks && old_chk != 0 && new_chk != 0 && old_chk != new_chk {
                            if let Some(dir_item) = state.file_leftovers.get(idx) {
                                if dir_item.kind == "directory" {
                                    let prefix = format!("{}\\", dir_item.path);
                                    let target_checked = new_chk == 2;
                                    let state_val = if target_checked { 2u32 << 12 } else { 1u32 << 12 };
                                    state.syncing_checks = true;
                                    for (child_idx, candidate) in state.file_leftovers.iter().enumerate() {
                                        if child_idx != idx && candidate.path.len() > prefix.len() && candidate.path[..prefix.len()].eq_ignore_ascii_case(&prefix) {
                                            let check_item = LVITEMW {
                                                mask: LVIF_STATE,
                                                iItem: child_idx as i32,
                                                state: LIST_VIEW_ITEM_STATE_FLAGS(state_val),
                                                stateMask: LVIS_STATEIMAGEMASK,
                                                ..Default::default()
                                            };
                                            SendMessageW(
                                                state.hwnd_list_files,
                                                LVM_SETITEMSTATE,
                                                Some(WPARAM(child_idx)),
                                                Some(LPARAM(&check_item as *const _ as isize)),
                                            );
                                        }
                                    }
                                    state.syncing_checks = false;
                                }
                            }
                        }
                    }
                    return LRESULT(0);
                }
                if nmhdr.idFrom == ID_MODAL_LIST_FILES && nmhdr.code == NM_CUSTOMDRAW {
                    let lvcd = &mut *(lparam.0 as *mut NMLVCUSTOMDRAW);
                    match lvcd.nmcd.dwDrawStage {
                        CDDS_PREPAINT => return LRESULT(CDRF_NOTIFYITEMDRAW as isize),
                        CDDS_ITEMPREPAINT => {
                            let row = lvcd.nmcd.dwItemSpec;
                            let is_selected = (SendMessageW(
                                nmhdr.hwndFrom,
                                LVM_GETITEMSTATE,
                                Some(WPARAM(row)),
                                Some(LPARAM(LVIS_SELECTED.0 as isize)),
                            )
                            .0 as u32
                                & LVIS_SELECTED.0)
                                != 0;
                            lvcd.nmcd.uItemState &= !CDIS_SELECTED;
                            lvcd.clrText = COLOR_TEXT;
                            lvcd.clrTextBk = if is_selected {
                                COLOR_ROW_SELECTED
                            } else if row % 2 == 1 {
                                COLOR_ROW_ALT
                            } else {
                                COLOR_CARD
                            };
                            return LRESULT(CDRF_DODEFAULT as isize);
                        }
                        _ => return LRESULT(CDRF_DODEFAULT as isize),
                    }
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_APP_MODAL_PROGRESS => {
            let text = Box::from_raw(lparam.0 as *mut String);
            if !ptr.is_null() {
                let _ = SetWindowTextW((*ptr).hwnd_status, PCWSTR(to_wide(&text).as_ptr()));
            }
            LRESULT(0)
        }
        WM_APP_UNINSTALL_DONE => {
            let payload = Box::from_raw(lparam.0 as *mut UninstallCompletePayload);
            let _ = KillTimer(Some(hwnd), TIMER_MODAL_PROGRESS);
            if !ptr.is_null() {
                let state = &mut *ptr;
                if payload.success {
                    start_leftovers_scan(hwnd, state);
                } else {
                    state.phase = ModalPhase::UninstallFailed;
                    let err_text = payload
                        .summary_error
                        .unwrap_or_else(|| "Uninstallation was cancelled or failed.".to_string());
                    state.summary_heading = "Uninstallation did not complete".to_string();
                    state.summary_detail = format!(
                        "{err_text}\r\n\r\nLeftover scanning was skipped to avoid removing files belonging to an installed application. Click \"Scan leftovers anyway\" only if you are sure the program was removed."
                    );
                    let _ = SetWindowTextW(state.hwnd_status, PCWSTR(to_wide(&err_text).as_ptr()));
                    sync_modal_controls(state);
                    let _ = InvalidateRect(Some(hwnd), None, true);
                }
            }
            LRESULT(0)
        }
        WM_APP_SCAN_DONE => {
            let scan_resp = Box::from_raw(lparam.0 as *mut Result<ScanLeftoversResponse, String>);
            let _ = KillTimer(Some(hwnd), TIMER_MODAL_PROGRESS);
            if !ptr.is_null() {
                let state = &mut *ptr;
                match *scan_resp {
                    Ok(resp) => {
                        state.file_leftovers.clear();
                        state.registry_leftovers.clear();
                        state.custom_file_cols = false;
                        for item in resp.items {
                            if item.category == "registry" {
                                state.registry_leftovers.push(item);
                            } else {
                                state.file_leftovers.push(item);
                            }
                        }
                        state.file_leftovers.sort_by_key(|a| a.path.to_lowercase());
                        state.registry_leftovers.sort_by_key(|a| a.path.to_lowercase());

                        state.total_folders = if resp.total_folders > 0 || resp.total_files > 0 {
                            resp.total_folders
                        } else {
                            state.file_leftovers.iter().filter(|i| i.kind == "directory").count()
                        };
                        state.total_files = if resp.total_folders > 0 || resp.total_files > 0 {
                            resp.total_files
                        } else {
                            state.file_leftovers.iter().filter(|i| i.kind != "directory").count()
                        };
                        state.total_file_bytes = if resp.total_file_bytes > 0 {
                            resp.total_file_bytes
                        } else {
                            state.file_leftovers.iter().map(|i| i.size_bytes.max(0)).sum()
                        };

                        let total = state.total_folders + state.total_files + state.registry_leftovers.len();
                        if state.file_leftovers.is_empty() && state.registry_leftovers.is_empty() {
                            state.phase = ModalPhase::Completed;
                            state.show_failed_list = false;
                            state.summary_heading = "Clean removal complete".to_string();
                            state.summary_detail = "No remaining registry entries or leftover files were detected.".to_string();
                            let _ = SetWindowTextW(
                                state.hwnd_status,
                                PCWSTR(to_wide("No registry or disk leftovers found.").as_ptr()),
                            );
                        } else {
                            state.phase = ModalPhase::ShowingLeftovers;
                            state.show_failed_list = false;
                            state.active_tab = if !state.file_leftovers.is_empty() {
                                LeftoverTab::Files
                            } else {
                                LeftoverTab::Registry
                            };

                            let (bindings, node_paths, keys_c, vals_c, max_reg_chars) =
                                populate_registry_tree(state.hwnd_tree_registry, &state.registry_leftovers);
                            state.registry_bindings = bindings;
                            state.tree_node_paths = node_paths;
                            state.reg_keys_count = keys_c;
                            state.reg_values_count = vals_c;

                            let max_file_chars = state
                                .file_leftovers
                                .iter()
                                .map(|i| i.path.chars().count() + 30)
                                .max()
                                .unwrap_or(60);
                            state.max_content_chars = max_file_chars.max(max_reg_chars);

                            let files_badge = state.total_folders + state.total_files;
                            let t_files = format!("Files ({files_badge})");
                            let t_reg = format!("Registry ({})", keys_c + vals_c);
                            let _ = SetWindowTextW(state.hwnd_tab_files, PCWSTR(to_wide(&t_files).as_ptr()));
                            let _ = SetWindowTextW(state.hwnd_tab_registry, PCWSTR(to_wide(&t_reg).as_ptr()));

                            state.syncing_checks = true;
                            populate_file_leftovers(state.hwnd_list_files, &state.file_leftovers);
                            state.syncing_checks = false;
                            refresh_default_path_bar(state);

                            let msg_str = format!("Leftovers found: {total}");
                            let _ = SetWindowTextW(state.hwnd_status, PCWSTR(to_wide(&msg_str).as_ptr()));
                            auto_fit_modal_to_content(hwnd, state);
                        }
                    }
                    Err(err) => {
                        state.phase = ModalPhase::Completed;
                        state.show_failed_list = false;
                        state.summary_heading = "Leftover scan failed".to_string();
                        state.summary_detail = err.clone();
                        let _ = SetWindowTextW(
                            state.hwnd_status,
                            PCWSTR(to_wide(&format!("Scan error: {err}")).as_ptr()),
                        );
                    }
                }
                layout_modal_window(hwnd, state);
                sync_modal_controls(state);
                let _ = InvalidateRect(Some(hwnd), None, true);
            }
            LRESULT(0)
        }
        WM_APP_DELETE_DONE => {
            let result = Box::from_raw(lparam.0 as *mut Result<DeleteLeftoversResult, String>);
            let _ = KillTimer(Some(hwnd), TIMER_MODAL_PROGRESS);
            if !ptr.is_null() {
                let state = &mut *ptr;
                match *result {
                    Ok(res) => {
                        state.backup_dir = res.backup_dir.clone();
                        state.phase = ModalPhase::Completed;
                        let already_note = if res.already_gone_count > 0 {
                            format!(" ({} already removed by uninstaller)", res.already_gone_count)
                        } else {
                            String::new()
                        };
                        if res.failed.is_empty() {
                            state.show_failed_list = false;
                            state.summary_heading = "Cleanup complete".to_string();
                            let backup_line = if res.backup_dir.is_empty() {
                                "Files were moved to the Recycle Bin.".to_string()
                            } else {
                                format!("Registry backup saved to:\r\n{}", res.backup_dir)
                            };
                            state.summary_detail = format!(
                                "Removed {} leftover item(s){already_note}.\r\n\r\n{backup_line}",
                                res.deleted_count
                            );
                            let summary = format!("Removed {}{already_note}.", res.deleted_count);
                            let _ = SetWindowTextW(state.hwnd_status, PCWSTR(to_wide(&summary).as_ptr()));
                        } else {
                            state.show_failed_list = true;
                            populate_failed_list(state.hwnd_list_files, &res.failed);
                            let summary = format!(
                                "Removed: {}{already_note}. Failed: {}.",
                                res.deleted_count,
                                res.failed.len()
                            );
                            let _ = SetWindowTextW(state.hwnd_status, PCWSTR(to_wide(&summary).as_ptr()));
                        }
                        layout_modal_window(hwnd, state);
                        sync_modal_controls(state);
                        let _ = InvalidateRect(Some(hwnd), None, true);
                    }
                    Err(err) => {
                        state.phase = ModalPhase::ShowingLeftovers;
                        sync_modal_controls(state);
                        let _ = InvalidateRect(Some(hwnd), None, true);
                        MessageBoxW(
                            Some(hwnd),
                            PCWSTR(to_wide(&err).as_ptr()),
                            PCWSTR(to_wide("Uninstall").as_ptr()),
                            MB_OK | MB_ICONERROR,
                        );
                    }
                }
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = wparam.0 & 0xFFFF;
            if !ptr.is_null() {
                let state = &mut *ptr;
                match id {
                    ID_MODAL_TAB_FILES if state.phase == ModalPhase::ShowingLeftovers => {
                        state.active_tab = LeftoverTab::Files;
                        sync_modal_controls(state);
                        refresh_default_path_bar(state);
                        let _ = InvalidateRect(Some(state.hwnd_tab_files), None, false);
                        let _ = InvalidateRect(Some(state.hwnd_tab_registry), None, false);
                    }
                    ID_MODAL_TAB_REGISTRY if state.phase == ModalPhase::ShowingLeftovers => {
                        state.active_tab = LeftoverTab::Registry;
                        sync_modal_controls(state);
                        refresh_default_path_bar(state);
                        let _ = InvalidateRect(Some(state.hwnd_tab_files), None, false);
                        let _ = InvalidateRect(Some(state.hwnd_tab_registry), None, false);
                    }
                    ID_MODAL_RESTORE_TOGGLE if state.phase == ModalPhase::ConfirmUninstall => {
                        state.create_restore_point = !state.create_restore_point;
                        let label = format_restore_toggle_label(state.create_restore_point);
                        let _ = SetWindowTextW(state.hwnd_restore_toggle, PCWSTR(to_wide(&label).as_ptr()));
                        let _ = InvalidateRect(Some(state.hwnd_restore_toggle), None, false);

                        let mut s = load_settings();
                        s.create_restore_point = Some(state.create_restore_point);
                        save_settings(&s);
                    }
                    ID_MODAL_START_UNINSTALL if state.phase == ModalPhase::ConfirmUninstall => {
                        begin_uninstall_execution(hwnd, state);
                    }
                    ID_MODAL_SKIP | ID_MODAL_DONE if !is_modal_busy(state.phase) => {
                        let _ = DestroyWindow(hwnd);
                    }
                    ID_MODAL_CANCEL if state.phase == ModalPhase::ConfirmUninstall => {
                        let _ = DestroyWindow(hwnd);
                    }
                    ID_MODAL_CANCEL if state.phase == ModalPhase::Uninstalling => {
                        let _ = EnableWindow(state.hwnd_cancel, false);
                        let _ = SetWindowTextW(
                            state.hwnd_status,
                            PCWSTR(to_wide("Cancelling uninstallation...").as_ptr()),
                        );
                        state.bridge.cancel();
                    }
                    ID_MODAL_SCAN_ANYWAY if state.phase == ModalPhase::UninstallFailed => {
                        start_leftovers_scan(hwnd, state);
                    }
                    ID_MODAL_SELECT_ALL if state.phase == ModalPhase::ShowingLeftovers => {
                        match state.active_tab {
                            LeftoverTab::Files => {
                                state.syncing_checks = true;
                                set_all_checked(state.hwnd_list_files, state.file_leftovers.len(), true);
                                state.syncing_checks = false;
                            }
                            LeftoverTab::Registry => set_all_tree_checked(state.hwnd_tree_registry, true),
                        }
                    }
                    ID_MODAL_SAFE_ONLY if state.phase == ModalPhase::ShowingLeftovers => {
                        match state.active_tab {
                            LeftoverTab::Files => {
                                state.syncing_checks = true;
                                set_all_checked(state.hwnd_list_files, state.file_leftovers.len(), false);
                                state.syncing_checks = false;
                            }
                            LeftoverTab::Registry => set_all_tree_checked(state.hwnd_tree_registry, false),
                        }
                    }
                    ID_MODAL_OPEN_BACKUP if !state.backup_dir.is_empty() => {
                        open_folder_safely(&state.backup_dir);
                    }
                    ID_MODAL_DELETE if state.phase == ModalPhase::ShowingLeftovers => {
                        let mut selected_ids = collect_checked_leftover_ids(state.hwnd_list_files, &state.file_leftovers);
                        selected_ids.extend(collect_checked_tree_ids(state.hwnd_tree_registry, &state.registry_bindings));

                        if selected_ids.is_empty() {
                            let _ = DestroyWindow(hwnd);
                        } else {
                            state.phase = ModalPhase::Deleting;
                            state.progress_phase = 0;
                            sync_modal_controls(state);
                            let _ = SetWindowTextW(
                                state.hwnd_status,
                                PCWSTR(to_wide("Backing up registry and deleting selected leftovers...").as_ptr()),
                            );
                            SetTimer(Some(hwnd), TIMER_MODAL_PROGRESS, 35, None);
                            let _ = InvalidateRect(Some(hwnd), Some(&state.progress_rect), true);

                            let bridge = Arc::clone(&state.bridge);
                            let hwnd_raw = hwnd.0 as isize;
                            std::thread::spawn(move || {
                                let hwnd = HWND(hwnd_raw as *mut _);
                                let res = bridge.delete_leftovers(&selected_ids);
                                let raw = Box::into_raw(Box::new(res));
                                if PostMessageW(Some(hwnd), WM_APP_DELETE_DONE, WPARAM(0), LPARAM(raw as isize)).is_err() {
                                    drop(Box::from_raw(raw));
                                }
                            });
                        }
                    }
                    _ => {}
                }
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            if !ptr.is_null() {
                let state = &*ptr;
                if is_modal_busy(state.phase) {
                    return LRESULT(0);
                }
            }
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            let _ = KillTimer(Some(hwnd), TIMER_MODAL_PROGRESS);
            if !ptr.is_null() {
                let state = Box::from_raw(ptr);
                delete_font_if_valid(state.font_title);
                delete_font_if_valid(state.font_body);
                delete_font_if_valid(state.font_small);
                delete_font_if_valid(state.font_semibold);
                if !state.image_list.is_invalid() {
                    let _ = ImageList_Destroy(Some(state.image_list));
                }
                let _ = DeleteObject(HGDIOBJ(state.brush_bg.0));
                let _ = DeleteObject(HGDIOBJ(state.brush_input.0));
                let _ = EnableWindow(state.main_hwnd, true);
                let _ = SetForegroundWindow(state.main_hwnd);
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            }
            MAIN_STATE.with(|cell| {
                if let Some(state) = cell.borrow_mut().as_mut() {
                    state.busy = false;
                    state.hwnd_modal = None;
                }
            });
            start_load_apps();
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn auto_fit_modal_to_content(hwnd: HWND, state: &ModalState) {
    let mut work_area = RECT::default();
    let ok = SystemParametersInfoW(
        SPI_GETWORKAREA,
        0,
        Some(&mut work_area as *mut _ as *mut _),
        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
    );
    if ok.is_err() {
        return;
    }

    let screen_w = (work_area.right - work_area.left).max(800);
    let screen_h = (work_area.bottom - work_area.top).max(600);
    let dpi = state.dpi;

    let max_w = (((screen_w as f32) * 0.65).round() as i32).min(scale(1040, dpi));
    let min_w = scale(760, dpi).min(max_w);
    let max_h = (((screen_h as f32) * 0.74).round() as i32).min(scale(700, dpi));
    let min_h = scale(520, dpi).min(max_h);

    let char_px = scale(6, dpi).max(5);
    let desired_w = (state.max_content_chars as i32 * char_px + scale(110, dpi)).clamp(min_w, max_w);

    let rows = state
        .file_leftovers
        .len()
        .max(state.reg_keys_count + state.reg_values_count + 4);
    let desired_h = (rows as i32 * scale(24, dpi) + scale(230, dpi)).clamp(min_h, max_h);

    let x = work_area.left + (screen_w - desired_w) / 2;
    let y = work_area.top + (screen_h - desired_h) / 2;

    let _ = SetWindowPos(hwnd, None, x, y, desired_w, desired_h, SWP_NOZORDER | SWP_NOACTIVATE);
}

unsafe fn populate_failed_list(hwnd_list: HWND, failed: &[DeleteFailure]) {
    SendMessageW(hwnd_list, WM_SETREDRAW, Some(WPARAM(0)), Some(LPARAM(0)));
    SendMessageW(hwnd_list, LVM_DELETEALLITEMS, Some(WPARAM(0)), Some(LPARAM(0)));

    for (idx, item) in failed.iter().enumerate() {
        let mut text_w = to_wide(&format!("{} — {}", item.path, item.error));
        let lv_item = LVITEMW {
            mask: LVIF_TEXT,
            iItem: idx as i32,
            iSubItem: 0,
            pszText: windows::core::PWSTR(text_w.as_mut_ptr()),
            ..Default::default()
        };
        SendMessageW(
            hwnd_list,
            LVM_INSERTITEMW,
            Some(WPARAM(0)),
            Some(LPARAM(&lv_item as *const _ as isize)),
        );
    }

    SendMessageW(hwnd_list, WM_SETREDRAW, Some(WPARAM(1)), Some(LPARAM(0)));
}

unsafe fn populate_file_leftovers(hwnd_list: HWND, items: &[LeftoverItem]) {
    SendMessageW(hwnd_list, WM_SETREDRAW, Some(WPARAM(0)), Some(LPARAM(0)));
    SendMessageW(hwnd_list, LVM_DELETEALLITEMS, Some(WPARAM(0)), Some(LPARAM(0)));

    for (idx, item) in items.iter().enumerate() {
        let mut path_w = to_wide(&item.path);
        let lv_item = LVITEMW {
            mask: LVIF_TEXT,
            iItem: idx as i32,
            iSubItem: 0,
            pszText: windows::core::PWSTR(path_w.as_mut_ptr()),
            ..Default::default()
        };
        SendMessageW(
            hwnd_list,
            LVM_INSERTITEMW,
            Some(WPARAM(0)),
            Some(LPARAM(&lv_item as *const _ as isize)),
        );
        let size_str = if item.kind == "directory" {
            String::new()
        } else {
            format_bytes(item.size_bytes)
        };
        set_subitem_text(hwnd_list, idx as i32, 1, &size_str);
        set_subitem_text(hwnd_list, idx as i32, 2, &item.modified_date);
    }

    set_default_safe_checked(hwnd_list, items);
    SendMessageW(hwnd_list, WM_SETREDRAW, Some(WPARAM(1)), Some(LPARAM(0)));
}

unsafe fn set_default_safe_checked(hwnd_list: HWND, items: &[LeftoverItem]) {
    for (idx, item) in items.iter().enumerate() {
        let checked = item.confidence == "VeryGood" || item.confidence == "Good";
        let state_val = if checked { 2u32 << 12 } else { 1u32 << 12 };
        let check_item = LVITEMW {
            mask: LVIF_STATE,
            iItem: idx as i32,
            state: LIST_VIEW_ITEM_STATE_FLAGS(state_val),
            stateMask: LVIS_STATEIMAGEMASK,
            ..Default::default()
        };
        SendMessageW(
            hwnd_list,
            LVM_SETITEMSTATE,
            Some(WPARAM(idx)),
            Some(LPARAM(&check_item as *const _ as isize)),
        );
    }
}

unsafe fn set_all_checked(hwnd_list: HWND, count: usize, checked: bool) {
    SendMessageW(hwnd_list, WM_SETREDRAW, Some(WPARAM(0)), Some(LPARAM(0)));
    let state_val = if checked { 2u32 << 12 } else { 1u32 << 12 };
    for idx in 0..count {
        let check_item = LVITEMW {
            mask: LVIF_STATE,
            iItem: idx as i32,
            state: LIST_VIEW_ITEM_STATE_FLAGS(state_val),
            stateMask: LVIS_STATEIMAGEMASK,
            ..Default::default()
        };
        SendMessageW(
            hwnd_list,
            LVM_SETITEMSTATE,
            Some(WPARAM(idx)),
            Some(LPARAM(&check_item as *const _ as isize)),
        );
    }
    SendMessageW(hwnd_list, WM_SETREDRAW, Some(WPARAM(1)), Some(LPARAM(0)));
}

unsafe fn collect_checked_leftover_ids(hwnd_list: HWND, items: &[LeftoverItem]) -> Vec<String> {
    let count = SendMessageW(hwnd_list, LVM_GETITEMCOUNT, Some(WPARAM(0)), Some(LPARAM(0))).0 as usize;
    let mut selected = Vec::new();
    for (i, item) in items.iter().enumerate().take(count.min(items.len())) {
        let state = SendMessageW(
            hwnd_list,
            LVM_GETITEMSTATE,
            Some(WPARAM(i)),
            Some(LPARAM(LVIS_STATEIMAGEMASK.0 as isize)),
        )
        .0 as u32;
        if ((state >> 12) & 0xF) == 2 {
            selected.push(item.id.clone());
        }
    }
    selected
}

const ID_PROPS_LIST: usize = 400;
const ID_PROPS_COPY_ALL: usize = 401;
const ID_PROPS_CLOSE: usize = 402;
const ID_PROPS_VALUE_BAR: usize = 403;
const EM_SETSEL_MSG: u32 = 0x00B1;
const WM_COPY_MSG: u32 = 0x0301;
static PROPS_CLASS_ONCE: std::sync::Once = std::sync::Once::new();

struct PropsWindowData {
    hwnd_list: HWND,
    hwnd_header: HWND,
    hwnd_value_bar: HWND,
    hwnd_copy: HWND,
    hwnd_close: HWND,
    header_rect: RECT,
    card_rect: RECT,
    bar_rect: RECT,
    app_name: String,
    subtitle: String,
    status_accent: Option<windows::Win32::Foundation::COLORREF>,
    status_tint: windows::Win32::Foundation::COLORREF,
    rows: Vec<(String, String)>,
    all_text: String,
    font_title: HFONT,
    font_body: HFONT,
    font_small: HFONT,
    font_semibold: HFONT,
    brush_bg: HBRUSH,
    brush_input: HBRUSH,
    image_list: windows::Win32::UI::Controls::HIMAGELIST,
    dpi: u32,
}

unsafe fn copy_str_via_edit(edit: HWND, text: &str, restore: &str) {
    let _ = SetWindowTextW(edit, PCWSTR(to_wide(text).as_ptr()));
    SendMessageW(edit, EM_SETSEL_MSG, Some(WPARAM(0)), Some(LPARAM(-1)));
    SendMessageW(edit, WM_COPY_MSG, None, None);
    let _ = SetWindowTextW(edit, PCWSTR(to_wide(restore).as_ptr()));
    SendMessageW(edit, EM_SETSEL_MSG, Some(WPARAM(0)), Some(LPARAM(0)));
}

unsafe extern "system" fn props_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PropsWindowData;
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            if !ptr.is_null() {
                let d = &*ptr;
                FillRect(hdc, &rc, d.brush_bg);
                draw_rounded_card(hdc, d.header_rect, d.status_tint, COLOR_BORDER, scale(10, d.dpi));
                if let Some(accent) = d.status_accent {
                    draw_row_accent_bar(hdc, d.header_rect, accent, d.dpi);
                }
                let pad_x = scale(16, d.dpi);
                let old_font = SelectObject(hdc, d.font_title.into());
                SetBkMode(hdc, TRANSPARENT);
                SetTextColor(hdc, COLOR_TEXT);
                let mut title_rc = RECT {
                    left: d.header_rect.left + pad_x,
                    top: d.header_rect.top + scale(10, d.dpi),
                    right: d.header_rect.right - pad_x,
                    bottom: d.header_rect.top + scale(34, d.dpi),
                };
                let mut title_w = to_wide(&d.app_name);
                title_w.pop();
                DrawTextW(hdc, &mut title_w, &mut title_rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);

                SelectObject(hdc, d.font_small.into());
                SetTextColor(hdc, COLOR_TEXT_MUTED);
                let mut sub_rc = RECT {
                    left: d.header_rect.left + pad_x,
                    top: d.header_rect.top + scale(35, d.dpi),
                    right: d.header_rect.right - pad_x,
                    bottom: d.header_rect.bottom - scale(8, d.dpi),
                };
                let mut sub_w = to_wide(&d.subtitle);
                sub_w.pop();
                DrawTextW(hdc, &mut sub_w, &mut sub_rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);
                SelectObject(hdc, old_font);

                draw_rounded_card(hdc, d.card_rect, COLOR_CARD, COLOR_BORDER, scale(10, d.dpi));
                draw_rounded_card(hdc, d.bar_rect, COLOR_INPUT, COLOR_BORDER_SUB, scale(8, d.dpi));
            }
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT => {
            if !ptr.is_null() {
                let hdc = windows::Win32::Graphics::Gdi::HDC(wparam.0 as *mut _);
                SetBkColor(hdc, COLOR_INPUT);
                SetTextColor(hdc, COLOR_TEXT);
                return LRESULT((*ptr).brush_input.0 as isize);
            }
            LRESULT(0)
        }
        WM_DRAWITEM => {
            if !ptr.is_null() {
                let dis = &*(lparam.0 as *const DRAWITEMSTRUCT);
                let style = if dis.CtlID as usize == ID_PROPS_COPY_ALL {
                    ButtonStyle::Primary
                } else {
                    ButtonStyle::Action
                };
                draw_button(dis, style, (*ptr).font_semibold, (*ptr).dpi, COLOR_BG);
                return LRESULT(1);
            }
            LRESULT(0)
        }
        WM_GETMINMAXINFO => {
            let dpi = if !ptr.is_null() { (*ptr).dpi } else { 96 };
            let mmi = &mut *(lparam.0 as *mut MINMAXINFO);
            mmi.ptMinTrackSize.x = scale(520, dpi);
            mmi.ptMinTrackSize.y = scale(380, dpi);
            LRESULT(0)
        }
        WM_SIZE => {
            if !ptr.is_null() {
                let d = &mut *ptr;
                let mut rc = RECT::default();
                if GetClientRect(hwnd, &mut rc).is_ok() {
                    let dpi = d.dpi;
                    let w = rc.right - rc.left;
                    let h = rc.bottom - rc.top;
                    let pad = scale(18, dpi);
                    let header_h = scale(62, dpi);
                    let btn_h = scale(32, dpi);
                    let btn_w = scale(110, dpi);
                    let bar_h = scale(30, dpi);
                    let gap = scale(10, dpi);

                    d.header_rect = RECT {
                        left: pad,
                        top: pad,
                        right: w - pad,
                        bottom: pad + header_h,
                    };
                    let card_top = d.header_rect.bottom + gap;
                    let bar_top = h - pad - btn_h - gap - bar_h;
                    let card_bottom = (bar_top - gap).max(card_top + scale(120, dpi));
                    d.card_rect = RECT {
                        left: pad,
                        top: card_top,
                        right: w - pad,
                        bottom: card_bottom,
                    };
                    d.bar_rect = RECT {
                        left: pad,
                        top: bar_top,
                        right: w - pad,
                        bottom: bar_top + bar_h,
                    };

                    let inset = scale(6, dpi);
                    let list_w = (d.card_rect.right - d.card_rect.left - inset * 2).max(scale(100, dpi));
                    let list_h = (d.card_rect.bottom - d.card_rect.top - inset * 2).max(scale(80, dpi));
                    let _ = SetWindowPos(d.hwnd_list, None, d.card_rect.left + inset, d.card_rect.top + inset, list_w, list_h, SWP_NOZORDER);

                    let prop_col_w = scale(150, dpi).min(list_w / 2);
                    let val_col_w = (list_w - prop_col_w - scale(4, dpi)).max(scale(120, dpi));
                    let _ = SendMessageW(d.hwnd_list, crate::state::LVM_SETCOLUMNWIDTH, Some(WPARAM(0)), Some(LPARAM(prop_col_w as isize)));
                    let _ = SendMessageW(d.hwnd_list, crate::state::LVM_SETCOLUMNWIDTH, Some(WPARAM(1)), Some(LPARAM(val_col_w as isize)));

                    let _ = SetWindowPos(
                        d.hwnd_value_bar,
                        None,
                        d.bar_rect.left + scale(10, dpi),
                        d.bar_rect.top + scale(6, dpi),
                        (d.bar_rect.right - d.bar_rect.left - scale(20, dpi)).max(scale(80, dpi)),
                        scale(18, dpi),
                        SWP_NOZORDER,
                    );

                    let btn_y = h - pad - btn_h;
                    let close_x = w - pad - btn_w;
                    let copy_x = close_x - gap - btn_w;
                    let _ = SetWindowPos(d.hwnd_copy, None, copy_x, btn_y, btn_w, btn_h, SWP_NOZORDER);
                    let _ = SetWindowPos(d.hwnd_close, None, close_x, btn_y, btn_w, btn_h, SWP_NOZORDER);
                    let _ = InvalidateRect(Some(hwnd), None, true);
                }
            }
            LRESULT(0)
        }
        WM_NOTIFY if !ptr.is_null() => {
            let d = &*ptr;
            let nmhdr = &*(lparam.0 as *const NMHDR);
            if nmhdr.hwndFrom == d.hwnd_header && nmhdr.code == NM_CUSTOMDRAW {
                let nmcd = &*(lparam.0 as *const NMCUSTOMDRAW);
                return match nmcd.dwDrawStage {
                    CDDS_PREPAINT => LRESULT(CDRF_NOTIFYITEMDRAW as isize),
                    CDDS_ITEMPREPAINT => {
                        let title = if nmcd.dwItemSpec == 0 { "Property" } else { "Value" };
                        draw_header_cell(nmcd.hdc, nmcd.rc, title, d.font_semibold, false, false, d.dpi);
                        LRESULT(CDRF_SKIPDEFAULT as isize)
                    }
                    _ => LRESULT(CDRF_DODEFAULT as isize),
                };
            }
            if nmhdr.idFrom == ID_PROPS_LIST {
                if nmhdr.code == NM_CUSTOMDRAW {
                    let lvcd = &mut *(lparam.0 as *mut NMLVCUSTOMDRAW);
                    return match lvcd.nmcd.dwDrawStage {
                        CDDS_PREPAINT => LRESULT(CDRF_NOTIFYITEMDRAW as isize),
                        CDDS_ITEMPREPAINT => {
                            let row = lvcd.nmcd.dwItemSpec;
                            let is_sel = (SendMessageW(d.hwnd_list, LVM_GETITEMSTATE, Some(WPARAM(row)), Some(LPARAM(LVIS_SELECTED.0 as isize))).0 as u32 & LVIS_SELECTED.0) != 0;
                            lvcd.nmcd.uItemState &= !CDIS_SELECTED;
                            lvcd.clrTextBk = if is_sel {
                                COLOR_ROW_SELECTED
                            } else if row % 2 == 1 {
                                COLOR_ROW_ALT
                            } else {
                                COLOR_CARD
                            };
                            LRESULT((CDRF_DODEFAULT | windows::Win32::UI::Controls::CDRF_NOTIFYSUBITEMDRAW) as isize)
                        }
                        windows::Win32::UI::Controls::NMCUSTOMDRAW_DRAW_STAGE(0x0003_0001) => {
                            // CDDS_SUBITEM | CDDS_ITEMPREPAINT
                            let row = lvcd.nmcd.dwItemSpec;
                            if lvcd.iSubItem == 0 {
                                lvcd.clrText = COLOR_TEXT_MUTED;
                            } else if d.rows.get(row).is_some_and(|(k, _)| k == "Certificate") {
                                lvcd.clrText = d.status_accent.unwrap_or(COLOR_TEXT);
                            } else {
                                lvcd.clrText = COLOR_TEXT;
                            }
                            LRESULT(CDRF_DODEFAULT as isize)
                        }
                        _ => LRESULT(CDRF_DODEFAULT as isize),
                    };
                } else if nmhdr.code == LVN_ITEMCHANGED {
                    let nmlv = &*(lparam.0 as *const NMLISTVIEW);
                    if (nmlv.uNewState & LVIS_SELECTED.0) != 0 {
                        if let Some((k, v)) = d.rows.get(nmlv.iItem as usize) {
                            let bar = format!("{k}: {v}");
                            let _ = SetWindowTextW(d.hwnd_value_bar, PCWSTR(to_wide(&bar).as_ptr()));
                        }
                    }
                }
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = wparam.0 & 0xFFFF;
            if id == ID_PROPS_COPY_ALL && !ptr.is_null() {
                let d = &*ptr;
                let sel = SendMessageW(d.hwnd_list, LVM_GETNEXTITEM, Some(WPARAM(usize::MAX)), Some(LPARAM(LVNI_SELECTED as isize))).0;
                let current_bar = if sel >= 0 {
                    d.rows.get(sel as usize).map(|(k, v)| format!("{k}: {v}")).unwrap_or_default()
                } else {
                    "Click a row to inspect full value".to_string()
                };
                copy_str_via_edit(d.hwnd_value_bar, &d.all_text, &current_bar);
                let _ = SetWindowTextW(d.hwnd_copy, w!("Copied!"));
            } else if id == ID_PROPS_CLOSE {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_KEYDOWN if wparam.0 as u16 == 0x1B => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_NCDESTROY => {
            if !ptr.is_null() {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                let data = Box::from_raw(ptr);
                if !data.image_list.is_invalid() {
                    let _ = ImageList_Destroy(Some(data.image_list));
                }
                delete_font_if_valid(data.font_title);
                delete_font_if_valid(data.font_body);
                delete_font_if_valid(data.font_small);
                delete_font_if_valid(data.font_semibold);
                let _ = DeleteObject(HGDIOBJ(data.brush_bg.0));
                let _ = DeleteObject(HGDIOBJ(data.brush_input.0));
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub unsafe fn open_properties_modal(main_hwnd: HWND, app: &AppItem) {
    let hinstance = windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap();
    let app_icon = LoadIconW(
        Some(hinstance.into()),
        PCWSTR(std::ptr::without_provenance::<u16>(1)),
    )
    .unwrap_or_default();
    PROPS_CLASS_ONCE.call_once(|| {
        let wc = WNDCLASSW {
            lpfnWndProc: Some(props_wnd_proc),
            hInstance: hinstance.into(),
            hIcon: app_icon,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: w!("PerdangaPropertiesWindow"),
            ..Default::default()
        };
        RegisterClassW(&wc);
    });

    let dpi = get_window_dpi(main_hwnd);
    let w = scale(680, dpi);
    let h = scale(520, dpi);
    let mut main_rc = RECT::default();
    let _ = GetWindowRect(main_hwnd, &mut main_rc);
    let x = main_rc.left + ((main_rc.right - main_rc.left) - w) / 2;
    let y = main_rc.top + ((main_rc.bottom - main_rc.top) - h) / 2;

    let title = format!("Properties — {}", app.name);
    let Ok(hwnd) = CreateWindowExW(
        Default::default(),
        w!("PerdangaPropertiesWindow"),
        PCWSTR(to_wide(&title).as_ptr()),
        WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_THICKFRAME | WS_MAXIMIZEBOX | WS_MINIMIZEBOX | WS_CLIPCHILDREN | WS_VISIBLE,
        x.max(0),
        y.max(0),
        w,
        h,
        Some(main_hwnd),
        None,
        Some(hinstance.into()),
        None,
    ) else {
        return;
    };

    enable_dark_title_bar(hwnd);
    let font_title = create_dpi_font(12, 600, dpi);
    let font_body = create_dpi_font(10, 400, dpi);
    let font_small = create_dpi_font(9, 400, dpi);
    let font_semibold = create_dpi_font(10, 600, dpi);

    fn or_dash(s: &str) -> &str {
        let t = s.trim();
        if t.is_empty() { "—" } else { t }
    }
    let cert_line = match app.cert_status.as_str() {
        "verified" => if app.cert_info.is_empty() { "Verified".to_string() } else { format!("Verified ({})", app.cert_info) },
        "unverified" => if app.cert_info.is_empty() { "Unverified".to_string() } else { format!("Unverified ({})", app.cert_info) },
        _ => "None".to_string(),
    };
    let (status_tint, status_accent) = row_highlight_colors(
        &app.cert_status,
        app.is_store_app,
        app.is_registered,
        app.uninstall_possible,
        false,
    );

    let subtitle = format!(
        "{}  ·  {}  ·  {}{}",
        or_dash(&app.publisher),
        or_dash(&app.version),
        format_size(app.size_kb),
        if app.arch.trim().is_empty() { String::new() } else { format!("  ·  {}", app.arch.trim()) }
    );

    let rows: Vec<(String, String)> = vec![
        ("Name".into(), or_dash(&app.name).into()),
        ("Publisher".into(), or_dash(&app.publisher).into()),
        ("Version".into(), or_dash(&app.version).into()),
        ("Category".into(), or_dash(&app.category).into()),
        ("Architecture".into(), or_dash(&app.arch).into()),
        ("Size".into(), format_size(app.size_kb)),
        ("Install Date".into(), or_dash(&app.install_date).into()),
        ("Registered".into(), if app.is_registered { "Yes" } else { "No" }.into()),
        ("Certificate".into(), cert_line),
        ("Install Location".into(), or_dash(&app.install_location).into()),
        ("Registry Key".into(), or_dash(&app.registry_path).into()),
        ("Uninstall String".into(), or_dash(&app.uninstall_string).into()),
        ("Quiet Uninstall".into(), or_dash(&app.quiet_uninstall_string).into()),
    ];

    let all_text = rows
        .iter()
        .map(|(k, v)| format!("{k}: {v}"))
        .collect::<Vec<_>>()
        .join("\r\n");

    let hwnd_list = CreateWindowExW(
        Default::default(),
        w!("SysListView32"),
        w!(""),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(LVS_REPORT | LVS_SINGLESEL | LVS_SHOWSELALWAYS),
        0,
        0,
        100,
        100,
        Some(hwnd),
        Some(HMENU(ID_PROPS_LIST as *mut _)),
        None,
        None,
    )
    .unwrap();
    SendMessageW(hwnd_list, WM_SETFONT, Some(WPARAM(font_body.0 as usize)), Some(LPARAM(1)));
    SendMessageW(
        hwnd_list,
        LVM_SETEXTENDEDLISTVIEWSTYLE,
        Some(WPARAM(0)),
        Some(LPARAM((LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER | LVS_EX_INFOTIP | LVS_EX_LABELTIP) as isize)),
    );
    let img_list = ImageList_Create(1, scale(24, dpi), ILC_COLOR32, 1, 1);
    SendMessageW(hwnd_list, LVM_SETIMAGELIST, Some(WPARAM(LVSIL_SMALL as usize)), Some(LPARAM(img_list.0)));

    let hwnd_header = HWND(SendMessageW(hwnd_list, LVM_GETHEADER, None, None).0 as *mut _);
    apply_dark_listview_theme(hwnd_list, hwnd_header);
    install_header_dark_subclass(hwnd_header);
    let _ = SetWindowSubclass(hwnd_list, Some(listview_subclass_proc), 1, 0);

    insert_column(hwnd_list, 0, "Property", scale(150, dpi), LVCFMT_LEFT.0);
    insert_column(hwnd_list, 1, "Value", scale(460, dpi), LVCFMT_LEFT.0);

    for (idx, (k, v)) in rows.iter().enumerate() {
        let mut key_w = to_wide(k);
        let item = LVITEMW {
            mask: LVIF_TEXT,
            iItem: idx as i32,
            iSubItem: 0,
            pszText: windows::core::PWSTR(key_w.as_mut_ptr()),
            ..Default::default()
        };
        SendMessageW(hwnd_list, LVM_INSERTITEMW, Some(WPARAM(0)), Some(LPARAM(&item as *const _ as isize)));
        set_subitem_text(hwnd_list, idx as i32, 1, v);
    }

    let hwnd_value_bar = CreateWindowExW(
        Default::default(),
        w!("EDIT"),
        w!("Click a row to inspect full value"),
        WS_CHILD | WS_VISIBLE | WINDOW_STYLE(ES_READONLY as u32 | ES_AUTOHSCROLL as u32),
        0,
        0,
        100,
        20,
        Some(hwnd),
        Some(HMENU(ID_PROPS_VALUE_BAR as *mut _)),
        None,
        None,
    )
    .unwrap_or_default();
    SendMessageW(hwnd_value_bar, WM_SETFONT, Some(WPARAM(font_small.0 as usize)), Some(LPARAM(1)));

    let hwnd_copy = create_owner_button(hwnd, ID_PROPS_COPY_ALL, "Copy All", font_semibold);
    let hwnd_close = create_owner_button(hwnd, ID_PROPS_CLOSE, "Close", font_semibold);

    let data = Box::into_raw(Box::new(PropsWindowData {
        hwnd_list,
        hwnd_header,
        hwnd_value_bar,
        hwnd_copy,
        hwnd_close,
        header_rect: RECT::default(),
        card_rect: RECT::default(),
        bar_rect: RECT::default(),
        app_name: app.name.clone(),
        subtitle,
        status_accent,
        status_tint,
        rows,
        all_text,
        font_title,
        font_body,
        font_small,
        font_semibold,
        brush_bg: CreateSolidBrush(COLOR_BG),
        brush_input: CreateSolidBrush(COLOR_INPUT),
        image_list: img_list,
        dpi,
    }));
    SetWindowLongPtrW(hwnd, GWLP_USERDATA, data as isize);
    SendMessageW(hwnd, WM_SIZE, None, None);
    let _ = ShowWindow(hwnd, SW_SHOW);
    let _ = InvalidateRect(Some(hwnd), None, true);
}
