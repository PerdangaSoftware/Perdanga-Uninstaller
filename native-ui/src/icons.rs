use base64::Engine;
use std::io::Cursor;
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, RECT};
use windows::Win32::Graphics::Gdi::{
    CreateBitmap, CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject,
    DrawTextW, GetDC, ReleaseDC, SelectObject, SetBkMode, SetTextColor, BITMAPV5HEADER,
    BI_BITFIELDS, DIB_RGB_COLORS, DT_CENTER, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, FONT_CHARSET,
    FONT_CLIP_PRECISION, FONT_OUTPUT_PRECISION, FONT_QUALITY, TRANSPARENT,
};
use windows::Win32::UI::Controls::{
    ImageList_Create, ImageList_ReplaceIcon, HIMAGELIST, ILC_COLOR32, ILC_MASK,
};
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, DestroyIcon, HICON, ICONINFO};

pub fn create_app_image_list(size: i32) -> HIMAGELIST {
    unsafe { ImageList_Create(size, size, ILC_COLOR32 | ILC_MASK, 64, 64) }
}

pub fn add_app_icon_or_fallback(
    image_list: HIMAGELIST,
    b64: &str,
    name: &str,
    category: &str,
    target_size: i32,
) -> i32 {
    let idx = add_base64_png_to_image_list(image_list, b64, target_size);
    if idx >= 0 {
        return idx;
    }
    add_fallback_badge_to_image_list(image_list, name, category, target_size)
}

pub fn add_base64_png_to_image_list(image_list: HIMAGELIST, b64: &str, target_size: i32) -> i32 {
    if b64.is_empty() || image_list.is_invalid() || target_size <= 0 {
        return -1;
    }
    let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(b64) else {
        return -1;
    };
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let Ok(mut reader) = decoder.read_info() else {
        return -1;
    };
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let Ok(info) = reader.next_frame(&mut buf) else {
        return -1;
    };

    let width = info.width as usize;
    let height = info.height as usize;
    if width == 0 || height == 0 {
        return -1;
    }

    let mut rgba = vec![0u8; width * height * 4];
    match info.color_type {
        png::ColorType::Rgba => {
            rgba.copy_from_slice(&buf[..width * height * 4]);
        }
        png::ColorType::Rgb => {
            for i in 0..width * height {
                rgba[i * 4] = buf[i * 3];
                rgba[i * 4 + 1] = buf[i * 3 + 1];
                rgba[i * 4 + 2] = buf[i * 3 + 2];
                rgba[i * 4 + 3] = 255;
            }
        }
        _ => return -1,
    }

    let bgra = resize_rgba_to_bgra_bilinear(&rgba, width, height, target_size as usize);

    unsafe {
        let Some(hicon) = create_hicon_from_bgra(&bgra, target_size) else {
            return -1;
        };
        let index = ImageList_ReplaceIcon(image_list, -1, hicon);
        let _ = DestroyIcon(hicon);
        index
    }
}

fn add_fallback_badge_to_image_list(
    image_list: HIMAGELIST,
    name: &str,
    category: &str,
    size: i32,
) -> i32 {
    if image_list.is_invalid() || size <= 0 {
        return -1;
    }

    let (fill_r, fill_g, fill_b, border_r, border_g, border_b) = match category {
        "windows" => (24u8, 78u8, 119u8, 56u8, 163u8, 224u8),
        "drivers" => (96u8, 62u8, 24u8, 217u8, 146u8, 52u8),
        "components" => (54u8, 58u8, 76u8, 114u8, 124u8, 156u8),
        _ => (35u8, 68u8, 112u8, 74u8, 138u8, 226u8),
    };

    let ch = name
        .chars()
        .find(|c| c.is_alphanumeric())
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".to_string());

    let s = size as usize;
    let pad = (size as f32 * 0.08).max(1.0);
    let radius = (size as f32 * 0.22).max(4.0);
    let half = (size as f32 - pad * 2.0) * 0.5;
    let cx = size as f32 * 0.5;
    let cy = size as f32 * 0.5;

    let mut bgra = vec![0u8; s * s * 4];
    for y in 0..s {
        for x in 0..s {
            let px = (x as f32 + 0.5 - cx).abs() - (half - radius);
            let py = (y as f32 + 0.5 - cy).abs() - (half - radius);
            let outside = (px.max(0.0).hypot(py.max(0.0))) + px.max(py).min(0.0) - radius;
            let cov = (0.5 - outside).clamp(0.0, 1.0);
            if cov <= 0.0 {
                continue;
            }
            let is_border = outside > -1.35;
            let (r, g, b) = if is_border {
                (border_r, border_g, border_b)
            } else {
                (fill_r, fill_g, fill_b)
            };
            let dst = (y * s + x) * 4;
            bgra[dst] = b;
            bgra[dst + 1] = g;
            bgra[dst + 2] = r;
            bgra[dst + 3] = (cov * 255.0).round() as u8;
        }
    }

    unsafe {
        let Some(hicon) = create_badge_hicon_with_letter(&bgra, size, &ch) else {
            return -1;
        };
        let index = ImageList_ReplaceIcon(image_list, -1, hicon);
        let _ = DestroyIcon(hicon);
        index
    }
}

unsafe fn create_badge_hicon_with_letter(bgra_base: &[u8], size: i32, letter: &str) -> Option<HICON> {
    let mut header = BITMAPV5HEADER::default();
    header.bV5Size = std::mem::size_of::<BITMAPV5HEADER>() as u32;
    header.bV5Width = size;
    header.bV5Height = -size;
    header.bV5Planes = 1;
    header.bV5BitCount = 32;
    header.bV5Compression = BI_BITFIELDS;
    header.bV5RedMask = 0x00FF_0000;
    header.bV5GreenMask = 0x0000_FF00;
    header.bV5BlueMask = 0x0000_00FF;
    header.bV5AlphaMask = 0xFF00_0000;

    let screen_dc = GetDC(None);
    let mem_dc = CreateCompatibleDC(Some(screen_dc));
    let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
    let hbm_color = CreateDIBSection(
        Some(mem_dc),
        &header as *const _ as *const _,
        DIB_RGB_COLORS,
        &mut bits,
        None,
        0,
    )
    .ok()?;

    if bits.is_null() {
        let _ = DeleteObject(hbm_color.into());
        let _ = DeleteDC(mem_dc);
        ReleaseDC(None, screen_dc);
        return None;
    }

    let pixel_slice = std::slice::from_raw_parts_mut(bits as *mut u8, bgra_base.len());
    pixel_slice.copy_from_slice(bgra_base);

    let old_bmp = SelectObject(mem_dc, hbm_color.into());
    let font_h = -((size as f32 * 0.52).round() as i32);
    let font = CreateFontW(
        font_h,
        0,
        0,
        0,
        600,
        0,
        0,
        0,
        FONT_CHARSET(1),
        FONT_OUTPUT_PRECISION(0),
        FONT_CLIP_PRECISION(0),
        FONT_QUALITY(4),
        0,
        w!("Segoe UI"),
    );
    let old_font = SelectObject(mem_dc, font.into());
    SetBkMode(mem_dc, TRANSPARENT);
    SetTextColor(mem_dc, COLORREF(0x00F5F2F0));

    let mut wide: Vec<u16> = letter.encode_utf16().collect();
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: size,
        bottom: size,
    };
    DrawTextW(
        mem_dc,
        &mut wide,
        &mut rc,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
    );

    SelectObject(mem_dc, old_font);
    let _ = DeleteObject(font.into());
    SelectObject(mem_dc, old_bmp);

    // GDI DrawTextW zeroes alpha on touched pixels; restore alpha from the rounded mask
    for i in (0..pixel_slice.len()).step_by(4) {
        if bgra_base[i + 3] > 0 {
            pixel_slice[i + 3] = bgra_base[i + 3];
        }
    }

    let hbm_mask = CreateBitmap(size, size, 1, 1, None);
    let icon_info = ICONINFO {
        fIcon: true.into(),
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: hbm_mask,
        hbmColor: hbm_color,
    };
    let hicon = CreateIconIndirect(&icon_info).ok();

    let _ = DeleteObject(hbm_color.into());
    let _ = DeleteObject(hbm_mask.into());
    let _ = DeleteDC(mem_dc);
    ReleaseDC(None, screen_dc);
    hicon
}

fn resize_rgba_to_bgra_bilinear(rgba: &[u8], src_w: usize, src_h: usize, dst_size: usize) -> Vec<u8> {
    let mut bgra = vec![0u8; dst_size * dst_size * 4];
    let scale_x = src_w as f32 / dst_size as f32;
    let scale_y = src_h as f32 / dst_size as f32;

    for y in 0..dst_size {
        let fy = ((y as f32 + 0.5) * scale_y - 0.5).clamp(0.0, (src_h - 1) as f32);
        let y0 = fy.floor() as usize;
        let y1 = (y0 + 1).min(src_h - 1);
        let wy = fy - y0 as f32;

        for x in 0..dst_size {
            let fx = ((x as f32 + 0.5) * scale_x - 0.5).clamp(0.0, (src_w - 1) as f32);
            let x0 = fx.floor() as usize;
            let x1 = (x0 + 1).min(src_w - 1);
            let wx = fx - x0 as f32;

            let idx00 = (y0 * src_w + x0) * 4;
            let idx10 = (y0 * src_w + x1) * 4;
            let idx01 = (y1 * src_w + x0) * 4;
            let idx11 = (y1 * src_w + x1) * 4;

            let w00 = (1.0 - wx) * (1.0 - wy);
            let w10 = wx * (1.0 - wy);
            let w01 = (1.0 - wx) * wy;
            let w11 = wx * wy;

            let sample = |ch: usize| -> u8 {
                let v = rgba[idx00 + ch] as f32 * w00
                    + rgba[idx10 + ch] as f32 * w10
                    + rgba[idx01 + ch] as f32 * w01
                    + rgba[idx11 + ch] as f32 * w11;
                v.round().clamp(0.0, 255.0) as u8
            };

            let dst = (y * dst_size + x) * 4;
            bgra[dst] = sample(2);
            bgra[dst + 1] = sample(1);
            bgra[dst + 2] = sample(0);
            bgra[dst + 3] = sample(3);
        }
    }
    bgra
}

unsafe fn create_hicon_from_bgra(bgra: &[u8], size: i32) -> Option<HICON> {
    let mut header = BITMAPV5HEADER::default();
    header.bV5Size = std::mem::size_of::<BITMAPV5HEADER>() as u32;
    header.bV5Width = size;
    header.bV5Height = -size;
    header.bV5Planes = 1;
    header.bV5BitCount = 32;
    header.bV5Compression = BI_BITFIELDS;
    header.bV5RedMask = 0x00FF_0000;
    header.bV5GreenMask = 0x0000_FF00;
    header.bV5BlueMask = 0x0000_00FF;
    header.bV5AlphaMask = 0xFF00_0000;

    let screen_dc = GetDC(None);
    let mem_dc = CreateCompatibleDC(Some(screen_dc));
    let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
    let hbm_color = CreateDIBSection(
        Some(mem_dc),
        &header as *const _ as *const _,
        DIB_RGB_COLORS,
        &mut bits,
        None,
        0,
    )
    .ok()?;

    if !bits.is_null() {
        std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits as *mut u8, bgra.len());
    }

    let hbm_mask = CreateBitmap(size, size, 1, 1, None);
    let icon_info = ICONINFO {
        fIcon: true.into(),
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: hbm_mask,
        hbmColor: hbm_color,
    };
    let hicon = CreateIconIndirect(&icon_info).ok();

    let _ = DeleteObject(hbm_color.into());
    let _ = DeleteObject(hbm_mask.into());
    let _ = DeleteDC(mem_dc);
    ReleaseDC(None, screen_dc);
    hicon
}
