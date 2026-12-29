use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, ExtTextOutW,
    FillRect, GetDC, InvalidateRect, LineTo, MoveToEx, ReleaseDC, RoundRect, SelectObject,
    SetBkColor, SetBkMode, SetDIBitsToDevice, SetTextColor, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE,
    DT_VCENTER, DT_WORDBREAK, ETO_OPAQUE, HBRUSH, HDC, HFONT, PAINTSTRUCT, PS_SOLID, TRANSPARENT,
};
use windows::Win32::UI::Controls::{
    SetWindowTheme, DRAWITEMSTRUCT, LVM_SETBKCOLOR, LVM_SETTEXTBKCOLOR, LVM_SETTEXTCOLOR,
    ODS_DISABLED, ODS_HOTLIGHT, ODS_SELECTED,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, GetWindowLongPtrW,
    GetWindowRect, GetWindowTextLengthW, GetWindowTextW, LoadCursorW, RegisterClassW,
    SendMessageW, SetWindowLongPtrW, CS_DROPSHADOW, GWLP_USERDATA, IDC_ARROW, SW_SHOW, WA_INACTIVE,
    WM_ACTIVATE, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_NCDESTROY, WM_PAINT,
    WNDCLASSW, WS_EX_TOOLWINDOW, WS_POPUP,
};

const WM_MOUSELEAVE: u32 = 0x02A3;
const HDM_GETITEMCOUNT: u32 = 0x1200;
const HDM_GETITEMRECT: u32 = 0x1207;

// Fluent Dark palette (COLORREF = 0x00BBGGRR)
pub const COLOR_BG: COLORREF = COLORREF(0x001A1614); // #14161A
pub const COLOR_CARD: COLORREF = COLORREF(0x00241E1B); // #1B1E24
pub const COLOR_INPUT: COLORREF = COLORREF(0x002E2622); // #22262E
pub const COLOR_BORDER: COLORREF = COLORREF(0x003D332E); // #2E333D
pub const COLOR_BORDER_SUB: COLORREF = COLORREF(0x00473C36); // #363C47
pub const COLOR_BORDER_HOVER: COLORREF = COLORREF(0x0064564E); // #4E5664
pub const COLOR_BTN_DEFAULT: COLORREF = COLORREF(0x00362E29); // #292E36
pub const COLOR_BTN_HOVER: COLORREF = COLORREF(0x00463C35); // #353C46
pub const COLOR_PRIMARY: COLORREF = COLORREF(0x00F58925); // #2589F5
pub const COLOR_PRIMARY_HOVER: COLORREF = COLORREF(0x00FF993B); // #3B99FF
pub const COLOR_CYAN: COLORREF = COLORREF(0x00F8BD38); // #38BDF8
pub const COLOR_TEXT: COLORREF = COLORREF(0x00F5F2F0); // #F0F2F5
pub const COLOR_TEXT_MUTED: COLORREF = COLORREF(0x00A8998F); // #8F99A8
pub const COLOR_TEXT_DISABLED: COLORREF = COLORREF(0x006B615A); // #5A616B
pub const COLOR_DANGER: COLORREF = COLORREF(0x004E3EE0); // #E03E4E
pub const COLOR_DANGER_HOVER: COLORREF = COLORREF(0x006252F0); // #F05262
pub const COLOR_WARN: COLORREF = COLORREF(0x003BB5F5); // #F5B53B
pub const COLOR_SUCCESS: COLORREF = COLORREF(0x0078C846); // #46C878
pub const COLOR_ROW_ALT: COLORREF = COLORREF(0x0029221E); // #1E2229
pub const COLOR_ROW_SELECTED: COLORREF = COLORREF(0x005F3A1E); // #1E3A5F
pub const COLOR_ROW_SELECTED_UNFOCUSED: COLORREF = COLORREF(0x00452D1B); // #1B2D45
pub const COLOR_HEADER_BG: COLORREF = COLORREF(0x002D2622); // #22262D
pub const COLOR_HEADER_BORDER: COLORREF = COLORREF(0x00453B35); // #353B45

// Row highlight tints (0x00BBGGRR)
const COLOR_TINT_VERIFIED: COLORREF = COLORREF(0x00222A17); // #172A22
const COLOR_TINT_VERIFIED_ALT: COLORREF = COLORREF(0x00262F1A); // #1A2F26
const COLOR_ACCENT_VERIFIED: COLORREF = COLORREF(0x008AC94A); // #4AC98A

const COLOR_TINT_UNVERIFIED: COLORREF = COLORREF(0x0033241A); // #1A2433
const COLOR_TINT_UNVERIFIED_ALT: COLORREF = COLORREF(0x0038281D); // #1D2838
const COLOR_ACCENT_UNVERIFIED: COLORREF = COLORREF(0x00F6A25B); // #5BA2F6

const COLOR_TINT_STORE: COLORREF = COLORREF(0x00321B23); // #231B32
const COLOR_TINT_STORE_ALT: COLORREF = COLORREF(0x00381E27); // #271E38
const COLOR_ACCENT_STORE: COLORREF = COLORREF(0x00FA8BA7); // #A78BFA

const COLOR_TINT_UNREG: COLORREF = COLORREF(0x001D252D); // #2D251D
const COLOR_TINT_UNREG_ALT: COLORREF = COLORREF(0x00202932); // #322920
const COLOR_ACCENT_UNREG: COLORREF = COLORREF(0x004BB2F0); // #F0B24B

const COLOR_TINT_MISSING: COLORREF = COLORREF(0x00221D2E); // #2E1D22
const COLOR_TINT_MISSING_ALT: COLORREF = COLORREF(0x00262034); // #342026
const COLOR_ACCENT_MISSING: COLORREF = COLORREF(0x007171F8); // #F87171

pub fn row_highlight_colors(
    cert_status: &str,
    is_store_app: bool,
    is_registered: bool,
    uninstall_possible: bool,
    odd: bool,
) -> (COLORREF, Option<COLORREF>) {
    if !uninstall_possible {
        return (
            if odd { COLOR_TINT_MISSING_ALT } else { COLOR_TINT_MISSING },
            Some(COLOR_ACCENT_MISSING),
        );
    }
    if is_store_app {
        return (
            if odd { COLOR_TINT_STORE_ALT } else { COLOR_TINT_STORE },
            Some(COLOR_ACCENT_STORE),
        );
    }
    match cert_status {
        "verified" => (
            if odd { COLOR_TINT_VERIFIED_ALT } else { COLOR_TINT_VERIFIED },
            Some(COLOR_ACCENT_VERIFIED),
        ),
        "unverified" => (
            if odd { COLOR_TINT_UNVERIFIED_ALT } else { COLOR_TINT_UNVERIFIED },
            Some(COLOR_ACCENT_UNVERIFIED),
        ),
        _ if !is_registered => (
            if odd { COLOR_TINT_UNREG_ALT } else { COLOR_TINT_UNREG },
            Some(COLOR_ACCENT_UNREG),
        ),
        _ => (if odd { COLOR_ROW_ALT } else { COLOR_CARD }, None),
    }
}

pub unsafe fn draw_row_accent_bar(hdc: HDC, row_rect: RECT, accent: COLORREF, dpi: u32) {
    let bar_w = ((3 * dpi as i32) / 96).max(2);
    let pad_y = ((2 * dpi as i32) / 96).max(1);
    if row_rect.bottom - row_rect.top <= pad_y * 2 {
        return;
    }
    let bar = RECT {
        left: row_rect.left,
        top: row_rect.top + pad_y,
        right: (row_rect.left + bar_w).min(row_rect.right),
        bottom: row_rect.bottom - pad_y,
    };
    SetBkColor(hdc, accent);
    let _ = ExtTextOutW(hdc, 0, 0, ETO_OPAQUE, Some(&bar), windows::core::PCWSTR::null(), 0, None);
}

struct LegendPopupData {
    owner: HWND,
    toggle_cmd_id: usize,
    highlight_enabled: bool,
    toggle_rect: RECT,
    font_semibold: HFONT,
    font_small: HFONT,
    dpi: u32,
}

static LEGEND_CLASS_ONCE: std::sync::Once = std::sync::Once::new();
static mut ACTIVE_LEGEND_POPUP: isize = 0;
static mut LAST_LEGEND_CLOSED_AT: Option<std::time::Instant> = None;

unsafe extern "system" fn legend_popup_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ACTIVATE if (wparam.0 & 0xFFFF) as u32 == WA_INACTIVE => {
            LAST_LEGEND_CLOSED_AT = Some(std::time::Instant::now());
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut LegendPopupData;
            if !ptr.is_null() {
                let data = &mut *ptr;
                let x = (lparam.0 & 0xFFFF) as i16 as i32;
                let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                let tr = data.toggle_rect;
                if x >= tr.left && x <= tr.right && y >= tr.top && y <= tr.bottom {
                    data.highlight_enabled = !data.highlight_enabled;
                    SendMessageW(
                        data.owner,
                        windows::Win32::UI::WindowsAndMessaging::WM_COMMAND,
                        Some(WPARAM(data.toggle_cmd_id)),
                        None,
                    );
                    let _ = InvalidateRect(Some(hwnd), None, false);
                    return LRESULT(0);
                }
            }
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);

            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut LegendPopupData;
            if !ptr.is_null() {
                let data = &mut *ptr;
                let dpi = data.dpi;
                let pad = (14 * dpi as i32) / 96;
                let row_h = (30 * dpi as i32) / 96;
                let gap = (6 * dpi as i32) / 96;
                let title_h = (24 * dpi as i32) / 96;

                draw_rounded_card(hdc, rc, COLOR_CARD, COLOR_BORDER_HOVER, (8 * dpi as i32) / 96);

                let old_font = SelectObject(hdc, data.font_semibold.into());
                SetBkMode(hdc, TRANSPARENT);
                SetTextColor(hdc, COLOR_TEXT);
                let mut title_rc = RECT {
                    left: rc.left + pad,
                    top: rc.top + (10 * dpi as i32) / 96,
                    right: rc.right - pad,
                    bottom: rc.top + (10 * dpi as i32) / 96 + title_h,
                };
                let mut title_w: Vec<u16> = "Color Legend".encode_utf16().collect();
                DrawTextW(hdc, &mut title_w, &mut title_rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

                let rows = [
                    (COLOR_TINT_VERIFIED, COLOR_ACCENT_VERIFIED, "Verified certificate", "Valid signature"),
                    (COLOR_TINT_UNVERIFIED, COLOR_ACCENT_UNVERIFIED, "Unverified certificate", "Not verified"),
                    (COLOR_TINT_STORE, COLOR_ACCENT_STORE, "Windows Store App", "UWP / MSIX"),
                    (COLOR_TINT_UNREG, COLOR_ACCENT_UNREG, "Unregistered", "Portable / Steam"),
                    (COLOR_TINT_MISSING, COLOR_ACCENT_MISSING, "Missing uninstaller", "Cannot uninstall"),
                ];

                let mut y = title_rc.bottom + (6 * dpi as i32) / 96;
                for (bg, accent, name, desc) in rows {
                    let row_rc = RECT {
                        left: rc.left + pad,
                        top: y,
                        right: rc.right - pad,
                        bottom: y + row_h,
                    };
                    draw_rounded_card(hdc, row_rc, bg, bg, (4 * dpi as i32) / 96);
                    draw_row_accent_bar(hdc, row_rc, accent, dpi);

                    SelectObject(hdc, data.font_semibold.into());
                    SetTextColor(hdc, COLOR_TEXT);
                    let mut name_rc = RECT {
                        left: row_rc.left + (10 * dpi as i32) / 96,
                        top: row_rc.top,
                        right: row_rc.right - (10 * dpi as i32) / 96,
                        bottom: row_rc.bottom,
                    };
                    let mut name_w: Vec<u16> = name.encode_utf16().collect();
                    DrawTextW(hdc, &mut name_w, &mut name_rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

                    SelectObject(hdc, data.font_small.into());
                    SetTextColor(hdc, COLOR_TEXT_MUTED);
                    let mut desc_w: Vec<u16> = desc.encode_utf16().collect();
                    DrawTextW(hdc, &mut desc_w, &mut name_rc, DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

                    y += row_h + gap;
                }

                y += (4 * dpi as i32) / 96;
                let toggle_h = (32 * dpi as i32) / 96;
                let toggle_rc = RECT {
                    left: rc.left + pad,
                    top: y,
                    right: rc.right - pad,
                    bottom: y + toggle_h,
                };
                data.toggle_rect = toggle_rc;
                let (t_fill, t_border, t_label) = if data.highlight_enabled {
                    (COLOR_INPUT, COLOR_PRIMARY, "[✓]  Highlight rows in list")
                } else {
                    (COLOR_BG, COLOR_BORDER_SUB, "[  ]  Highlight rows in list")
                };
                draw_rounded_card(hdc, toggle_rc, t_fill, t_border, (6 * dpi as i32) / 96);
                SelectObject(hdc, data.font_semibold.into());
                SetTextColor(hdc, COLOR_TEXT);
                let mut t_rc = toggle_rc;
                let mut t_w: Vec<u16> = t_label.encode_utf16().collect();
                DrawTextW(hdc, &mut t_w, &mut t_rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);

                SelectObject(hdc, old_font);
            }

            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_NCDESTROY => {
            if ACTIVE_LEGEND_POPUP == hwnd.0 as isize {
                ACTIVE_LEGEND_POPUP = 0;
            }
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut LegendPopupData;
            if !ptr.is_null() {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Box::from_raw(ptr));
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub unsafe fn show_color_legend_popup(
    owner: HWND,
    anchor_btn: HWND,
    font_semibold: HFONT,
    font_small: HFONT,
    dpi: u32,
    highlight_enabled: bool,
    toggle_cmd_id: usize,
) {
    if ACTIVE_LEGEND_POPUP != 0 {
        let existing = HWND(ACTIVE_LEGEND_POPUP as *mut _);
        ACTIVE_LEGEND_POPUP = 0;
        let _ = DestroyWindow(existing);
        return;
    }
    if let Some(closed_at) = LAST_LEGEND_CLOSED_AT {
        LAST_LEGEND_CLOSED_AT = None;
        if closed_at.elapsed().as_millis() < 220 {
            return;
        }
    }

    let hinstance = windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap();
    LEGEND_CLASS_ONCE.call_once(|| {
        let wc = WNDCLASSW {
            style: CS_DROPSHADOW,
            lpfnWndProc: Some(legend_popup_proc),
            hInstance: hinstance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: w!("PerdangaLegendPopup"),
            ..Default::default()
        };
        RegisterClassW(&wc);
    });

    let popup_w = (330 * dpi as i32) / 96;
    let popup_h = (266 * dpi as i32) / 96;
    let mut btn_rc = RECT::default();
    let _ = GetWindowRect(anchor_btn, &mut btn_rc);

    let x = (btn_rc.right - popup_w).max(8);
    let y = (btn_rc.top - popup_h - (6 * dpi as i32) / 96).max(8);

    let data = Box::into_raw(Box::new(LegendPopupData {
        owner,
        toggle_cmd_id,
        highlight_enabled,
        toggle_rect: RECT::default(),
        font_semibold,
        font_small,
        dpi,
    }));

    if let Ok(popup) = CreateWindowExW(
        WS_EX_TOOLWINDOW,
        w!("PerdangaLegendPopup"),
        w!(""),
        WS_POPUP,
        x,
        y,
        popup_w,
        popup_h,
        Some(owner),
        None,
        Some(hinstance.into()),
        None,
    ) {
        SetWindowLongPtrW(popup, GWLP_USERDATA, data as isize);
        ACTIVE_LEGEND_POPUP = popup.0 as isize;
        let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindow(popup, SW_SHOW);
        let _ = InvalidateRect(Some(popup), None, true);
    } else {
        drop(Box::from_raw(data));
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonStyle {
    NavTab { active: bool },
    Action,
    Subtle,
    Toggle { checked: bool },
    Primary,
    Danger,
}

static mut HOVERED_BUTTON: isize = 0;

pub fn is_button_hovered(hwnd: HWND) -> bool {
    unsafe { HOVERED_BUTTON == hwnd.0 as isize }
}

pub unsafe fn install_button_hover_subclass(hwnd: HWND) {
    let _ = SetWindowSubclass(hwnd, Some(button_hover_subclass_proc), 2, 0);
}

pub unsafe fn install_header_dark_subclass(hwnd_header: HWND) {
    if !hwnd_header.0.is_null() {
        let _ = SetWindowSubclass(hwnd_header, Some(header_dark_subclass_proc), 3, 0);
    }
}

unsafe extern "system" fn header_dark_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _uid: usize,
    _ref_data: usize,
) -> LRESULT {
    if msg == WM_ERASEBKGND {
        let hdc = HDC(wparam.0 as *mut _);
        let mut rect = RECT::default();
        if GetClientRect(hwnd, &mut rect).is_ok() {
            fill_header_strip(hdc, rect);
            return LRESULT(1);
        }
    }
    if msg == WM_PAINT {
        let res = DefSubclassProc(hwnd, msg, wparam, lparam);
        let mut client = RECT::default();
        if GetClientRect(hwnd, &mut client).is_ok() {
            let count = SendMessageW(hwnd, HDM_GETITEMCOUNT, None, None).0 as i32;
            let mut max_right = 0i32;
            for i in 0..count {
                let mut item_rc = RECT::default();
                let ok = SendMessageW(
                    hwnd,
                    HDM_GETITEMRECT,
                    Some(WPARAM(i as usize)),
                    Some(LPARAM(&mut item_rc as *mut _ as isize)),
                )
                .0;
                if ok != 0 && item_rc.right > max_right {
                    max_right = item_rc.right;
                }
            }
            if max_right < client.right {
                let hdc = GetDC(Some(hwnd));
                if !hdc.is_invalid() {
                    let tail = RECT {
                        left: max_right,
                        top: client.top,
                        right: client.right,
                        bottom: client.bottom,
                    };
                    fill_header_strip(hdc, tail);
                    ReleaseDC(Some(hwnd), hdc);
                }
            }
        }
        return res;
    }
    DefSubclassProc(hwnd, msg, wparam, lparam)
}

unsafe fn fill_header_strip(hdc: HDC, rect: RECT) {
    let brush = CreateSolidBrush(COLOR_HEADER_BG);
    FillRect(hdc, &rect, brush);
    let _ = DeleteObject(brush.into());

    let pen = CreatePen(PS_SOLID, 1, COLOR_HEADER_BORDER);
    let old_pen = SelectObject(hdc, pen.into());
    let _ = MoveToEx(hdc, rect.left, rect.bottom - 1, None);
    let _ = LineTo(hdc, rect.right, rect.bottom - 1);
    SelectObject(hdc, old_pen);
    let _ = DeleteObject(pen.into());
}

pub unsafe fn draw_indeterminate_progress(hdc: HDC, rect: RECT, phase: i32, _dpi: u32) {
    let w = rect.right - rect.left;
    let h = rect.bottom - rect.top;
    if w <= 24 || h <= 0 {
        return;
    }

    let radius = h.max(2);
    draw_rounded_card(hdc, rect, COLOR_BORDER, COLOR_BORDER, radius);

    let bar_w = ((w as f32) * 0.32).round() as i32;
    let bar_w = bar_w.clamp(28, (w - 8).max(28));
    let travel = (w - bar_w).max(1) as f32;

    let t = (phase as f32 * 0.085).sin() * 0.5 + 0.5;
    let pos = (t * travel).round() as i32;
    let fill_rect = RECT {
        left: rect.left + pos,
        top: rect.top,
        right: (rect.left + pos + bar_w).min(rect.right),
        bottom: rect.bottom,
    };
    let accent = COLOR_PRIMARY;
    draw_rounded_card(hdc, fill_rect, accent, accent, radius);
}

pub unsafe fn draw_search_icon(hdc: HDC, search_rect: RECT, dpi: u32) {
    let size = ((16.0 * (dpi as f32 / 96.0)).round() as i32).clamp(14, 48);
    let s = size as usize;
    let sf = size as f32;

    let bg_r = (COLOR_INPUT.0 & 0xFF) as f32;
    let bg_g = ((COLOR_INPUT.0 >> 8) & 0xFF) as f32;
    let bg_b = ((COLOR_INPUT.0 >> 16) & 0xFF) as f32;

    let fg_r = 156.0f32;
    let fg_g = 166.0f32;
    let fg_b = 181.0f32;

    let cx = sf * 0.41;
    let cy = sf * 0.41;
    let radius = sf * 0.27;
    let ring_half_w = (sf * 0.052).max(0.75);

    let ax = cx + radius * std::f32::consts::FRAC_1_SQRT_2;
    let ay = cy + radius * std::f32::consts::FRAC_1_SQRT_2;
    let bx = sf * 0.85;
    let by = sf * 0.85;
    let abx = bx - ax;
    let aby = by - ay;
    let ab_len2 = (abx * abx + aby * aby).max(1e-5);
    let handle_half_w = (sf * 0.058).max(0.85);

    let mut bgra = vec![0u8; s * s * 4];
    for y in 0..s {
        let py = y as f32 + 0.5;
        for x in 0..s {
            let px = x as f32 + 0.5;

            let d_ring = ((px - cx).hypot(py - cy) - radius).abs() - ring_half_w;
            let t = (((px - ax) * abx + (py - ay) * aby) / ab_len2).clamp(0.0, 1.0);
            let hx = ax + abx * t;
            let hy = ay + aby * t;
            let d_handle = (px - hx).hypot(py - hy) - handle_half_w;

            let dist = d_ring.min(d_handle);
            let alpha = (0.55 - dist).clamp(0.0, 1.0);

            let dst = (y * s + x) * 4;
            bgra[dst] = (bg_b + (fg_b - bg_b) * alpha).round().clamp(0.0, 255.0) as u8;
            bgra[dst + 1] = (bg_g + (fg_g - bg_g) * alpha).round().clamp(0.0, 255.0) as u8;
            bgra[dst + 2] = (bg_r + (fg_r - bg_r) * alpha).round().clamp(0.0, 255.0) as u8;
            bgra[dst + 3] = 255;
        }
    }

    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size,
            biHeight: -size,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };

    let left = search_rect.left + ((10.0 * (dpi as f32 / 96.0)).round() as i32);
    let top = (search_rect.top + search_rect.bottom - size) / 2;

    SetDIBitsToDevice(
        hdc,
        left,
        top,
        size as u32,
        size as u32,
        0,
        0,
        0,
        size as u32,
        bgra.as_ptr() as *const _,
        &bmi,
        DIB_RGB_COLORS,
    );
}

#[allow(clippy::too_many_arguments)]
pub unsafe fn draw_modal_summary_card(
    hdc: HDC,
    rect: RECT,
    heading: &str,
    detail: &str,
    font_title: HFONT,
    font_body: HFONT,
    dpi: u32,
    accent: COLORREF,
) {
    let pad_x = (28 * dpi as i32) / 96;
    let pad_y = (28 * dpi as i32) / 96;
    let heading_h = (30 * dpi as i32) / 96;
    let gap = (10 * dpi as i32) / 96;

    SetBkMode(hdc, TRANSPARENT);

    let mut heading_w: Vec<u16> = heading.encode_utf16().collect();
    if !heading_w.is_empty() {
        let old_font = SelectObject(hdc, font_title.into());
        SetTextColor(hdc, accent);
        let mut r = RECT {
            left: rect.left + pad_x,
            top: rect.top + pad_y,
            right: rect.right - pad_x,
            bottom: rect.top + pad_y + heading_h,
        };
        DrawTextW(hdc, &mut heading_w, &mut r, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);
        SelectObject(hdc, old_font);
    }

    let mut detail_w: Vec<u16> = detail.encode_utf16().collect();
    if !detail_w.is_empty() {
        let old_font = SelectObject(hdc, font_body.into());
        SetTextColor(hdc, COLOR_TEXT_MUTED);
        let mut r = RECT {
            left: rect.left + pad_x,
            top: rect.top + pad_y + heading_h + gap,
            right: rect.right - pad_x,
            bottom: rect.bottom - pad_y,
        };
        DrawTextW(hdc, &mut detail_w, &mut r, DT_LEFT | DT_WORDBREAK | DT_NOPREFIX);
        SelectObject(hdc, old_font);
    }
}

unsafe extern "system" fn button_hover_subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _uid: usize,
    _ref_data: usize,
) -> LRESULT {
    match msg {
        WM_MOUSEMOVE => {
            if HOVERED_BUTTON != hwnd.0 as isize {
                HOVERED_BUTTON = hwnd.0 as isize;
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut tme);
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
        }
        WM_MOUSELEAVE if HOVERED_BUTTON == hwnd.0 as isize => {
            HOVERED_BUTTON = 0;
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
        _ => {}
    }
    DefSubclassProc(hwnd, msg, wparam, lparam)
}

pub unsafe fn enable_dark_title_bar(hwnd: HWND) {
    let dark: i32 = 1;
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_USE_IMMERSIVE_DARK_MODE,
        &dark as *const _ as *const _,
        std::mem::size_of::<i32>() as u32,
    );
}

pub unsafe fn apply_dark_listview_theme(hwnd_list: HWND, hwnd_header: HWND) {
    let _ = SetWindowTheme(hwnd_list, w!("DarkMode_Explorer"), None);
    if !hwnd_header.0.is_null() {
        let _ = SetWindowTheme(hwnd_header, w!("DarkMode_ItemsView"), None);
    }
    SendMessageW(
        hwnd_list,
        LVM_SETBKCOLOR,
        None,
        Some(LPARAM(COLOR_CARD.0 as isize)),
    );
    SendMessageW(
        hwnd_list,
        LVM_SETTEXTBKCOLOR,
        None,
        Some(LPARAM(COLOR_CARD.0 as isize)),
    );
    SendMessageW(
        hwnd_list,
        LVM_SETTEXTCOLOR,
        None,
        Some(LPARAM(COLOR_TEXT.0 as isize)),
    );
}

pub unsafe fn draw_rounded_card(
    hdc: HDC,
    rect: RECT,
    fill: COLORREF,
    border: COLORREF,
    radius: i32,
) {
    let brush = CreateSolidBrush(fill);
    let pen = CreatePen(PS_SOLID, 1, border);
    let old_brush = SelectObject(hdc, brush.into());
    let old_pen = SelectObject(hdc, pen.into());
    let _ = RoundRect(
        hdc,
        rect.left,
        rect.top,
        rect.right,
        rect.bottom,
        radius,
        radius,
    );
    SelectObject(hdc, old_brush);
    SelectObject(hdc, old_pen);
    let _ = DeleteObject(brush.into());
    let _ = DeleteObject(pen.into());
}

pub unsafe fn draw_header_cell(
    hdc: HDC,
    rect: RECT,
    title: &str,
    font: HFONT,
    align_right: bool,
    is_sorted: bool,
    dpi: u32,
) {
    let bg_brush = CreateSolidBrush(COLOR_HEADER_BG);
    FillRect(hdc, &rect, bg_brush);
    let _ = DeleteObject(bg_brush.into());

    let pen = CreatePen(PS_SOLID, 1, COLOR_HEADER_BORDER);
    let old_pen = SelectObject(hdc, pen.into());
    let _ = MoveToEx(hdc, rect.left, rect.bottom - 1, None);
    let _ = LineTo(hdc, rect.right, rect.bottom - 1);
    let div_x = (rect.right - 2).max(rect.left);
    let _ = MoveToEx(hdc, div_x, rect.top, None);
    let _ = LineTo(hdc, div_x, rect.bottom - 1);
    SelectObject(hdc, old_pen);
    let _ = DeleteObject(pen.into());

    let mut wide: Vec<u16> = title.encode_utf16().collect();
    if !wide.is_empty() {
        let old_font = SelectObject(hdc, font.into());
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, if is_sorted { COLOR_CYAN } else { COLOR_TEXT });
        let pad_x = (10 * dpi as i32) / 96;
        let mut text_rect = rect;
        text_rect.left += pad_x;
        text_rect.right -= pad_x;
        let align = if align_right { DT_RIGHT } else { DT_LEFT };
        DrawTextW(
            hdc,
            &mut wide,
            &mut text_rect,
            align | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
        SelectObject(hdc, old_font);
    }
}

pub unsafe fn draw_button(
    dis: &DRAWITEMSTRUCT,
    style: ButtonStyle,
    font: HFONT,
    dpi: u32,
    parent_bg: COLORREF,
) {
    let hdc = dis.hDC;
    let rect = dis.rcItem;

    let bg_brush = CreateSolidBrush(parent_bg);
    FillRect(hdc, &rect, HBRUSH(bg_brush.0));
    let _ = DeleteObject(bg_brush.into());

    let disabled = (dis.itemState.0 & ODS_DISABLED.0) != 0;
    let pressed = (dis.itemState.0 & ODS_SELECTED.0) != 0;
    let hot = !disabled && (is_button_hovered(dis.hwndItem) || (dis.itemState.0 & ODS_HOTLIGHT.0) != 0);

    let r_tab = (8 * dpi as i32) / 96;
    let r_btn = (7 * dpi as i32) / 96;

    let (fill, border, text_color, radius, accent_bar) = match style {
        ButtonStyle::NavTab { active } => {
            let fill = if active {
                COLOR_BTN_DEFAULT
            } else if hot {
                COLOR_INPUT
            } else {
                COLOR_BG
            };
            let border = if active {
                COLOR_BORDER_HOVER
            } else if hot {
                COLOR_BORDER_SUB
            } else {
                COLOR_BG
            };
            let text = if active || hot {
                COLOR_TEXT
            } else {
                COLOR_TEXT_MUTED
            };
            (fill, border, text, r_tab, active)
        }
        ButtonStyle::Action => {
            let fill = if disabled {
                COLOR_INPUT
            } else if pressed || hot {
                COLOR_BTN_HOVER
            } else {
                COLOR_BTN_DEFAULT
            };
            let border = if disabled {
                COLOR_BORDER
            } else if hot {
                COLOR_BORDER_HOVER
            } else {
                COLOR_BORDER_SUB
            };
            let text = if disabled { COLOR_TEXT_DISABLED } else { COLOR_TEXT };
            (fill, border, text, r_btn, false)
        }
        ButtonStyle::Subtle => {
            let fill = if disabled {
                parent_bg
            } else if pressed || hot {
                COLOR_BTN_HOVER
            } else {
                parent_bg
            };
            let border = if hot && !disabled { COLOR_BORDER_SUB } else { fill };
            let text = if disabled {
                COLOR_TEXT_DISABLED
            } else if hot {
                COLOR_TEXT
            } else {
                COLOR_TEXT_MUTED
            };
            (fill, border, text, r_btn, false)
        }
        ButtonStyle::Toggle { checked } => {
            let fill = if disabled {
                COLOR_INPUT
            } else if checked {
                COLOR_ROW_SELECTED
            } else if hot {
                COLOR_BTN_HOVER
            } else {
                COLOR_INPUT
            };
            let border = if checked && !disabled {
                COLOR_PRIMARY
            } else if hot && !disabled {
                COLOR_BORDER_HOVER
            } else {
                COLOR_BORDER_SUB
            };
            let text = if disabled {
                COLOR_TEXT_DISABLED
            } else if checked {
                COLOR_CYAN
            } else {
                COLOR_TEXT_MUTED
            };
            (fill, border, text, r_btn, false)
        }
        ButtonStyle::Primary => {
            let fill = if disabled {
                COLOR_INPUT
            } else if pressed || hot {
                COLOR_PRIMARY_HOVER
            } else {
                COLOR_PRIMARY
            };
            let border = if disabled { COLOR_BORDER } else { fill };
            let text = if disabled { COLOR_TEXT_DISABLED } else { COLOR_TEXT };
            (fill, border, text, r_btn, false)
        }
        ButtonStyle::Danger => {
            let fill = if disabled {
                COLOR_INPUT
            } else if pressed || hot {
                COLOR_DANGER_HOVER
            } else {
                COLOR_DANGER
            };
            let border = if disabled { COLOR_BORDER } else { fill };
            let text = if disabled { COLOR_TEXT_DISABLED } else { COLOR_TEXT };
            (fill, border, text, r_btn, false)
        }
    };

    draw_rounded_card(hdc, rect, fill, border, radius);

    if accent_bar {
        let bar_h = ((2 * dpi as i32) / 96).max(2);
        let inset = (14 * dpi as i32) / 96;
        let bar_rect = RECT {
            left: rect.left + inset,
            top: rect.bottom - bar_h - 1,
            right: rect.right - inset,
            bottom: rect.bottom - 1,
        };
        if bar_rect.right > bar_rect.left {
            let accent_brush = CreateSolidBrush(COLOR_PRIMARY);
            FillRect(hdc, &bar_rect, accent_brush);
            let _ = DeleteObject(accent_brush.into());
        }
    }

    let len = GetWindowTextLengthW(dis.hwndItem);
    if len > 0 {
        let mut buf = vec![0u16; (len + 1) as usize];
        let copied = GetWindowTextW(dis.hwndItem, &mut buf);
        let old_font = SelectObject(hdc, font.into());
        SetBkMode(hdc, TRANSPARENT);
        SetTextColor(hdc, text_color);
        let pad_x = (8 * dpi as i32) / 96;
        let mut text_rect = rect;
        text_rect.left += pad_x;
        text_rect.right -= pad_x;
        DrawTextW(
            hdc,
            &mut buf[..copied as usize],
            &mut text_rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
        SelectObject(hdc, old_font);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row_highlight_priority_and_defaults() {
        let (_, missing) = row_highlight_colors("verified", true, true, false, false);
        assert_eq!(missing, Some(COLOR_ACCENT_MISSING));

        let (_, store) = row_highlight_colors("verified", true, true, true, false);
        assert_eq!(store, Some(COLOR_ACCENT_STORE));

        let (_, verified) = row_highlight_colors("verified", false, true, true, false);
        assert_eq!(verified, Some(COLOR_ACCENT_VERIFIED));

        let (_, unverified) = row_highlight_colors("unverified", false, true, true, true);
        assert_eq!(unverified, Some(COLOR_ACCENT_UNVERIFIED));

        let (_, unreg) = row_highlight_colors("none", false, false, true, false);
        assert_eq!(unreg, Some(COLOR_ACCENT_UNREG));

        let (bg, none) = row_highlight_colors("none", false, true, true, false);
        assert_eq!(bg, COLOR_CARD);
        assert_eq!(none, None);
    }
}
