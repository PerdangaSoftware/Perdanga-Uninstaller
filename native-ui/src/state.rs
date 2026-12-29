use crate::bridge::{AppItem, BridgeClient, LeftoverItem};
use crate::theme::install_button_hover_subclass;
use std::cell::RefCell;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateFontW, DeleteObject, GetDC, GetDeviceCaps, ReleaseDC, FONT_CHARSET, FONT_CLIP_PRECISION,
    FONT_OUTPUT_PRECISION, FONT_QUALITY, HBRUSH, HFONT, HGDIOBJ, LOGPIXELSY,
};
use windows::Win32::UI::Controls::{HIMAGELIST, HTREEITEM};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, GetWindowTextLengthW, GetWindowTextW, PostMessageW, SendMessageW,
    BS_OWNERDRAW, HMENU, WINDOW_STYLE, WM_APP, WM_SETFONT, WS_CHILD, WS_TABSTOP, WS_VISIBLE,
};

pub const ID_TAB_APPS: usize = 101;
pub const ID_TAB_WINDOWS: usize = 102;
pub const ID_TAB_DRIVERS: usize = 103;
pub const ID_TAB_COMPONENTS: usize = 104;
pub const ID_TAB_ALL: usize = 105;
pub const ID_SEARCH: usize = 106;
pub const ID_SEARCH_CLEAR: usize = 111;
pub const ID_LISTVIEW: usize = 107;
pub const ID_REFRESH: usize = 108;
pub const ID_UNINSTALL: usize = 109;
pub const ID_STATUS: usize = 110;
pub const ID_LEGEND: usize = 112;
pub const ID_HIGHLIGHT: usize = 113;

pub const ID_CTX_UNINSTALL: u32 = 201;
pub const ID_CTX_QUIET_UNINSTALL: u32 = 202;
pub const ID_CTX_LOCATION: u32 = 203;
pub const ID_CTX_PROPERTIES: u32 = 206;

pub const ID_MODAL_TITLE: usize = 300;
pub const ID_MODAL_STATUS: usize = 301;
pub const ID_MODAL_LIST_FILES: usize = 302;
pub const ID_MODAL_LIST_REGISTRY: usize = 311;
pub const ID_MODAL_TAB_FILES: usize = 312;
pub const ID_MODAL_TAB_REGISTRY: usize = 313;
pub const ID_MODAL_TAB_SUMMARY: usize = 314;
pub const ID_MODAL_PATH_BAR: usize = 315;
pub const ID_MODAL_DELETE: usize = 303;
pub const ID_MODAL_SKIP: usize = 304;
pub const ID_MODAL_DONE: usize = 305;
pub const ID_MODAL_SCAN_ANYWAY: usize = 306;
pub const ID_MODAL_SELECT_ALL: usize = 307;
pub const ID_MODAL_SAFE_ONLY: usize = 308;
pub const ID_MODAL_OPEN_BACKUP: usize = 309;
pub const ID_MODAL_CANCEL: usize = 310;
pub const ID_MODAL_RESTORE_TOGGLE: usize = 316;
pub const ID_MODAL_START_UNINSTALL: usize = 317;

pub const WM_APP_PROGRESS: u32 = WM_APP + 1;
pub const WM_APP_APPS_LOADED: u32 = WM_APP + 2;
pub const WM_APP_MODAL_PROGRESS: u32 = WM_APP + 3;
pub const WM_APP_UNINSTALL_DONE: u32 = WM_APP + 4;
pub const WM_APP_SCAN_DONE: u32 = WM_APP + 5;
pub const WM_APP_DELETE_DONE: u32 = WM_APP + 6;

pub const TIMER_PROGRESS: usize = 1;
pub const TIMER_MODAL_PROGRESS: usize = 2;
pub const EM_SETCUEBANNER: u32 = 0x1501;
pub const WM_SETREDRAW: u32 = 0x000B;
pub const LVM_GETHEADER: u32 = 0x101F;
pub const LVM_GETCOLUMNWIDTH: u32 = 0x101D;
pub const LVM_SETCOLUMNWIDTH: u32 = 0x101E;
pub const LVM_SETCOLUMNORDERARRAY: u32 = 0x103A;
pub const LVM_GETCOLUMNORDERARRAY: u32 = 0x103B;
pub const HDN_ENDTRACKW: u32 = 0u32.wrapping_sub(327);
pub const HDN_ENDDRAG: u32 = 0u32.wrapping_sub(311);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CategoryFilter {
    Apps,
    Windows,
    Drivers,
    Components,
    All,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LeftoverTab {
    Files,
    Registry,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ModalPhase {
    ConfirmUninstall,
    Uninstalling,
    UninstallFailed,
    Scanning,
    ShowingLeftovers,
    Deleting,
    Completed,
}

pub struct AppState {
    pub bridge: Arc<BridgeClient>,
    pub dpi: u32,
    pub hwnd_main: HWND,
    pub hwnd_tab_apps: HWND,
    pub hwnd_tab_windows: HWND,
    pub hwnd_tab_drivers: HWND,
    pub hwnd_tab_components: HWND,
    pub hwnd_tab_all: HWND,
    pub hwnd_search: HWND,
    pub hwnd_search_clear: HWND,
    pub hwnd_list: HWND,
    pub hwnd_header: HWND,
    pub hwnd_status: HWND,
    pub hwnd_legend: HWND,
    pub hwnd_refresh: HWND,
    pub hwnd_uninstall: HWND,
    pub hwnd_modal: Option<HWND>,
    pub font_body: HFONT,
    pub font_small: HFONT,
    pub font_semibold: HFONT,
    pub font_title: HFONT,
    pub brush_bg: HBRUSH,
    pub brush_input: HBRUSH,
    pub image_list: HIMAGELIST,
    pub apps: Vec<AppItem>,
    pub app_icon_indices: Vec<i32>,
    pub visible_indices: Vec<usize>,
    pub category: CategoryFilter,
    pub sort_col: usize,
    pub sort_asc: bool,
    pub custom_columns: bool,
    pub highlight_enabled: bool,
    pub column_widths_96: [i32; 5],
    pub column_order: [i32; 5],
    pub busy: bool,
    pub progress_phase: i32,
    pub search_rect: RECT,
    pub card_rect: RECT,
    pub progress_rect: RECT,
}

pub struct TreeBinding {
    pub hitem: HTREEITEM,
    pub leftover_id: String,
}

pub struct ModalState {
    pub bridge: Arc<BridgeClient>,
    pub dpi: u32,
    pub main_hwnd: HWND,
    pub apps: Vec<AppItem>,
    pub hwnd_title: HWND,
    pub hwnd_status: HWND,
    pub hwnd_tab_files: HWND,
    pub hwnd_tab_registry: HWND,
    pub hwnd_tab_summary: HWND,
    pub hwnd_list_files: HWND,
    pub hwnd_header_files: HWND,
    pub hwnd_tree_registry: HWND,
    pub hwnd_path_bar: HWND,
    pub hwnd_delete: HWND,
    pub hwnd_skip: HWND,
    pub hwnd_done: HWND,
    pub hwnd_scan_anyway: HWND,
    pub hwnd_select_all: HWND,
    pub hwnd_safe_only: HWND,
    pub hwnd_open_backup: HWND,
    pub hwnd_cancel: HWND,
    pub hwnd_restore_toggle: HWND,
    pub hwnd_start: HWND,
    pub quiet: bool,
    pub create_restore_point: bool,
    pub font_title: HFONT,
    pub font_body: HFONT,
    pub font_small: HFONT,
    pub font_semibold: HFONT,
    pub brush_bg: HBRUSH,
    pub brush_input: HBRUSH,
    pub image_list: HIMAGELIST,
    pub card_rect: RECT,
    pub path_rect: RECT,
    pub progress_rect: RECT,
    pub phase: ModalPhase,
    pub active_tab: LeftoverTab,
    pub custom_file_cols: bool,
    pub syncing_checks: bool,
    pub progress_phase: i32,
    pub file_leftovers: Vec<LeftoverItem>,
    pub registry_leftovers: Vec<LeftoverItem>,
    pub registry_bindings: Vec<TreeBinding>,
    pub tree_node_paths: Vec<(HTREEITEM, String)>,
    pub total_folders: usize,
    pub total_files: usize,
    pub total_file_bytes: i64,
    pub reg_keys_count: usize,
    pub reg_values_count: usize,
    pub max_content_chars: usize,
    pub backup_dir: String,
    pub summary_heading: String,
    pub summary_detail: String,
    pub show_failed_list: bool,
}

pub struct UninstallCompletePayload {
    pub success: bool,
    pub summary_error: Option<String>,
}

thread_local! {
    pub static MAIN_STATE: RefCell<Option<Box<AppState>>> = const { RefCell::new(None) };
}

pub fn scale(px: i32, dpi: u32) -> i32 {
    ((px as f32) * (dpi as f32 / 96.0)).round() as i32
}

pub fn unscale(px: i32, dpi: u32) -> i32 {
    ((px as f32) * (96.0 / dpi.max(96) as f32)).round() as i32
}

pub unsafe fn get_window_dpi(hwnd: HWND) -> u32 {
    let dpi = GetDpiForWindow(hwnd);
    if dpi >= 96 {
        return dpi;
    }
    let dc = GetDC(None);
    let fallback = GetDeviceCaps(Some(dc), LOGPIXELSY).max(96) as u32;
    ReleaseDC(None, dc);
    fallback
}

pub unsafe fn create_dpi_font(pt: i32, weight: i32, dpi: u32) -> HFONT {
    let height = -((pt * dpi as i32) / 72);
    CreateFontW(
        height,
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        FONT_CHARSET(1),
        FONT_OUTPUT_PRECISION(0),
        FONT_CLIP_PRECISION(0),
        FONT_QUALITY(5),
        0,
        w!("Segoe UI"),
    )
}

pub unsafe fn delete_font_if_valid(font: HFONT) {
    if !font.is_invalid() {
        let _ = DeleteObject(HGDIOBJ(font.0));
    }
}

pub fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn get_window_text_string(hwnd: HWND) -> String {
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; (len + 1) as usize];
        let copied = GetWindowTextW(hwnd, &mut buf);
        String::from_utf16_lossy(&buf[..copied as usize])
    }
}

pub fn format_size(size_kb: i64) -> String {
    if size_kb <= 0 {
        return "—".to_string();
    }
    if size_kb < 1024 {
        return format!("{size_kb} KB");
    }
    let mb = size_kb as f64 / 1024.0;
    if mb < 1024.0 {
        return format!("{mb:.1} MB");
    }
    let gb = mb / 1024.0;
    format!("{gb:.2} GB")
}

pub fn format_bytes(bytes: i64) -> String {
    if bytes <= 0 {
        return String::new();
    }
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let kb = bytes as f64 / 1024.0;
    if kb < 1024.0 {
        return format!("{kb:.0} KB");
    }
    let mb = kb / 1024.0;
    if mb < 1024.0 {
        return format!("{mb:.2} MB");
    }
    let gb = mb / 1024.0;
    format!("{gb:.2} GB")
}

pub fn post_string_message(hwnd: HWND, msg: u32, text: String) {
    let raw = Box::into_raw(Box::new(text));
    unsafe {
        if PostMessageW(Some(hwnd), msg, WPARAM(0), LPARAM(raw as isize)).is_err() {
            drop(Box::from_raw(raw));
        }
    }
}

pub unsafe fn create_owner_button(parent: HWND, id: usize, text: &str, font: HFONT) -> HWND {
    let wide = to_wide(text);
    let btn = CreateWindowExW(
        Default::default(),
        w!("BUTTON"),
        PCWSTR(wide.as_ptr()),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32),
        0,
        0,
        100,
        32,
        Some(parent),
        Some(HMENU(id as *mut _)),
        None,
        None,
    )
    .expect("Failed to create button");
    SendMessageW(btn, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
    install_button_hover_subclass(btn);
    btn
}

pub fn open_folder_safely(raw_path: &str) -> bool {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() || trimmed.starts_with('/') || trimmed.starts_with('-') {
        return false;
    }
    let path = Path::new(trimmed);
    if !path.exists() {
        return false;
    }
    Command::new("explorer.exe").arg(path).spawn().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_sizes_correctly() {
        assert_eq!(format_size(0), "—");
        assert_eq!(format_size(-5), "—");
        assert_eq!(format_size(512), "512 KB");
        assert_eq!(format_size(2048), "2.0 MB");
        assert_eq!(format_size(2 * 1024 * 1024), "2.00 GB");
        assert_eq!(format_bytes(0), "");
        assert_eq!(format_bytes(500), "500 B");
        assert_eq!(format_bytes(228 * 1024), "228 KB");
        assert_eq!(format_bytes(42 * 1024 * 1024), "42.00 MB");
    }

    #[test]
    fn scales_dpi_values() {
        assert_eq!(scale(16, 96), 16);
        assert_eq!(scale(16, 144), 24);
        assert_eq!(scale(16, 192), 32);
    }

    #[test]
    fn rejects_invalid_folder_paths() {
        assert!(!open_folder_safely(""));
        assert!(!open_folder_safely("/select,C:\\Windows"));
        assert!(!open_folder_safely(r"Z:\definitely\nonexistent\folder_12345"));
    }
}
