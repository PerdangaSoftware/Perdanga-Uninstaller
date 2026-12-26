use crate::bridge::{LeftoverItem, RegistryPreviewNode};
use crate::state::{scale, to_wide, TreeBinding, WM_SETREDRAW};
use crate::theme::{
    COLOR_BORDER_HOVER, COLOR_CARD, COLOR_CYAN, COLOR_ROW_SELECTED, COLOR_TEXT, COLOR_TEXT_MUTED,
};
use std::collections::HashMap;
use windows::core::{w, PWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{SelectObject, HFONT};
use windows::Win32::UI::Controls::{
    SetWindowTheme, CDDS_ITEMPREPAINT, CDDS_PREPAINT, CDIS_SELECTED, CDRF_DODEFAULT, CDRF_NEWFONT,
    CDRF_NOTIFYITEMDRAW, HTREEITEM, NMTVCUSTOMDRAW, TVE_EXPAND, TVGN_CHILD, TVGN_NEXT, TVGN_ROOT,
    TVHT_ONITEMSTATEICON, TVIF_PARAM, TVIF_STATE, TVIF_TEXT, TVINSERTSTRUCTW, TVIS_STATEIMAGEMASK,
    TVITEMEXW, TVITEMW, TVM_DELETEITEM, TVM_ENSUREVISIBLE, TVM_EXPAND, TVM_GETITEMSTATE,
    TVM_GETNEXTITEM, TVM_HITTEST, TVM_INSERTITEMW, TVM_SETBKCOLOR, TVM_SETITEMHEIGHT,
    TVM_SETITEMW, TVM_SETLINECOLOR, TVM_SETTEXTCOLOR, TVS_CHECKBOXES, TVS_FULLROWSELECT,
    TVS_HASBUTTONS, TVS_HASLINES, TVS_LINESATROOT, TVS_SHOWSELALWAYS, TVHITTESTINFO, TVI_LAST,
    TVI_ROOT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, GetCursorPos, SendMessageW, HMENU, WINDOW_STYLE, WM_SETFONT, WS_CHILD,
    WS_TABSTOP,
};
use windows::Win32::Graphics::Gdi::ScreenToClient;

pub const NODE_CONTEXT: isize = 0;
pub const NODE_DELETABLE_KEY: isize = 1;
pub const NODE_PREVIEW_CHILD: isize = 2;
pub const NODE_DELETABLE_VALUE: isize = 3;

pub unsafe fn create_registry_tree(parent: HWND, id: usize, font: HFONT, dpi: u32) -> HWND {
    let hwnd = CreateWindowExW(
        Default::default(),
        w!("SysTreeView32"),
        w!(""),
        WS_CHILD
            | WS_TABSTOP
            | WINDOW_STYLE(
                TVS_HASBUTTONS
                    | TVS_HASLINES
                    | TVS_LINESATROOT
                    | TVS_CHECKBOXES
                    | TVS_SHOWSELALWAYS
                    | TVS_FULLROWSELECT,
            ),
        0,
        0,
        100,
        100,
        Some(parent),
        Some(HMENU(id as *mut _)),
        None,
        None,
    )
    .expect("Failed to create registry tree view");

    SendMessageW(hwnd, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
    let _ = SetWindowTheme(hwnd, w!("DarkMode_Explorer"), None);
    SendMessageW(hwnd, TVM_SETBKCOLOR, None, Some(LPARAM(COLOR_CARD.0 as isize)));
    SendMessageW(hwnd, TVM_SETTEXTCOLOR, None, Some(LPARAM(COLOR_TEXT.0 as isize)));
    SendMessageW(hwnd, TVM_SETLINECOLOR, None, Some(LPARAM(COLOR_BORDER_HOVER.0 as isize)));
    SendMessageW(hwnd, TVM_SETITEMHEIGHT, Some(WPARAM(scale(22, dpi).max(18) as usize)), None);
    hwnd
}

pub unsafe fn populate_registry_tree(
    hwnd_tree: HWND,
    items: &[LeftoverItem],
) -> (Vec<TreeBinding>, Vec<(HTREEITEM, String)>, usize, usize, usize) {
    SendMessageW(hwnd_tree, WM_SETREDRAW, Some(WPARAM(0)), Some(LPARAM(0)));
    SendMessageW(hwnd_tree, TVM_DELETEITEM, None, Some(LPARAM(TVI_ROOT.0)));

    let mut bindings = Vec::new();
    let mut node_paths = Vec::new();
    let mut keys_count = 0usize;
    let mut values_count = 0usize;
    let mut max_visual_chars = 40usize;

    if items.is_empty() {
        SendMessageW(hwnd_tree, WM_SETREDRAW, Some(WPARAM(1)), Some(LPARAM(0)));
        return (bindings, node_paths, 0, 0, max_visual_chars);
    }

    let root = insert_tree_node(hwnd_tree, TVI_ROOT, "Computer", NODE_CONTEXT, true);
    node_paths.push((root, "Computer".to_string()));
    let mut path_nodes: HashMap<String, HTREEITEM> = HashMap::new();

    for item in items {
        let checked = item.confidence == "VeryGood" || item.confidence == "Good";
        let segments: Vec<&str> = item
            .path
            .split('\\')
            .filter(|s| !s.is_empty())
            .collect();
        if segments.is_empty() {
            continue;
        }

        if item.kind == "registry_value" {
            let parent = ensure_path_chain(hwnd_tree, root, &segments, &mut path_nodes, &mut node_paths, checked);
            let label = if item.value_data.is_empty() {
                item.value_name.clone()
            } else {
                format!("{} - {}", item.value_name, item.value_data)
            };
            let visual_len = (segments.len() + 2) * 3 + label.chars().count();
            if visual_len > max_visual_chars {
                max_visual_chars = visual_len;
            }
            let hval = insert_tree_node(hwnd_tree, parent, &label, NODE_DELETABLE_VALUE, checked);
            let full_disp = format!("{}\\{} = {}", segments.join("\\"), item.value_name, item.value_data);
            node_paths.push((hval, full_disp));
            bindings.push(TreeBinding {
                hitem: hval,
                leftover_id: item.id.clone(),
            });
            values_count += 1;
        } else {
            let parent = if segments.len() > 1 {
                ensure_path_chain(hwnd_tree, root, &segments[..segments.len() - 1], &mut path_nodes, &mut node_paths, checked)
            } else {
                root
            };
            let leaf_name = segments[segments.len() - 1];
            let full_joined = segments.join("\\");
            let full_norm = full_joined.to_lowercase();
            let visual_len = (segments.len() + 1) * 3 + leaf_name.chars().count();
            if visual_len > max_visual_chars {
                max_visual_chars = visual_len;
            }
            let hkey = insert_tree_node(hwnd_tree, parent, leaf_name, NODE_DELETABLE_KEY, checked);
            path_nodes.insert(full_norm, hkey);
            node_paths.push((hkey, full_joined.clone()));
            bindings.push(TreeBinding {
                hitem: hkey,
                leftover_id: item.id.clone(),
            });
            keys_count += 1;

            if let Some(children) = &item.children {
                insert_preview_children(
                    hwnd_tree,
                    hkey,
                    &full_joined,
                    segments.len() + 1,
                    children,
                    checked,
                    &mut node_paths,
                    &mut keys_count,
                    &mut values_count,
                    &mut max_visual_chars,
                );
            }
        }
    }

    expand_all_recursive(hwnd_tree, root);
    SendMessageW(hwnd_tree, TVM_ENSUREVISIBLE, None, Some(LPARAM(root.0)));
    SendMessageW(hwnd_tree, WM_SETREDRAW, Some(WPARAM(1)), Some(LPARAM(0)));

    (bindings, node_paths, keys_count, values_count, max_visual_chars)
}

unsafe fn ensure_path_chain(
    hwnd_tree: HWND,
    root: HTREEITEM,
    segments: &[&str],
    cache: &mut HashMap<String, HTREEITEM>,
    node_paths: &mut Vec<(HTREEITEM, String)>,
    checked: bool,
) -> HTREEITEM {
    let mut current_parent = root;
    let mut acc_lower = String::new();
    let mut acc_disp = String::new();
    for seg in segments {
        if !acc_lower.is_empty() {
            acc_lower.push('\\');
            acc_disp.push('\\');
        }
        acc_lower.push_str(&seg.to_lowercase());
        acc_disp.push_str(seg);
        if let Some(&existing) = cache.get(&acc_lower) {
            current_parent = existing;
        } else {
            let h = insert_tree_node(hwnd_tree, current_parent, seg, NODE_CONTEXT, checked);
            cache.insert(acc_lower.clone(), h);
            node_paths.push((h, acc_disp.clone()));
            current_parent = h;
        }
    }
    current_parent
}

#[allow(clippy::too_many_arguments)]
unsafe fn insert_preview_children(
    hwnd_tree: HWND,
    parent: HTREEITEM,
    parent_path: &str,
    depth: usize,
    nodes: &[RegistryPreviewNode],
    checked: bool,
    node_paths: &mut Vec<(HTREEITEM, String)>,
    keys_count: &mut usize,
    values_count: &mut usize,
    max_visual_chars: &mut usize,
) {
    for node in nodes {
        if node.kind == "key" {
            *keys_count += 1;
            let vlen = (depth + 1) * 3 + node.name.chars().count();
            if vlen > *max_visual_chars {
                *max_visual_chars = vlen;
            }
            let sub_path = format!("{parent_path}\\{}", node.name);
            let h = insert_tree_node(hwnd_tree, parent, &node.name, NODE_PREVIEW_CHILD, checked);
            node_paths.push((h, sub_path.clone()));
            if let Some(sub) = &node.children {
                insert_preview_children(
                    hwnd_tree,
                    h,
                    &sub_path,
                    depth + 1,
                    sub,
                    checked,
                    node_paths,
                    keys_count,
                    values_count,
                    max_visual_chars,
                );
            }
        } else {
            *values_count += 1;
            let label = if node.data.is_empty() {
                node.name.clone()
            } else {
                format!("{} - {}", node.name, node.data)
            };
            let vlen = (depth + 1) * 3 + label.chars().count();
            if vlen > *max_visual_chars {
                *max_visual_chars = vlen;
            }
            let h = insert_tree_node(hwnd_tree, parent, &label, NODE_PREVIEW_CHILD, checked);
            node_paths.push((h, format!("{parent_path}\\{} = {}", node.name, node.data)));
        }
    }
}

unsafe fn insert_tree_node(
    hwnd_tree: HWND,
    parent: HTREEITEM,
    text: &str,
    node_kind: isize,
    checked: bool,
) -> HTREEITEM {
    let mut wide = to_wide(text);
    let state_val = if checked { 2u32 << 12 } else { 1u32 << 12 };
    let ins = TVINSERTSTRUCTW {
        hParent: parent,
        hInsertAfter: TVI_LAST,
        Anonymous: windows::Win32::UI::Controls::TVINSERTSTRUCTW_0 {
            itemex: TVITEMEXW {
                mask: TVIF_TEXT | TVIF_PARAM | TVIF_STATE,
                pszText: PWSTR(wide.as_mut_ptr()),
                lParam: LPARAM(node_kind),
                state: state_val,
                stateMask: TVIS_STATEIMAGEMASK.0,
                ..Default::default()
            },
        },
    };
    let res = SendMessageW(hwnd_tree, TVM_INSERTITEMW, None, Some(LPARAM(&ins as *const _ as isize))).0;
    HTREEITEM(res)
}

unsafe fn expand_all_recursive(hwnd_tree: HWND, item: HTREEITEM) {
    if item.0 == 0 {
        return;
    }
    SendMessageW(hwnd_tree, TVM_EXPAND, Some(WPARAM(TVE_EXPAND.0 as usize)), Some(LPARAM(item.0)));
    let mut child = HTREEITEM(
        SendMessageW(hwnd_tree, TVM_GETNEXTITEM, Some(WPARAM(TVGN_CHILD as usize)), Some(LPARAM(item.0))).0,
    );
    while child.0 != 0 {
        expand_all_recursive(hwnd_tree, child);
        child = HTREEITEM(
            SendMessageW(hwnd_tree, TVM_GETNEXTITEM, Some(WPARAM(TVGN_NEXT as usize)), Some(LPARAM(child.0))).0,
        );
    }
}

pub unsafe fn is_tree_item_checked(hwnd_tree: HWND, item: HTREEITEM) -> bool {
    let state = SendMessageW(
        hwnd_tree,
        TVM_GETITEMSTATE,
        Some(WPARAM(item.0 as usize)),
        Some(LPARAM(TVIS_STATEIMAGEMASK.0 as isize)),
    )
    .0 as u32;
    ((state >> 12) & 0xF) == 2
}

unsafe fn set_tree_item_checked(hwnd_tree: HWND, item: HTREEITEM, checked: bool) {
    let state_val = if checked { 2u32 << 12 } else { 1u32 << 12 };
    let tvi = TVITEMW {
        mask: TVIF_STATE,
        hItem: item,
        state: windows::Win32::UI::Controls::TREE_VIEW_ITEM_STATE_FLAGS(state_val),
        stateMask: TVIS_STATEIMAGEMASK,
        ..Default::default()
    };
    SendMessageW(hwnd_tree, TVM_SETITEMW, None, Some(LPARAM(&tvi as *const _ as isize)));
}

unsafe fn set_subtree_checked(hwnd_tree: HWND, item: HTREEITEM, checked: bool) {
    if item.0 == 0 {
        return;
    }
    set_tree_item_checked(hwnd_tree, item, checked);
    let mut child = HTREEITEM(
        SendMessageW(hwnd_tree, TVM_GETNEXTITEM, Some(WPARAM(TVGN_CHILD as usize)), Some(LPARAM(item.0))).0,
    );
    while child.0 != 0 {
        set_subtree_checked(hwnd_tree, child, checked);
        child = HTREEITEM(
            SendMessageW(hwnd_tree, TVM_GETNEXTITEM, Some(WPARAM(TVGN_NEXT as usize)), Some(LPARAM(child.0))).0,
        );
    }
}

pub unsafe fn set_all_tree_checked(hwnd_tree: HWND, checked: bool) {
    let root = HTREEITEM(SendMessageW(hwnd_tree, TVM_GETNEXTITEM, Some(WPARAM(TVGN_ROOT as usize)), None).0);
    set_subtree_checked(hwnd_tree, root, checked);
}

pub unsafe fn handle_tree_checkbox_click(hwnd_tree: HWND) {
    let mut pt = POINT::default();
    if GetCursorPos(&mut pt).is_err() {
        return;
    }
    let _ = ScreenToClient(hwnd_tree, &mut pt);
    let mut ht = TVHITTESTINFO {
        pt,
        ..Default::default()
    };
    let hitem = HTREEITEM(
        SendMessageW(hwnd_tree, TVM_HITTEST, None, Some(LPARAM(&mut ht as *mut _ as isize))).0,
    );
    if hitem.0 != 0 && (ht.flags.0 & TVHT_ONITEMSTATEICON.0) != 0 {
        // NM_CLICK fires BEFORE TreeView toggles the clicked checkbox itself,
        // so the target state is the inverse of the current state.
        let next_checked = !is_tree_item_checked(hwnd_tree, hitem);
        let mut child = HTREEITEM(
            SendMessageW(hwnd_tree, TVM_GETNEXTITEM, Some(WPARAM(TVGN_CHILD as usize)), Some(LPARAM(hitem.0))).0,
        );
        while child.0 != 0 {
            set_subtree_checked(hwnd_tree, child, next_checked);
            child = HTREEITEM(
                SendMessageW(hwnd_tree, TVM_GETNEXTITEM, Some(WPARAM(TVGN_NEXT as usize)), Some(LPARAM(child.0))).0,
            );
        }
    }
}

pub unsafe fn collect_checked_tree_ids(hwnd_tree: HWND, bindings: &[TreeBinding]) -> Vec<String> {
    let mut ids = Vec::new();
    for b in bindings {
        if is_tree_item_checked(hwnd_tree, b.hitem) {
            ids.push(b.leftover_id.clone());
        }
    }
    ids
}

pub unsafe fn handle_tree_custom_draw(
    lparam: LPARAM,
    font_body: HFONT,
    font_semibold: HFONT,
) -> LRESULT {
    let tvcd = &mut *(lparam.0 as *mut NMTVCUSTOMDRAW);
    match tvcd.nmcd.dwDrawStage {
        CDDS_PREPAINT => LRESULT(CDRF_NOTIFYITEMDRAW as isize),
        CDDS_ITEMPREPAINT => {
            let is_selected = (tvcd.nmcd.uItemState & CDIS_SELECTED).0 != 0;
            let node_kind = tvcd.nmcd.lItemlParam.0;
            tvcd.clrTextBk = if is_selected { COLOR_ROW_SELECTED } else { COLOR_CARD };
            match node_kind {
                NODE_DELETABLE_KEY => {
                    tvcd.clrText = COLOR_CYAN;
                    SelectObject(tvcd.nmcd.hdc, font_semibold.into());
                    LRESULT(CDRF_NEWFONT as isize)
                }
                NODE_DELETABLE_VALUE => {
                    tvcd.clrText = COLOR_TEXT;
                    SelectObject(tvcd.nmcd.hdc, font_semibold.into());
                    LRESULT(CDRF_NEWFONT as isize)
                }
                NODE_PREVIEW_CHILD => {
                    tvcd.clrText = COLOR_TEXT;
                    SelectObject(tvcd.nmcd.hdc, font_body.into());
                    LRESULT(CDRF_NEWFONT as isize)
                }
                _ => {
                    tvcd.clrText = COLOR_TEXT_MUTED;
                    SelectObject(tvcd.nmcd.hdc, font_body.into());
                    LRESULT(CDRF_NEWFONT as isize)
                }
            }
        }
        _ => LRESULT(CDRF_DODEFAULT as isize),
    }
}
