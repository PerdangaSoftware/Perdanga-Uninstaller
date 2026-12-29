use crate::bridge::AppItem;
use crate::listview::{insert_column, listview_subclass_proc, set_subitem_text};
use crate::state::{
    create_dpi_font, create_owner_button, delete_font_if_valid, format_size, get_window_dpi,
    scale, to_wide, LVM_GETHEADER, LVM_SETCOLUMNWIDTH,
};
use crate::theme::{
    apply_dark_listview_theme, draw_button, draw_header_cell, draw_rounded_card,
    draw_row_accent_bar, enable_dark_title_bar, install_header_dark_subclass, row_highlight_colors,
    ButtonStyle, COLOR_BG, COLOR_BORDER, COLOR_BORDER_SUB, COLOR_CARD, COLOR_INPUT, COLOR_ROW_ALT,
    COLOR_ROW_SELECTED, COLOR_TEXT, COLOR_TEXT_MUTED,
};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect, InvalidateRect,
    SelectObject, SetBkColor, SetBkMode, SetTextColor, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX,
    DT_SINGLELINE, DT_VCENTER, HBRUSH, HDC, HFONT, HGDIOBJ, PAINTSTRUCT, TRANSPARENT,
};
use windows::Win32::UI::Controls::{
    CDDS_ITEMPREPAINT, CDDS_PREPAINT, CDIS_SELECTED, CDRF_DODEFAULT, CDRF_NOTIFYITEMDRAW,
    CDRF_NOTIFYSUBITEMDRAW, CDRF_SKIPDEFAULT, DRAWITEMSTRUCT, HIMAGELIST, ImageList_Create,
    ImageList_Destroy, ILC_COLOR32, LVCFMT_LEFT, LVIF_TEXT, LVITEMW, LVM_GETITEMSTATE,
    LVM_GETNEXTITEM, LVM_INSERTITEMW, LVM_SETEXTENDEDLISTVIEWSTYLE, LVM_SETIMAGELIST,
    LVN_ITEMCHANGED, LVNI_SELECTED, LVSIL_SMALL, LVIS_SELECTED, LVS_EX_DOUBLEBUFFER,
    LVS_EX_FULLROWSELECT, LVS_EX_INFOTIP, LVS_EX_LABELTIP, LVS_REPORT, LVS_SHOWSELALWAYS,
    LVS_SINGLESEL, NMCUSTOMDRAW, NMCUSTOMDRAW_DRAW_STAGE, NMHDR, NMLISTVIEW, NMLVCUSTOMDRAW,
    NM_CUSTOMDRAW,
};
use windows::Win32::UI::Shell::SetWindowSubclass;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetWindowLongPtrW,
    GetWindowRect, LoadCursorW, LoadIconW, RegisterClassW, SendMessageW, SetWindowLongPtrW,
    SetWindowPos, SetWindowTextW, ShowWindow, ES_AUTOHSCROLL, ES_READONLY, GWLP_USERDATA, HMENU,
    IDC_ARROW, MINMAXINFO, SWP_NOZORDER, SW_SHOW, WINDOW_STYLE, WM_CLOSE, WM_COMMAND,
    WM_CTLCOLOREDIT, WM_CTLCOLORSTATIC, WM_DRAWITEM, WM_ERASEBKGND, WM_GETMINMAXINFO, WM_KEYDOWN,
    WM_NCDESTROY, WM_NOTIFY, WM_PAINT, WM_SETFONT, WM_SIZE, WNDCLASSW, WS_CAPTION, WS_CHILD,
    WS_CLIPCHILDREN, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP,
    WS_THICKFRAME, WS_VISIBLE,
};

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
    status_accent: Option<COLORREF>,
    status_tint: COLORREF,
    rows: Vec<(String, String)>,
    all_text: String,
    font_title: HFONT,
    font_body: HFONT,
    font_small: HFONT,
    font_semibold: HFONT,
    brush_bg: HBRUSH,
    brush_input: HBRUSH,
    image_list: HIMAGELIST,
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
                let hdc = HDC(wparam.0 as *mut _);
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
            mmi.ptMinTrackSize.y = scale(420, dpi);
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
                    let val_col_w = (list_w - prop_col_w - scale(22, dpi)).max(scale(120, dpi));
                    let _ = SendMessageW(d.hwnd_list, LVM_SETCOLUMNWIDTH, Some(WPARAM(0)), Some(LPARAM(prop_col_w as isize)));
                    let _ = SendMessageW(d.hwnd_list, LVM_SETCOLUMNWIDTH, Some(WPARAM(1)), Some(LPARAM(val_col_w as isize)));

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
                            LRESULT((CDRF_DODEFAULT | CDRF_NOTIFYSUBITEMDRAW) as isize)
                        }
                        NMCUSTOMDRAW_DRAW_STAGE(0x0003_0001) => {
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
    let h = scale(585, dpi);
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
