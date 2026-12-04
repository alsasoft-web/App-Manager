use base64::{engine::general_purpose::STANDARD, Engine as _};
use flate2::write::ZlibEncoder;
use flate2::Compression;
use std::fs;
use std::io::Write;
use std::path::Path;
use walkdir::WalkDir;
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS,
};
use windows_sys::Win32::UI::Shell::ExtractIconExW;
use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};

const IGNORED_ICON_EXES: &[&str] = &[
    "unins000.exe",
    "uninst.exe",
    "uninstall.exe",
    "uninstaller.exe",
    "setup.exe",
    "install.exe",
    "installer.exe",
    "update.exe",
    "updater.exe",
    "msiexec.exe",
    "crashpad_handler.exe",
    "crashreporter.exe",
    "ue4prereqsetup_x64.exe",
    "vc_redist.x64.exe",
    "vc_redist.x86.exe",
    "dxsetup.exe",
    "dotnetfx35.exe",
];

fn is_ignored_exe(path: &str) -> bool {
    let fname = Path::new(path)
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    IGNORED_ICON_EXES.contains(&fname.as_str()) || fname.starts_with("unins")
}

fn parse_icon_spec(raw: &str) -> (String, i32) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return (String::new(), 0);
    }

    if let Some(stripped) = trimmed.strip_prefix('"') {
        if let Some(end_q) = stripped.find('"') {
            let path = stripped[..end_q].trim().to_string();
            let rest = stripped[end_q + 1..].trim();
            let idx = rest
                .strip_prefix(',')
                .and_then(|s| s.trim().parse::<i32>().ok())
                .unwrap_or(0);
            return (path, idx);
        }
    }

    if let Some(comma_pos) = trimmed.rfind(',') {
        let maybe_idx = trimmed[comma_pos + 1..].trim();
        if let Ok(idx) = maybe_idx.parse::<i32>() {
            return (trimmed[..comma_pos].trim().to_string(), idx);
        }
    }

    (trimmed.to_string(), 0)
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn write_png_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(data);
    let mut crc_buf = Vec::with_capacity(4 + data.len());
    crc_buf.extend_from_slice(chunk_type);
    crc_buf.extend_from_slice(data);
    out.extend_from_slice(&crc32(&crc_buf).to_be_bytes());
}

fn encode_rgba_png(width: u32, height: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    let mut raw = Vec::with_capacity((width as usize * 4 + 1) * height as usize);
    let stride = (width * 4) as usize;
    for y in 0..height as usize {
        raw.push(0); // filter type 0 (None)
        raw.extend_from_slice(&rgba[y * stride..(y + 1) * stride]);
    }

    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(&raw).ok()?;
    let compressed = encoder.finish().ok()?;

    let mut png = Vec::new();
    png.extend_from_slice(b"\x89PNG\r\n\x1a\n");

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.push(8); // bit depth
    ihdr.push(6); // color type RGBA
    ihdr.push(0); // compression
    ihdr.push(0); // filter
    ihdr.push(0); // interlace
    write_png_chunk(&mut png, b"IHDR", &ihdr);
    write_png_chunk(&mut png, b"IDAT", &compressed);
    write_png_chunk(&mut png, b"IEND", &[]);
    Some(png)
}

unsafe fn hicon_to_png_data_url(hicon: HICON) -> Option<String> {
    if hicon.is_null() {
        return None;
    }

    let mut icon_info: ICONINFO = std::mem::zeroed();
    if GetIconInfo(hicon, &mut icon_info) == 0 {
        return None;
    }

    let width: i32 = 32;
    let height: i32 = 32;
    let mut bgra = vec![0u8; (width * height * 4) as usize];

    let mem_dc = CreateCompatibleDC(std::ptr::null_mut());
    if mem_dc.is_null() {
        if !icon_info.hbmColor.is_null() {
            DeleteObject(icon_info.hbmColor);
        }
        if !icon_info.hbmMask.is_null() {
            DeleteObject(icon_info.hbmMask);
        }
        return None;
    }

    let mut bmi: BITMAPINFO = std::mem::zeroed();
    bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = width;
    bmi.bmiHeader.biHeight = -height; // top-down DIB for PNG
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;

    let target_bmp = if !icon_info.hbmColor.is_null() {
        icon_info.hbmColor
    } else {
        icon_info.hbmMask
    };

    let res = if !target_bmp.is_null() {
        GetDIBits(
            mem_dc,
            target_bmp,
            0,
            height as u32,
            bgra.as_mut_ptr() as *mut _,
            &mut bmi,
            DIB_RGB_COLORS,
        )
    } else {
        0
    };

    DeleteDC(mem_dc);
    if !icon_info.hbmColor.is_null() {
        DeleteObject(icon_info.hbmColor);
    }
    if !icon_info.hbmMask.is_null() {
        DeleteObject(icon_info.hbmMask);
    }

    if res == 0 {
        return None;
    }

    // Convert BGRA -> RGBA; if alpha channel is completely zero (legacy 24-bit icon), make non-black opaque
    let has_alpha = bgra.chunks_exact(4).any(|px| px[3] != 0);
    let mut rgba = Vec::with_capacity(bgra.len());
    for px in bgra.chunks_exact(4) {
        let a = if has_alpha {
            px[3]
        } else if px[0] == 0 && px[1] == 0 && px[2] == 0 {
            0
        } else {
            255
        };
        rgba.push(px[2]); // R
        rgba.push(px[1]); // G
        rgba.push(px[0]); // B
        rgba.push(a); // A
    }

    let png_bytes = encode_rgba_png(width as u32, height as u32, &rgba)?;
    Some(format!(
        "data:image/png;base64,{}",
        STANDARD.encode(&png_bytes)
    ))
}

fn find_best_exe_in_dir(install_location: &str) -> String {
    let root = Path::new(install_location);
    if !root.is_dir() {
        return String::new();
    }

    WalkDir::new(root)
        .max_depth(3)
        .follow_links(false)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .map(|e| e.path().to_path_buf())
        .filter(|p| {
            p.extension()
                .and_then(|s| s.to_str())
                .map(|s| s.eq_ignore_ascii_case("exe"))
                == Some(true)
        })
        .filter(|p| !is_ignored_exe(&p.to_string_lossy()))
        .max_by_key(|p| fs::metadata(p).map(|m| m.len()).unwrap_or(0))
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default()
}

pub fn extract_icon_data_url(
    display_icon: &str,
    executable_path: &str,
    install_location: &str,
) -> Option<String> {
    let (parsed_path, icon_idx) = parse_icon_spec(display_icon);

    let candidate_path =
        if !parsed_path.is_empty() && !is_ignored_exe(&parsed_path) && Path::new(&parsed_path).exists() {
            parsed_path
        } else if !executable_path.is_empty()
            && !is_ignored_exe(executable_path)
            && Path::new(executable_path).exists()
        {
            executable_path.to_string()
        } else if !install_location.is_empty() {
            let best = find_best_exe_in_dir(install_location);
            if !best.is_empty() {
                best
            } else if !parsed_path.is_empty() && Path::new(&parsed_path).exists() {
                parsed_path
            } else {
                String::new()
            }
        } else {
            String::new()
        };

    if candidate_path.is_empty() {
        return None;
    }

    let p = Path::new(&candidate_path);
    if !p.exists() {
        return None;
    }

    if p.extension()
        .and_then(|s| s.to_str())
        .map(|s| s.eq_ignore_ascii_case("ico"))
        == Some(true)
    {
        if let Ok(bytes) = fs::read(p) {
            if !bytes.is_empty() && bytes.len() < 512 * 1024 {
                return Some(format!(
                    "data:image/x-icon;base64,{}",
                    STANDARD.encode(&bytes)
                ));
            }
        }
    }

    let wide = to_wide(&candidate_path);
    unsafe {
        let mut large_icon: HICON = std::ptr::null_mut();
        let count = ExtractIconExW(
            wide.as_ptr(),
            icon_idx,
            &mut large_icon,
            std::ptr::null_mut(),
            1,
        );
        if count > 0 && !large_icon.is_null() {
            let out = hicon_to_png_data_url(large_icon);
            DestroyIcon(large_icon);
            return out;
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_system_exe_icon() {
        let res = extract_icon_data_url("C:\\Windows\\explorer.exe,0", "", "");
        assert!(res.is_some(), "Expected icon data URL for explorer.exe");
        assert!(res.unwrap().starts_with("data:image/png;base64,"));
    }
}
