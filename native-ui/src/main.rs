#![windows_subsystem = "windows"]

mod bridge;
mod icons;
mod layout;
mod listview;
mod modal;
mod props;
mod regtree;
mod settings;
mod state;
mod theme;

use bridge::{AppItem, BridgeClient};
use icons::{add_app_icon_or_fallback, create_app_image_list};
use layout::layout_main_window;
use listview::{
    apply_saved_column_widths, capture_and_save_table_settings, fit_main_columns, get_app_by_row,
    init_main_columns, listview_subclass_proc, refresh_list_filter_and_sort, select_all_rows,
    show_row_context_menu, switch_category, uninstall_selected_rows, update_selection_ui,
    update_tab_labels,
};
use modal::{modal_wnd_proc, open_uninstall_modal};
use settings::load_settings;
use state::{
    create_dpi_font, create_owner_button, delete_font_if_valid, get_window_dpi,
    post_string_message, scale, to_wide, AppState, CategoryFilter, EM_SETCUEBANNER, HDN_ENDDRAG,
    HDN_ENDTRACKW, ID_HIGHLIGHT, ID_LEGEND, ID_LISTVIEW, ID_REFRESH, ID_SEARCH, ID_SEARCH_CLEAR,
    ID_STATUS, ID_TAB_ALL,
    ID_TAB_APPS, ID_TAB_COMPONENTS, ID_TAB_DRIVERS, ID_TAB_WINDOWS, ID_UNINSTALL, LVM_GETHEADER,
    MAIN_STATE, TIMER_PROGRESS, WM_APP_APPS_LOADED, WM_APP_PROGRESS,
};
use std::sync::Arc;
use theme::{
    apply_dark_listview_theme, draw_button, draw_header_cell, draw_indeterminate_progress,
    draw_rounded_card, draw_row_accent_bar, draw_search_icon, enable_dark_title_bar,
    install_header_dark_subclass, row_highlight_colors, show_color_legend_popup, ButtonStyle,
    COLOR_BG, COLOR_BORDER, COLOR_BORDER_SUB, COLOR_CARD, COLOR_INPUT, COLOR_ROW_SELECTED,
    COLOR_ROW_SELECTED_UNFOCUSED, COLOR_TEXT, COLOR_TEXT_MUTED,
};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, FillRect, InvalidateRect, SetBkColor,
    SetTextColor, HBRUSH, HFONT, HGDIOBJ, PAINTSTRUCT,
};
use windows::Win32::UI::Controls::{
    CDDS_ITEMPOSTPAINT, CDDS_ITEMPREPAINT, CDDS_PREPAINT, CDIS_SELECTED, CDRF_DODEFAULT,
    CDRF_NOTIFYITEMDRAW, CDRF_NOTIFYPOSTPAINT, CDRF_SKIPDEFAULT, DRAWITEMSTRUCT,
    ICC_LISTVIEW_CLASSES,
    ICC_PROGRESS_CLASS, ICC_STANDARD_CLASSES, ICC_TREEVIEW_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx,
    ImageList_Destroy, LVM_GETITEMSTATE, LVM_SETEXTENDEDLISTVIEWSTYLE, LVM_SETIMAGELIST,
    LVN_COLUMNCLICK, LVN_ITEMCHANGED, LVN_KEYDOWN, LVSIL_SMALL, LVS_EX_DOUBLEBUFFER,
    LVS_EX_FULLROWSELECT, LVS_EX_HEADERDRAGDROP, LVS_EX_INFOTIP, LVS_EX_LABELTIP, LVS_REPORT,
    LVS_SHOWSELALWAYS, LVIS_SELECTED,
    NMCUSTOMDRAW, NMHDR, NMITEMACTIVATE, NMLISTVIEW, NMLVCUSTOMDRAW, NMLVKEYDOWN, NM_CUSTOMDRAW,
    NM_DBLCLK, NM_RCLICK,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, GetFocus, GetKeyState, SetFocus};
use windows::Win32::UI::Shell::SetWindowSubclass;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClientRect, GetMessageW, KillTimer,
    LoadCursorW, LoadIconW, PostMessageW, PostQuitMessage, RegisterClassW, SendMessageW, SetTimer,
    SetWindowPos, SetWindowTextW, ShowWindow, TranslateMessage, CW_USEDEFAULT, EN_CHANGE,
    ES_AUTOHSCROLL, HMENU, IDC_ARROW, MINMAXINFO, MSG, SWP_NOACTIVATE, SWP_NOZORDER, SW_SHOW,
    WINDOW_STYLE, WM_COMMAND, WM_CREATE, WM_CTLCOLOREDIT, WM_CTLCOLORSTATIC, WM_DESTROY,
    WM_DPICHANGED, WM_DRAWITEM, WM_ERASEBKGND, WM_GETMINMAXINFO, WM_KEYDOWN, WM_NOTIFY, WM_PAINT, WM_SETFONT, WM_SIZE, WM_TIMER,
    WNDCLASSW, WS_CHILD, WS_CLIPCHILDREN, WS_OVERLAPPEDWINDOW, WS_TABSTOP, WS_VISIBLE,
};

const VK_RETURN_U16: u16 = 0x0D;
const VK_ESCAPE_U16: u16 = 0x1B;
const VK_DELETE_U16: u16 = 0x2E;
const VK_F5_U16: u16 = 0x74;
const VK_CONTROL_I32: i32 = 0x11;
const VK_A_U16: u16 = 0x41;
const VK_F_U16: u16 = 0x46;

fn main() {
    unsafe {
        let icc = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_LISTVIEW_CLASSES | ICC_STANDARD_CLASSES | ICC_PROGRESS_CLASS | ICC_TREEVIEW_CLASSES,
        };
        let _ = InitCommonControlsEx(&icc);

        let hinstance = windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap();
        let cursor = LoadCursorW(None, IDC_ARROW).unwrap();
        let app_icon = LoadIconW(
            Some(hinstance.into()),
            PCWSTR(std::ptr::without_provenance::<u16>(1)),
        )
        .unwrap_or_default();
        let bg_brush = CreateSolidBrush(COLOR_BG);

        let main_class = WNDCLASSW {
            lpfnWndProc: Some(main_wnd_proc),
            hInstance: hinstance.into(),
            lpszClassName: w!("PerdangaMainWindow"),
            hIcon: app_icon,
            hCursor: cursor,
            hbrBackground: bg_brush,
            ..Default::default()
        };
        RegisterClassW(&main_class);

        let modal_class = WNDCLASSW {
            lpfnWndProc: Some(modal_wnd_proc),
            hInstance: hinstance.into(),
            lpszClassName: w!("PerdangaModalWindow"),
            hIcon: app_icon,
            hCursor: cursor,
            hbrBackground: bg_brush,
            ..Default::default()
        };
        RegisterClassW(&modal_class);

        let saved = load_settings();
        let init_w = saved.window_width.unwrap_or(1120).clamp(720, 3840);
        let init_h = saved.window_height.unwrap_or(700).clamp(480, 2160);

        let hwnd = CreateWindowExW(
            Default::default(),
            w!("PerdangaMainWindow"),
            w!("Perdanga Uninstaller"),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            init_w,
            init_h,
            None,
            None,
            Some(hinstance.into()),
            None,
        )
        .expect("Failed to create main window");

        enable_dark_title_bar(hwnd);
        let _ = ShowWindow(hwnd, SW_SHOW);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).into() {
            if msg.message == WM_KEYDOWN && handle_global_shortcut(msg.wParam.0 as u16) {
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

unsafe fn handle_global_shortcut(vk: u16) -> bool {
    let ctrl_down = (GetKeyState(VK_CONTROL_I32) as u16 & 0x8000) != 0;
    let modal_open = MAIN_STATE.with(|c| c.borrow().as_ref().and_then(|s| s.hwnd_modal).is_some());
    if modal_open {
        return false;
    }

    if ctrl_down && vk == VK_F_U16 {
        MAIN_STATE.with(|c| {
            if let Some(s) = c.borrow().as_ref() {
                let _ = SetFocus(Some(s.hwnd_search));
            }
        });
        return true;
    }

    if vk == VK_ESCAPE_U16 {
        let hwnd_search_to_clear = MAIN_STATE.with(|c| {
            c.borrow().as_ref().and_then(|s| {
                if !state::get_window_text_string(s.hwnd_search).is_empty() {
                    Some(s.hwnd_search)
                } else {
                    None
                }
            })
        });
        if let Some(h) = hwnd_search_to_clear {
            let _ = SetWindowTextW(h, w!(""));
            return true;
        }
    }

    if vk == VK_F5_U16 {
        start_load_apps();
        return true;
    }

    false
}

pub fn start_load_apps() {
    let info = MAIN_STATE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let state = guard.as_mut()?;
        if state.busy {
            return None;
        }
        state.busy = true;
        state.progress_phase = 0;
        Some((
            Arc::clone(&state.bridge),
            state.hwnd_main,
            state.hwnd_refresh,
            state.hwnd_uninstall,
            state.hwnd_status,
            state.progress_rect,
        ))
    });

    let Some((bridge, hwnd_main, hwnd_refresh, hwnd_uninstall, hwnd_status, progress_rect)) = info
    else {
        return;
    };

    unsafe {
        let _ = EnableWindow(hwnd_refresh, false);
        let _ = EnableWindow(hwnd_uninstall, false);
        let _ = SetWindowTextW(hwnd_status, w!("Scanning installed programs..."));
        SetTimer(Some(hwnd_main), TIMER_PROGRESS, 35, None);
        let _ = InvalidateRect(Some(hwnd_main), Some(&progress_rect), true);
    }

    let hwnd_main_raw = hwnd_main.0 as isize;
    std::thread::spawn(move || {
        let hwnd_main = HWND(hwnd_main_raw as *mut _);
        let res = bridge.list_apps(|stage| {
            post_string_message(hwnd_main, WM_APP_PROGRESS, stage.to_string());
        });
        let raw = Box::into_raw(Box::new(res));
        unsafe {
            if PostMessageW(Some(hwnd_main), WM_APP_APPS_LOADED, WPARAM(0), LPARAM(raw as isize))
                .is_err()
            {
                drop(Box::from_raw(raw));
            }
        }
    });
}

unsafe fn rebuild_image_list_for_dpi(state: &mut AppState) {
    let icon_px = scale(32, state.dpi).max(24);
    let new_list = create_app_image_list(icon_px);
    let mut indices = Vec::with_capacity(state.apps.len());
    for app in &state.apps {
        indices.push(add_app_icon_or_fallback(
            new_list,
            &app.icon_base64,
            &app.name,
            &app.category,
            icon_px,
        ));
    }
    SendMessageW(
        state.hwnd_list,
        LVM_SETIMAGELIST,
        Some(WPARAM(LVSIL_SMALL as usize)),
        Some(LPARAM(new_list.0)),
    );
    let old = state.image_list;
    state.image_list = new_list;
    state.app_icon_indices = indices;
    if !old.is_invalid() {
        let _ = ImageList_Destroy(Some(old));
    }
}

unsafe extern "system" fn main_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            let dpi = get_window_dpi(hwnd);
            let font_body = create_dpi_font(10, 400, dpi);
            let font_small = create_dpi_font(9, 400, dpi);
            let font_semibold = create_dpi_font(10, 600, dpi);
            let font_title = create_dpi_font(13, 600, dpi);

            let brush_bg = CreateSolidBrush(COLOR_BG);
            let brush_input = CreateSolidBrush(COLOR_INPUT);

            let hwnd_tab_apps = create_owner_button(hwnd, ID_TAB_APPS, "Apps (0)", font_semibold);
            let hwnd_tab_windows = create_owner_button(hwnd, ID_TAB_WINDOWS, "Windows (0)", font_semibold);
            let hwnd_tab_drivers = create_owner_button(hwnd, ID_TAB_DRIVERS, "Drivers (0)", font_semibold);
            let hwnd_tab_components = create_owner_button(hwnd, ID_TAB_COMPONENTS, "Components (0)", font_semibold);
            let hwnd_tab_all = create_owner_button(hwnd, ID_TAB_ALL, "All (0)", font_semibold);

            let hwnd_search = CreateWindowExW(
                Default::default(),
                w!("EDIT"),
                w!(""),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                0,
                0,
                260,
                20,
                Some(hwnd),
                Some(HMENU(ID_SEARCH as *mut _)),
                None,
                None,
            )
            .unwrap();
            SendMessageW(hwnd_search, WM_SETFONT, Some(WPARAM(font_body.0 as usize)), Some(LPARAM(1)));
            let cue = to_wide("Search");
            SendMessageW(hwnd_search, EM_SETCUEBANNER, Some(WPARAM(1)), Some(LPARAM(cue.as_ptr() as isize)));

            let hwnd_search_clear = create_owner_button(hwnd, ID_SEARCH_CLEAR, "×", font_semibold);

            let hwnd_list = CreateWindowExW(
                Default::default(),
                w!("SysListView32"),
                w!(""),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(LVS_REPORT | LVS_SHOWSELALWAYS),
                0,
                0,
                900,
                480,
                Some(hwnd),
                Some(HMENU(ID_LISTVIEW as *mut _)),
                None,
                None,
            )
            .unwrap();
            SendMessageW(hwnd_list, WM_SETFONT, Some(WPARAM(font_body.0 as usize)), Some(LPARAM(1)));
            SendMessageW(
                hwnd_list,
                LVM_SETEXTENDEDLISTVIEWSTYLE,
                Some(WPARAM(0)),
                Some(LPARAM(
                    (LVS_EX_FULLROWSELECT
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

            let image_list = create_app_image_list(scale(32, dpi).max(24));
            SendMessageW(
                hwnd_list,
                LVM_SETIMAGELIST,
                Some(WPARAM(LVSIL_SMALL as usize)),
                Some(LPARAM(image_list.0)),
            );

            let saved = load_settings();
            let custom_columns = saved.column_widths_96.is_some();
            let col_widths_96 = saved.column_widths_96.unwrap_or([360, 210, 125, 100, 115]);
            let col_order = saved.column_order.unwrap_or([0, 1, 2, 3, 4]);
            let sort_col = saved.sort_col.unwrap_or(0).min(4);
            let sort_asc = saved.sort_asc.unwrap_or(true);
            let highlight_enabled = saved.highlight_enabled.unwrap_or(true);

            init_main_columns(hwnd_list, dpi, col_widths_96, col_order);

            let hwnd_status = CreateWindowExW(
                Default::default(),
                w!("STATIC"),
                w!("Preparing scan..."),
                WS_CHILD | WS_VISIBLE,
                0,
                0,
                400,
                20,
                Some(hwnd),
                Some(HMENU(ID_STATUS as *mut _)),
                None,
                None,
            )
            .unwrap();
            SendMessageW(hwnd_status, WM_SETFONT, Some(WPARAM(font_small.0 as usize)), Some(LPARAM(1)));

            let hwnd_legend = create_owner_button(hwnd, ID_LEGEND, "Legend", font_semibold);
            let hwnd_refresh = create_owner_button(hwnd, ID_REFRESH, "Refresh", font_semibold);
            let hwnd_uninstall = create_owner_button(hwnd, ID_UNINSTALL, "Uninstall", font_semibold);
            let _ = EnableWindow(hwnd_uninstall, false);

            let state = Box::new(AppState {
                bridge: Arc::new(BridgeClient::new()),
                dpi,
                hwnd_main: hwnd,
                hwnd_tab_apps,
                hwnd_tab_windows,
                hwnd_tab_drivers,
                hwnd_tab_components,
                hwnd_tab_all,
                hwnd_search,
                hwnd_search_clear,
                hwnd_list,
                hwnd_header,
                hwnd_status,
                hwnd_legend,
                hwnd_refresh,
                hwnd_uninstall,
                hwnd_modal: None,
                font_body,
                font_small,
                font_semibold,
                font_title,
                brush_bg,
                brush_input,
                image_list,
                apps: Vec::new(),
                app_icon_indices: Vec::new(),
                visible_indices: Vec::new(),
                category: CategoryFilter::Apps,
                sort_col,
                sort_asc,
                custom_columns,
                highlight_enabled,
                column_widths_96: col_widths_96,
                column_order: col_order,
                busy: false,
                progress_phase: 0,
                search_rect: RECT::default(),
                card_rect: RECT::default(),
                progress_rect: RECT::default(),
            });

            MAIN_STATE.with(|cell| {
                *cell.borrow_mut() = Some(state);
            });

            layout_main_window(hwnd);
            start_load_apps();
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut client = RECT::default();
            let _ = GetClientRect(hwnd, &mut client);

            MAIN_STATE.with(|cell| {
                if let Ok(guard) = cell.try_borrow() {
                    if let Some(state) = guard.as_ref() {
                        FillRect(hdc, &client, state.brush_bg);
                        draw_rounded_card(hdc, state.search_rect, COLOR_INPUT, COLOR_BORDER_SUB, scale(8, state.dpi));
                        draw_search_icon(hdc, state.search_rect, state.dpi);
                        draw_rounded_card(hdc, state.card_rect, COLOR_CARD, COLOR_BORDER, scale(10, state.dpi));

                        if state.busy {
                            draw_indeterminate_progress(hdc, state.progress_rect, state.progress_phase, state.dpi);
                        }
                    }
                }
            });

            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_CTLCOLORSTATIC => {
            let hdc = windows::Win32::Graphics::Gdi::HDC(wparam.0 as *mut _);
            let mut result_brush = HBRUSH::default();
            MAIN_STATE.with(|cell| {
                if let Ok(guard) = cell.try_borrow() {
                    if let Some(state) = guard.as_ref() {
                        SetBkColor(hdc, COLOR_BG);
                        SetTextColor(hdc, COLOR_TEXT_MUTED);
                        result_brush = state.brush_bg;
                    }
                }
            });
            LRESULT(result_brush.0 as isize)
        }
        WM_CTLCOLOREDIT => {
            let hdc = windows::Win32::Graphics::Gdi::HDC(wparam.0 as *mut _);
            let mut result_brush = HBRUSH::default();
            MAIN_STATE.with(|cell| {
                if let Ok(guard) = cell.try_borrow() {
                    if let Some(state) = guard.as_ref() {
                        SetBkColor(hdc, COLOR_INPUT);
                        SetTextColor(hdc, COLOR_TEXT);
                        result_brush = state.brush_input;
                    }
                }
            });
            LRESULT(result_brush.0 as isize)
        }
        WM_DRAWITEM => {
            let dis = &*(lparam.0 as *const DRAWITEMSTRUCT);
            MAIN_STATE.with(|cell| {
                if let Ok(guard) = cell.try_borrow() {
                    if let Some(state) = guard.as_ref() {
                        let (style, bg) = match dis.CtlID as usize {
                            ID_TAB_APPS => (ButtonStyle::NavTab { active: state.category == CategoryFilter::Apps }, COLOR_BG),
                            ID_TAB_WINDOWS => (ButtonStyle::NavTab { active: state.category == CategoryFilter::Windows }, COLOR_BG),
                            ID_TAB_DRIVERS => (ButtonStyle::NavTab { active: state.category == CategoryFilter::Drivers }, COLOR_BG),
                            ID_TAB_COMPONENTS => (ButtonStyle::NavTab { active: state.category == CategoryFilter::Components }, COLOR_BG),
                            ID_TAB_ALL => (ButtonStyle::NavTab { active: state.category == CategoryFilter::All }, COLOR_BG),
                            ID_SEARCH_CLEAR => (ButtonStyle::Subtle, COLOR_INPUT),
                            ID_LEGEND => (ButtonStyle::Subtle, COLOR_BG),
                            ID_UNINSTALL => (ButtonStyle::Primary, COLOR_BG),
                            _ => (ButtonStyle::Action, COLOR_BG),
                        };
                        draw_button(dis, style, state.font_semibold, state.dpi, bg);
                    }
                }
            });
            LRESULT(1)
        }
        WM_TIMER => {
            if wparam.0 == TIMER_PROGRESS {
                let rect_to_invalidate = MAIN_STATE.with(|cell| {
                    let mut guard = cell.borrow_mut();
                    let state = guard.as_mut()?;
                    if state.busy {
                        state.progress_phase = state.progress_phase.wrapping_add(1);
                        Some(state.progress_rect)
                    } else {
                        None
                    }
                });
                if let Some(r) = rect_to_invalidate {
                    let _ = InvalidateRect(Some(hwnd), Some(&r), false);
                }
            }
            LRESULT(0)
        }
        WM_GETMINMAXINFO => {
            let dpi = MAIN_STATE.with(|c| c.try_borrow().ok().and_then(|g| g.as_ref().map(|s| s.dpi)).unwrap_or(96));
            let mmi = &mut *(lparam.0 as *mut MINMAXINFO);
            mmi.ptMinTrackSize.x = scale(850, dpi);
            mmi.ptMinTrackSize.y = scale(480, dpi);
            LRESULT(0)
        }
        WM_SIZE => {
            layout_main_window(hwnd);
            LRESULT(0)
        }
        WM_DPICHANGED => {
            let new_dpi = (wparam.0 & 0xFFFF) as u32;
            if new_dpi >= 96 {
                MAIN_STATE.with(|cell| {
                    if let Some(state) = cell.borrow_mut().as_mut() {
                        state.dpi = new_dpi;
                        delete_font_if_valid(state.font_body);
                        delete_font_if_valid(state.font_small);
                        delete_font_if_valid(state.font_semibold);
                        delete_font_if_valid(state.font_title);
                        state.font_body = create_dpi_font(10, 400, new_dpi);
                        state.font_small = create_dpi_font(9, 400, new_dpi);
                        state.font_semibold = create_dpi_font(10, 600, new_dpi);
                        state.font_title = create_dpi_font(13, 600, new_dpi);

                        SendMessageW(state.hwnd_search, WM_SETFONT, Some(WPARAM(state.font_body.0 as usize)), Some(LPARAM(1)));
                        SendMessageW(state.hwnd_list, WM_SETFONT, Some(WPARAM(state.font_body.0 as usize)), Some(LPARAM(1)));
                        SendMessageW(state.hwnd_status, WM_SETFONT, Some(WPARAM(state.font_small.0 as usize)), Some(LPARAM(1)));
                        for btn in [
                            state.hwnd_tab_apps,
                            state.hwnd_tab_windows,
                            state.hwnd_tab_drivers,
                            state.hwnd_tab_components,
                            state.hwnd_tab_all,
                            state.hwnd_search_clear,
                            state.hwnd_legend,
                            state.hwnd_refresh,
                            state.hwnd_uninstall,
                        ] {
                            SendMessageW(btn, WM_SETFONT, Some(WPARAM(state.font_semibold.0 as usize)), Some(LPARAM(1)));
                        }

                        if state.custom_columns {
                            apply_saved_column_widths(state.hwnd_list, new_dpi, state.column_widths_96);
                        } else {
                            fit_main_columns(state.hwnd_list, new_dpi);
                        }
                        rebuild_image_list_for_dpi(state);
                    }
                });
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
                layout_main_window(hwnd);
                refresh_list_filter_and_sort();
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = wparam.0 & 0xFFFF;
            let code = ((wparam.0 >> 16) & 0xFFFF) as u32;
            match id {
                ID_HIGHLIGHT => {
                    let list_opt = MAIN_STATE.with(|cell| {
                        let mut guard = cell.borrow_mut();
                        let state = guard.as_mut()?;
                        state.highlight_enabled = !state.highlight_enabled;
                        Some(state.hwnd_list)
                    });
                    if let Some(list) = list_opt {
                        let _ = InvalidateRect(Some(list), None, true);
                        capture_and_save_table_settings(hwnd);
                    }
                }
                ID_LEGEND => {
                    let info = MAIN_STATE.with(|cell| {
                        cell.borrow().as_ref().map(|s| {
                            (s.hwnd_legend, s.font_semibold, s.font_small, s.dpi, s.highlight_enabled)
                        })
                    });
                    if let Some((btn, f_semi, f_small, dpi, hl_on)) = info {
                        show_color_legend_popup(hwnd, btn, f_semi, f_small, dpi, hl_on, ID_HIGHLIGHT);
                    }
                }
                ID_REFRESH => start_load_apps(),
                ID_UNINSTALL => uninstall_selected_rows(hwnd, false),
                ID_SEARCH_CLEAR => {
                    let hwnd_search = MAIN_STATE.with(|cell| {
                        cell.borrow().as_ref().map(|s| s.hwnd_search)
                    });
                    if let Some(h) = hwnd_search {
                        let _ = SetWindowTextW(h, w!(""));
                        let _ = SetFocus(Some(h));
                    }
                }
                ID_TAB_APPS => switch_category(CategoryFilter::Apps),
                ID_TAB_WINDOWS => switch_category(CategoryFilter::Windows),
                ID_TAB_DRIVERS => switch_category(CategoryFilter::Drivers),
                ID_TAB_COMPONENTS => switch_category(CategoryFilter::Components),
                ID_TAB_ALL => switch_category(CategoryFilter::All),
                ID_SEARCH if code == EN_CHANGE => {
                    layout_main_window(hwnd);
                    refresh_list_filter_and_sort();
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_NOTIFY => {
            let nmhdr = &*(lparam.0 as *const NMHDR);
            let is_header = MAIN_STATE.with(|cell| {
                cell.try_borrow()
                    .ok()
                    .and_then(|g| g.as_ref().map(|s| s.hwnd_header == nmhdr.hwndFrom))
                    .unwrap_or(false)
            });

            if is_header && (nmhdr.code == HDN_ENDTRACKW || nmhdr.code == HDN_ENDDRAG) {
                MAIN_STATE.with(|cell| {
                    if let Some(state) = cell.borrow_mut().as_mut() {
                        if nmhdr.code == HDN_ENDTRACKW {
                            state.custom_columns = true;
                        }
                    }
                });
                capture_and_save_table_settings(hwnd);
                return LRESULT(0);
            }

            if is_header && nmhdr.code == NM_CUSTOMDRAW {
                let nmcd = &*(lparam.0 as *const NMCUSTOMDRAW);
                return match nmcd.dwDrawStage {
                    CDDS_PREPAINT => LRESULT(CDRF_NOTIFYITEMDRAW as isize),
                    CDDS_ITEMPREPAINT => {
                        let col_idx = nmcd.dwItemSpec;
                        let (font, sort_col, sort_asc, dpi) = MAIN_STATE.with(|cell| {
                            cell.try_borrow()
                                .ok()
                                .and_then(|g| g.as_ref().map(|s| (s.font_semibold, s.sort_col, s.sort_asc, s.dpi)))
                                .unwrap_or((HFONT::default(), 0, true, 96))
                        });
                        let base_name = match col_idx {
                            0 => "Application",
                            1 => "Publisher",
                            2 => "Version",
                            3 => "Size",
                            4 => "Install Date",
                            _ => "",
                        };
                        let is_sorted = col_idx == sort_col;
                        let title = if is_sorted {
                            let arrow = if sort_asc { "▲" } else { "▼" };
                            format!("{base_name} {arrow}")
                        } else {
                            base_name.to_string()
                        };
                        draw_header_cell(nmcd.hdc, nmcd.rc, &title, font, col_idx == 3, is_sorted, dpi);
                        LRESULT(CDRF_SKIPDEFAULT as isize)
                    }
                    _ => LRESULT(CDRF_DODEFAULT as isize),
                };
            }

            if nmhdr.idFrom == ID_LISTVIEW {
                if nmhdr.code == NM_CUSTOMDRAW {
                    let lvcd = &mut *(lparam.0 as *mut NMLVCUSTOMDRAW);
                    match lvcd.nmcd.dwDrawStage {
                        CDDS_PREPAINT => return LRESULT(CDRF_NOTIFYITEMDRAW as isize),
                        CDDS_ITEMPREPAINT => {
                            let row = lvcd.nmcd.dwItemSpec;
                            let app_idx = lvcd.nmcd.lItemlParam.0 as usize;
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
                            let focused = GetFocus() == nmhdr.hwndFrom;
                            lvcd.clrText = COLOR_TEXT;

                            let (tint_bg, has_accent) = MAIN_STATE.with(|cell| {
                                cell.try_borrow()
                                    .ok()
                                    .and_then(|g| {
                                        let state = g.as_ref()?;
                                        if !state.highlight_enabled {
                                            return Some((
                                                row_highlight_colors("none", false, true, true, row % 2 == 1).0,
                                                false,
                                            ));
                                        }
                                        let app = state.apps.get(app_idx).or_else(|| {
                                            state.visible_indices.get(row).and_then(|&i| state.apps.get(i))
                                        })?;
                                        let (bg, accent) = row_highlight_colors(
                                            &app.cert_status,
                                            app.is_store_app,
                                            app.is_registered,
                                            app.uninstall_possible,
                                            row % 2 == 1,
                                        );
                                        Some((bg, accent.is_some()))
                                    })
                                    .unwrap_or_else(|| (row_highlight_colors("none", false, true, true, row % 2 == 1).0, false))
                            });

                            lvcd.clrTextBk = if is_selected {
                                if focused {
                                    COLOR_ROW_SELECTED
                                } else {
                                    COLOR_ROW_SELECTED_UNFOCUSED
                                }
                            } else {
                                tint_bg
                            };
                            return LRESULT(if has_accent {
                                (CDRF_DODEFAULT | CDRF_NOTIFYPOSTPAINT) as isize
                            } else {
                                CDRF_DODEFAULT as isize
                            });
                        }
                        CDDS_ITEMPOSTPAINT => {
                            let row = lvcd.nmcd.dwItemSpec;
                            let app_idx = lvcd.nmcd.lItemlParam.0 as usize;
                            let info = MAIN_STATE.with(|cell| {
                                cell.try_borrow().ok().and_then(|g| {
                                    let state = g.as_ref()?;
                                    if !state.highlight_enabled {
                                        return None;
                                    }
                                    let app = state.apps.get(app_idx).or_else(|| {
                                        state.visible_indices.get(row).and_then(|&i| state.apps.get(i))
                                    })?;
                                    let (_, accent) = row_highlight_colors(
                                        &app.cert_status,
                                        app.is_store_app,
                                        app.is_registered,
                                        app.uninstall_possible,
                                        row % 2 == 1,
                                    );
                                    accent.map(|c| (c, state.dpi))
                                })
                            });
                            if let Some((accent, dpi)) = info {
                                draw_row_accent_bar(lvcd.nmcd.hdc, lvcd.nmcd.rc, accent, dpi);
                            }
                            return LRESULT(CDRF_DODEFAULT as isize);
                        }
                        _ => return LRESULT(CDRF_DODEFAULT as isize),
                    }
                } else if nmhdr.code == LVN_COLUMNCLICK {
                    let nmlv = &*(lparam.0 as *const NMLISTVIEW);
                    let col = nmlv.iSubItem as usize;
                    let hdr = MAIN_STATE.with(|cell| {
                        let mut guard = cell.borrow_mut();
                        let state = guard.as_mut()?;
                        if state.sort_col == col {
                            state.sort_asc = !state.sort_asc;
                        } else {
                            state.sort_col = col;
                            state.sort_asc = true;
                        }
                        Some(state.hwnd_header)
                    });
                    if let Some(h) = hdr {
                        let _ = InvalidateRect(Some(h), None, false);
                    }
                    refresh_list_filter_and_sort();
                    capture_and_save_table_settings(hwnd);
                } else if nmhdr.code == LVN_ITEMCHANGED {
                    update_selection_ui();
                } else if nmhdr.code == LVN_KEYDOWN {
                    let kd = &*(lparam.0 as *const NMLVKEYDOWN);
                    let ctrl_down = (GetKeyState(VK_CONTROL_I32) as u16 & 0x8000) != 0;
                    if ctrl_down && kd.wVKey == VK_A_U16 {
                        select_all_rows(nmhdr.hwndFrom);
                    } else if kd.wVKey == VK_DELETE_U16 || kd.wVKey == VK_RETURN_U16 {
                        uninstall_selected_rows(hwnd, false);
                    } else if kd.wVKey == VK_F5_U16 {
                        start_load_apps();
                    }
                } else if nmhdr.code == NM_DBLCLK {
                    let nmia = &*(lparam.0 as *const NMITEMACTIVATE);
                    if nmia.iItem >= 0 {
                        if let Some(app) = get_app_by_row(nmia.iItem) {
                            if app.uninstall_possible {
                                open_uninstall_modal(hwnd, vec![app], false);
                            }
                        }
                    }
                } else if nmhdr.code == NM_RCLICK {
                    let nmia = &*(lparam.0 as *const NMITEMACTIVATE);
                    if nmia.iItem >= 0 {
                        show_row_context_menu(hwnd, nmia.iItem);
                    }
                }
            }
            LRESULT(0)
        }
        WM_APP_PROGRESS => {
            let text = Box::from_raw(lparam.0 as *mut String);
            MAIN_STATE.with(|cell| {
                if let Some(state) = cell.borrow().as_ref() {
                    let _ = SetWindowTextW(state.hwnd_status, PCWSTR(to_wide(&text).as_ptr()));
                }
            });
            LRESULT(0)
        }
        WM_APP_APPS_LOADED => {
            let result = Box::from_raw(lparam.0 as *mut Result<Vec<AppItem>, String>);
            let _ = KillTimer(Some(hwnd), TIMER_PROGRESS);

            let (hwnd_refresh, hwnd_status, progress_rect) = MAIN_STATE.with(|cell| {
                let mut guard = cell.borrow_mut();
                let state = guard.as_mut().unwrap();
                state.busy = false;
                (state.hwnd_refresh, state.hwnd_status, state.progress_rect)
            });

            let _ = EnableWindow(hwnd_refresh, true);
            let _ = InvalidateRect(Some(hwnd), Some(&progress_rect), true);

            match *result {
                Ok(apps) => {
                    MAIN_STATE.with(|cell| {
                        if let Some(state) = cell.borrow_mut().as_mut() {
                            state.apps = apps;
                            rebuild_image_list_for_dpi(state);
                        }
                    });
                    update_tab_labels();
                    refresh_list_filter_and_sort();
                }
                Err(err) => {
                    update_tab_labels();
                    refresh_list_filter_and_sort();
                    let msg = format!("Failed to load installed programs:\n{err}");
                    let _ = SetWindowTextW(hwnd_status, PCWSTR(to_wide(&format!("Error: {err}")).as_ptr()));
                    let _ = windows::Win32::UI::WindowsAndMessaging::MessageBoxW(
                        Some(hwnd),
                        PCWSTR(to_wide(&msg).as_ptr()),
                        w!("Perdanga Uninstaller"),
                        windows::Win32::UI::WindowsAndMessaging::MB_OK
                            | windows::Win32::UI::WindowsAndMessaging::MB_ICONERROR,
                    );
                }
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            capture_and_save_table_settings(hwnd);
            let _ = KillTimer(Some(hwnd), TIMER_PROGRESS);
            MAIN_STATE.with(|cell| {
                if let Some(state) = cell.borrow_mut().take() {
                    state.bridge.shutdown();
                    if !state.image_list.is_invalid() {
                        let _ = ImageList_Destroy(Some(state.image_list));
                    }
                    for font in [
                        state.font_body,
                        state.font_small,
                        state.font_semibold,
                        state.font_title,
                    ] {
                        delete_font_if_valid(font);
                    }
                    let _ = DeleteObject(HGDIOBJ(state.brush_bg.0));
                    let _ = DeleteObject(HGDIOBJ(state.brush_input.0));
                }
            });
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
