use crate::listview::fit_main_columns;
use crate::state::{
    get_window_text_string, scale, ModalPhase, ModalState, LVM_SETCOLUMNWIDTH, MAIN_STATE,
};
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::InvalidateRect;
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, SendMessageW, SetWindowPos, ShowWindow, SWP_NOCOPYBITS, SWP_NOZORDER, SW_HIDE,
    SW_SHOW,
};

pub unsafe fn layout_main_window(hwnd: HWND) {
    let mut rect = RECT::default();
    if GetClientRect(hwnd, &mut rect).is_err() {
        return;
    }

    let handles = MAIN_STATE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let state = guard.as_mut()?;
        let dpi = state.dpi;
        let width = (rect.right - rect.left).max(scale(680, dpi));
        let height = (rect.bottom - rect.top).max(scale(460, dpi));
        let pad = scale(18, dpi);

        let top_y = scale(14, dpi);
        let tab_h = scale(34, dpi);
        let search_h = scale(34, dpi);

        let tab_gap = scale(8, dpi);
        let w_apps = scale(110, dpi);
        let w_win = scale(126, dpi);
        let w_drv = scale(112, dpi);
        let w_comp = scale(142, dpi);
        let w_all = scale(94, dpi);
        let tabs_total_w = w_apps + w_win + w_drv + w_comp + w_all + tab_gap * 4;

        let search_w = (width - pad * 2 - tabs_total_w - scale(16, dpi))
            .clamp(scale(180, dpi), scale(320, dpi));
        let search_x = width - pad - search_w;

        let tab_y = top_y;
        let card_y = top_y + tab_h + scale(12, dpi);
        let footer_h = scale(56, dpi);
        let card_h = (height - card_y - footer_h - scale(8, dpi)).max(scale(160, dpi));
        let footer_y = height - footer_h + scale(6, dpi);

        let btn_w_uninstall = scale(136, dpi);
        let btn_w_refresh = scale(104, dpi);
        let btn_w_legend = scale(76, dpi);
        let gap = scale(10, dpi);
        let right_controls_w = btn_w_uninstall + btn_w_refresh + btn_w_legend + gap * 2;
        let status_w = (width - pad * 2 - right_controls_w - scale(16, dpi)).max(scale(160, dpi));

        state.search_rect = RECT {
            left: search_x,
            top: top_y,
            right: width - pad,
            bottom: top_y + search_h,
        };
        state.card_rect = RECT {
            left: pad,
            top: card_y,
            right: width - pad,
            bottom: card_y + card_h,
        };
        let prog_w = scale(180, dpi).min(status_w);
        let prog_h = scale(3, dpi).max(2);
        state.progress_rect = RECT {
            left: pad,
            top: footer_y + scale(26, dpi),
            right: pad + prog_w,
            bottom: footer_y + scale(26, dpi) + prog_h,
        };

        Some((
            dpi,
            width,
            pad,
            top_y,
            search_x,
            search_w,
            search_h,
            tab_y,
            tab_h,
            tab_gap,
            w_apps,
            w_win,
            w_drv,
            w_comp,
            w_all,
            card_y,
            card_h,
            footer_y,
            status_w,
            btn_w_legend,
            btn_w_refresh,
            btn_w_uninstall,
            gap,
            state.hwnd_tab_apps,
            state.hwnd_tab_windows,
            state.hwnd_tab_drivers,
            state.hwnd_tab_components,
            state.hwnd_tab_all,
            state.hwnd_search,
            state.hwnd_search_clear,
            state.hwnd_list,
            state.hwnd_status,
            state.hwnd_legend,
            state.hwnd_refresh,
            state.hwnd_uninstall,
        ))
    });

    if let Some((
        dpi,
        width,
        pad,
        top_y,
        search_x,
        search_w,
        search_h,
        tab_y,
        tab_h,
        tab_gap,
        w_apps,
        w_win,
        w_drv,
        w_comp,
        w_all,
        card_y,
        card_h,
        footer_y,
        status_w,
        btn_w_legend,
        btn_w_refresh,
        btn_w_uninstall,
        gap,
        hwnd_tab_apps,
        hwnd_tab_windows,
        hwnd_tab_drivers,
        hwnd_tab_components,
        hwnd_tab_all,
        hwnd_search,
        hwnd_search_clear,
        hwnd_list,
        hwnd_status,
        hwnd_legend,
        hwnd_refresh,
        hwnd_uninstall,
    )) = handles
    {
        let clear_w = scale(26, dpi);
        let clear_pad = scale(4, dpi);
        let icon_left_pad = scale(32, dpi);
        let has_query = !get_window_text_string(hwnd_search).is_empty();
        let edit_w = search_w - icon_left_pad - scale(10, dpi) - if has_query { clear_w + clear_pad } else { 0 };
        let _ = SetWindowPos(
            hwnd_search,
            None,
            search_x + icon_left_pad,
            top_y + scale(7, dpi),
            edit_w.max(scale(60, dpi)),
            scale(20, dpi),
            SWP_NOZORDER,
        );
        let _ = SetWindowPos(
            hwnd_search_clear,
            None,
            search_x + search_w - clear_w - clear_pad,
            top_y + clear_pad,
            clear_w,
            search_h - clear_pad * 2,
            SWP_NOZORDER,
        );
        let _ = ShowWindow(hwnd_search_clear, if has_query { SW_SHOW } else { SW_HIDE });

        let mut tx = pad;
        let _ = SetWindowPos(hwnd_tab_apps, None, tx, tab_y, w_apps, tab_h, SWP_NOZORDER);
        tx += w_apps + tab_gap;
        let _ = SetWindowPos(hwnd_tab_windows, None, tx, tab_y, w_win, tab_h, SWP_NOZORDER);
        tx += w_win + tab_gap;
        let _ = SetWindowPos(hwnd_tab_drivers, None, tx, tab_y, w_drv, tab_h, SWP_NOZORDER);
        tx += w_drv + tab_gap;
        let _ = SetWindowPos(hwnd_tab_components, None, tx, tab_y, w_comp, tab_h, SWP_NOZORDER);
        tx += w_comp + tab_gap;
        let _ = SetWindowPos(hwnd_tab_all, None, tx, tab_y, w_all, tab_h, SWP_NOZORDER);

        let inset = scale(6, dpi);
        let _ = SetWindowPos(
            hwnd_list,
            None,
            pad + inset,
            card_y + inset,
            (width - pad * 2 - inset * 2).max(scale(100, dpi)),
            (card_h - inset * 2).max(scale(100, dpi)),
            SWP_NOZORDER,
        );
        fit_main_columns(hwnd_list, dpi);

        let _ = SetWindowPos(
            hwnd_status,
            None,
            pad,
            footer_y + scale(2, dpi),
            status_w,
            scale(20, dpi),
            SWP_NOZORDER,
        );

        let btn_h = scale(34, dpi);
        let btn_y = footer_y + scale(2, dpi);
        let x_uninstall = width - pad - btn_w_uninstall;
        let x_refresh = x_uninstall - gap - btn_w_refresh;
        let x_legend = x_refresh - gap - btn_w_legend;

        let _ = SetWindowPos(hwnd_legend, None, x_legend, btn_y, btn_w_legend, btn_h, SWP_NOZORDER | SWP_NOCOPYBITS);
        let _ = SetWindowPos(hwnd_refresh, None, x_refresh, btn_y, btn_w_refresh, btn_h, SWP_NOZORDER | SWP_NOCOPYBITS);
        let _ = SetWindowPos(hwnd_uninstall, None, x_uninstall, btn_y, btn_w_uninstall, btn_h, SWP_NOZORDER | SWP_NOCOPYBITS);
        let _ = InvalidateRect(Some(hwnd_status), None, true);
        let _ = InvalidateRect(Some(hwnd_legend), None, false);
        let _ = InvalidateRect(Some(hwnd_refresh), None, false);
        let _ = InvalidateRect(Some(hwnd_uninstall), None, false);

        let _ = InvalidateRect(Some(hwnd), None, true);
    }
}

pub unsafe fn layout_modal_window(hwnd: HWND, state: &mut ModalState) {
    let mut mr = RECT::default();
    if GetClientRect(hwnd, &mut mr).is_err() {
        return;
    }
    let dpi = state.dpi;
    let mw = (mr.right - mr.left).max(scale(580, dpi));
    let mh = (mr.bottom - mr.top).max(scale(380, dpi));
    let pad = scale(20, dpi);

    let title_y = scale(16, dpi);
    let title_h = scale(26, dpi);
    let status_y = title_y + title_h + scale(4, dpi);
    let status_h = scale(20, dpi);
    let prog_y = status_y + status_h + scale(6, dpi);
    let prog_h = scale(3, dpi).max(2);

    let show_tabs = matches!(state.phase, ModalPhase::ShowingLeftovers | ModalPhase::Deleting);
    let tabs_y = prog_y + prog_h + scale(8, dpi);
    let tabs_h = scale(32, dpi);

    let card_top = if show_tabs {
        tabs_y + tabs_h + scale(10, dpi)
    } else {
        prog_y + prog_h + scale(10, dpi)
    };
    let footer_h = scale(56, dpi);
    let path_bar_h = if show_tabs { scale(30, dpi) } else { 0 };
    let path_bar_gap = if show_tabs { scale(8, dpi) } else { 0 };
    let card_bottom = (mh - footer_h - path_bar_h - path_bar_gap - scale(6, dpi)).max(card_top + scale(120, dpi));

    let modal_prog_w = scale(200, dpi).min((mw - pad * 2).max(120));
    state.progress_rect = RECT {
        left: pad,
        top: prog_y,
        right: pad + modal_prog_w,
        bottom: prog_y + prog_h,
    };
    state.card_rect = RECT {
        left: pad,
        top: card_top,
        right: mw - pad,
        bottom: card_bottom,
    };
    let path_top = card_bottom + scale(8, dpi);
    state.path_rect = RECT {
        left: pad,
        top: path_top,
        right: mw - pad,
        bottom: path_top + path_bar_h,
    };

    let _ = SetWindowPos(state.hwnd_title, None, pad, title_y, mw - pad * 2, title_h, SWP_NOZORDER);
    let _ = SetWindowPos(state.hwnd_status, None, pad, status_y, mw - pad * 2, status_h, SWP_NOZORDER);

    let w_tab_files = scale(146, dpi);
    let w_tab_reg = scale(138, dpi);
    let tab_gap = scale(8, dpi);
    let _ = SetWindowPos(state.hwnd_tab_files, None, pad, tabs_y, w_tab_files, tabs_h, SWP_NOZORDER);
    let _ = SetWindowPos(
        state.hwnd_tab_registry,
        None,
        pad + w_tab_files + tab_gap,
        tabs_y,
        w_tab_reg,
        tabs_h,
        SWP_NOZORDER,
    );
    let summary_x = pad + w_tab_files + tab_gap + w_tab_reg + scale(14, dpi);
    let summary_w = (mw - pad - summary_x).max(scale(100, dpi));
    let _ = SetWindowPos(
        state.hwnd_tab_summary,
        None,
        summary_x,
        tabs_y + scale(7, dpi),
        summary_w,
        scale(20, dpi),
        SWP_NOZORDER | SWP_NOCOPYBITS,
    );
    let _ = InvalidateRect(Some(state.hwnd_tab_summary), None, true);

    let inset = scale(6, dpi);
    let list_x = state.card_rect.left + inset;
    let list_y = state.card_rect.top + inset;
    let list_w = (state.card_rect.right - state.card_rect.left - inset * 2).max(scale(100, dpi));
    let list_h = (state.card_rect.bottom - state.card_rect.top - inset * 2).max(scale(80, dpi));

    let _ = SetWindowPos(state.hwnd_list_files, None, list_x, list_y, list_w, list_h, SWP_NOZORDER);
    let _ = SetWindowPos(state.hwnd_tree_registry, None, list_x, list_y, list_w, list_h, SWP_NOZORDER);

    if show_tabs {
        let _ = SetWindowPos(
            state.hwnd_path_bar,
            None,
            state.path_rect.left + scale(10, dpi),
            state.path_rect.top + scale(6, dpi),
            (state.path_rect.right - state.path_rect.left - scale(20, dpi)).max(scale(80, dpi)),
            scale(18, dpi),
            SWP_NOZORDER | SWP_NOCOPYBITS,
        );
        let _ = InvalidateRect(Some(state.hwnd_path_bar), None, true);
    }

    if !state.custom_file_cols {
        let mut rc_files = RECT::default();
        if GetClientRect(state.hwnd_list_files, &mut rc_files).is_ok() {
            let cw = (rc_files.right - rc_files.left - scale(2, dpi)).max(scale(260, dpi));
            let mut col_size = scale(96, dpi);
            let mut col_date = scale(136, dpi);
            let min_path = scale(220, dpi);
            if cw < min_path + col_size + col_date {
                let ratio = (cw as f32 / (min_path + col_size + col_date) as f32).clamp(0.6, 1.0);
                col_size = ((col_size as f32 * ratio).round() as i32).max(scale(72, dpi));
                col_date = ((col_date as f32 * ratio).round() as i32).max(scale(98, dpi));
            }
            let col_path = (cw - col_size - col_date).max(scale(160, dpi));
            SendMessageW(state.hwnd_list_files, LVM_SETCOLUMNWIDTH, Some(WPARAM(0)), Some(LPARAM(col_path as isize)));
            SendMessageW(state.hwnd_list_files, LVM_SETCOLUMNWIDTH, Some(WPARAM(1)), Some(LPARAM(col_size as isize)));
            SendMessageW(state.hwnd_list_files, LVM_SETCOLUMNWIDTH, Some(WPARAM(2)), Some(LPARAM(col_date as isize)));
        }
    }

    let btn_y = mh - scale(48, dpi);
    let btn_h = scale(34, dpi);
    let gap = scale(10, dpi);

    let w_sel_all = scale(96, dpi);
    let w_safe = scale(108, dpi);
    let w_backup = scale(132, dpi);
    let w_restore = scale(250, dpi);
    let _ = SetWindowPos(state.hwnd_select_all, None, pad, btn_y, w_sel_all, btn_h, SWP_NOZORDER);
    let _ = SetWindowPos(state.hwnd_safe_only, None, pad + w_sel_all + gap, btn_y, w_safe, btn_h, SWP_NOZORDER);
    let _ = SetWindowPos(state.hwnd_open_backup, None, pad, btn_y, w_backup, btn_h, SWP_NOZORDER);
    let _ = SetWindowPos(state.hwnd_restore_toggle, None, pad, btn_y, w_restore, btn_h, SWP_NOZORDER | SWP_NOCOPYBITS);

    let w_skip = scale(100, dpi);
    let w_delete = scale(162, dpi);
    let w_done = scale(104, dpi);
    let w_cancel = scale(110, dpi);
    let w_start = scale(146, dpi);
    let w_scan_anyway = scale(178, dpi);

    let flags = SWP_NOZORDER | SWP_NOCOPYBITS;
    let _ = SetWindowPos(state.hwnd_skip, None, mw - pad - w_skip, btn_y, w_skip, btn_h, flags);
    let _ = SetWindowPos(
        state.hwnd_delete,
        None,
        mw - pad - w_skip - gap - w_delete,
        btn_y,
        w_delete,
        btn_h,
        flags,
    );
    let _ = SetWindowPos(state.hwnd_done, None, mw - pad - w_done, btn_y, w_done, btn_h, flags);
    let _ = SetWindowPos(state.hwnd_cancel, None, mw - pad - w_cancel, btn_y, w_cancel, btn_h, flags);
    let _ = SetWindowPos(
        state.hwnd_start,
        None,
        mw - pad - w_cancel - gap - w_start,
        btn_y,
        w_start,
        btn_h,
        flags,
    );
    let _ = SetWindowPos(
        state.hwnd_scan_anyway,
        None,
        mw - pad - w_done - gap - w_scan_anyway,
        btn_y,
        w_scan_anyway,
        btn_h,
        flags,
    );

    for ctrl in [
        state.hwnd_title,
        state.hwnd_status,
        state.hwnd_tab_summary,
        state.hwnd_restore_toggle,
        state.hwnd_start,
        state.hwnd_delete,
        state.hwnd_skip,
        state.hwnd_done,
        state.hwnd_cancel,
        state.hwnd_scan_anyway,
    ] {
        let _ = InvalidateRect(Some(ctrl), None, true);
    }

    let _ = InvalidateRect(Some(hwnd), None, true);
}
