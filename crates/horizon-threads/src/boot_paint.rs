//! The game window's boot screen before wgpu's first frame: the renderer's
//! device and pipelines take seconds to build, and winit's window sits white
//! until a frame is presented. The game draws its boot animation
//! (`ui_theme::BootPainter`) on the CPU meanwhile and shows it with GDI here.

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, GetDC, ReleaseDC, SetDIBitsToDevice,
};

/// Shows `pixels` (`0x00RRGGBB`, top row first, `width` by `height`) at the top left of the
/// client area of the window at `hwnd`.
pub fn paint(hwnd: isize, pixels: &[u32], width: u32, height: u32) {
    let (Ok(w), Ok(h)) = (i32::try_from(width), i32::try_from(height)) else {
        return;
    };
    if w == 0 || h == 0 || pixels.len() as u64 != u64::from(width) * u64::from(height) {
        return;
    }
    let hwnd = hwnd as HWND;
    // SAFETY: an all-zero `BITMAPINFO` is a valid value of this plain C struct.
    let mut info: BITMAPINFO = unsafe { std::mem::zeroed() };
    info.bmiHeader = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: w,
        // Negative: the first row is the top one.
        biHeight: -h,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB,
        ..info.bmiHeader
    };
    // SAFETY: `hwnd` is a valid window handle owned by the caller; `pixels` holds the
    // `width * height` 32-bit texels `info` describes (checked above), and the DC is
    // released before returning.
    unsafe {
        let dc = GetDC(hwnd);
        if dc.is_null() {
            return;
        }
        SetDIBitsToDevice(
            dc,
            0,
            0,
            width,
            height,
            0,
            0,
            0,
            height,
            pixels.as_ptr().cast(),
            &info,
            DIB_RGB_COLORS,
        );
        // The pure black clear.
        let brush = CreateSolidBrush(0);
        FillRect(hdc, &rect, brush);
        let _ = DeleteObject(brush);
        // The type scale of the game's `Ui::new`: physical pixels per dp,
        // then the sizes in dp (the wordmark at `DISPLAY`, the console at
        // `MICRO` with 1.5 line heights).
        let density = (w / 1040.0).min(h / 700.0).clamp(1.0, 4.0);
        let size = ((w / density / 16.0).clamp(40.0, 96.0) * density).round();
        let line = 11.0 * density * 1.5;
        let pad = 16.0 * density;
        let face = |px: i32, weight: i32, name: &str| {
            let name: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
            CreateFontW(
                -px,
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                OUT_DEFAULT_PRECIS as u32,
                CLIP_DEFAULT_PRECIS as u32,
                CLEARTYPE_QUALITY as u32,
                FF_DONTCARE as u32,
                name.as_ptr(),
            )
        };
        // The wordmark with its tagline, centred.
        let small = (size * 0.25).clamp(11.0 * density, 18.0 * density);
        let block = size * 1.45 + small * 0.6 + small * 1.5;
        let top = (h - block) / 2.0;
        let mark = face(size as i32, 600, "Geist SemiBold");
        let old_mark = SelectObject(hdc, mark);
        SetBkMode(hdc, TRANSPARENT as i32);
        SetTextColor(hdc, WORDMARK);
        let text: Vec<u16> = "King Client".encode_utf16().collect();
        let mut mark_rect = RECT {
            left: 0,
            top: top as i32,
            right: w as i32,
            bottom: (top + size * 1.45) as i32,
        };
        DrawTextW(
            hdc,
            text.as_ptr(),
            text.len() as i32,
            &mut mark_rect,
            DT_CENTER | DT_SINGLELINE | DT_NOCLIP | DT_VCENTER,
        );
        let tagline = face(small as i32, 400, "Geist Mono");
        let old_tagline = SelectObject(hdc, tagline);
        SetTextColor(hdc, CONSOLE);
        let tagline_text: Vec<u16> = "Rust based minecraft client".encode_utf16().collect();
        let tagline_top = top + size * 1.45 + small * 0.6;
        let mut tagline_rect = RECT {
            left: 0,
            top: tagline_top as i32,
            right: w as i32,
            bottom: (tagline_top + small * 1.5) as i32,
        };
        DrawTextW(
            hdc,
            tagline_text.as_ptr(),
            tagline_text.len() as i32,
            &mut tagline_rect,
            DT_CENTER | DT_SINGLELINE | DT_NOCLIP | DT_VCENTER,
        );
        // The console's last lines at the bottom left, the newest at the
        // bottom: long lines wrap word-wise and the block grows upwards, as
        // the game's `draw_boot_log` draws it (capped at 24 sub-lines).
        let console = face(line as i32, 400, "Geist Mono");
        let old_console = SelectObject(hdc, console);
        SetTextColor(hdc, CONSOLE);
        let max_rows = (((h - pad) / line) as usize).clamp(1, 24);
        let mut y = h - pad;
        let mut drawn = 0;
        'lines: for text in logs.iter().rev() {
            if text.is_empty() {
                continue;
            }
            let wide: Vec<u16> = text.encode_utf16().collect();
            // The wrapped height, measured without drawing (DT_CALCRECT);
            // every row is the face's cell height, `line`.
            let mut rect = RECT {
                left: pad as i32,
                top: 0,
                right: (pad + w / 2.0) as i32,
                bottom: 0,
            };
            DrawTextW(
                hdc,
                wide.as_ptr(),
                wide.len() as i32,
                &mut rect,
                DT_LEFT | DT_WORDBREAK | DT_CALCRECT,
            );
            let height = rect.bottom.max(line as i32);
            let rows = ((height as f32 / line).ceil() as usize).max(1);
            // The block may only grow past the top before anything is drawn
            // (a newest line wider than the whole screen on a tiny window);
            // once something is there, older lines stop.
            if drawn + rows > max_rows && drawn > 0 {
                break 'lines;
            }
            rect.top = ((y - height as f32).max(0.0)) as i32;
            rect.bottom = y as i32;
            DrawTextW(
                hdc,
                wide.as_ptr(),
                wide.len() as i32,
                &mut rect,
                DT_LEFT | DT_WORDBREAK,
            );
            y -= height as f32;
            drawn += rows;
        }
        // The DC's own font back: old_tagline is `mark` and old_console is `tagline`, so restoring
        // them in turn left `tagline` selected, and DeleteObject refuses a selected font (one
        // leaked a paint).
        let _ = (old_tagline, old_console);
        SelectObject(hdc, old_mark);
        let _ = DeleteObject(mark);
        let _ = DeleteObject(tagline);
        let _ = DeleteObject(console);
        // The finished frame reaches the window as one copy.
        BitBlt(
            window_dc,
            rect.left,
            rect.top,
            rect.right - rect.left,
            rect.bottom - rect.top,
            hdc,
            rect.left,
            rect.top,
            SRCCOPY,
        );
        SelectObject(hdc, old_bitmap);
        let _ = DeleteObject(bitmap);
        let _ = DeleteDC(hdc);
        let _ = ReleaseDC(hwnd, window_dc);
    }
}
