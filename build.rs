use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=Cargo.toml");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let ico_path = out_dir.join("app.ico");
    let rc_path = out_dir.join("app.rc");
    let res_path = out_dir.join("app.res");

    let ico_bytes = generate_app_ico(&[16, 24, 32, 48, 64]);
    fs::write(&ico_path, ico_bytes).expect("Failed to write app.ico");

    let version = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "1.0.0".to_string());
    let (major, minor, patch) = parse_version(&version);
    let rc_content = format!(
        r#"1 ICON "app.ico"

1 VERSIONINFO
FILEVERSION {major},{minor},{patch},0
PRODUCTVERSION {major},{minor},{patch},0
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904b0"
        BEGIN
            VALUE "FileDescription", "WinSettingsTray - Windows Settings Tray Launcher"
            VALUE "FileVersion", "{major}.{minor}.{patch}.0"
            VALUE "InternalName", "WinSettingsTray"
            VALUE "OriginalFilename", "WinSettingsTray.exe"
            VALUE "ProductName", "WinSettingsTray"
            VALUE "ProductVersion", "{major}.{minor}.{patch}.0"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x0409, 1200
    END
END
"#
    );
    fs::write(&rc_path, rc_content).expect("Failed to write app.rc");

    if let Some(rc_exe) = find_rc_exe() {
        let status = Command::new(&rc_exe)
            .args(["/nologo", "/fo"])
            .arg(&res_path)
            .arg(&rc_path)
            .current_dir(&out_dir)
            .status();

        if let Ok(s) = status {
            if s.success() && res_path.is_file() {
                println!("cargo:rustc-link-arg-bins={}", res_path.display());
            }
        }
    }
}

fn parse_version(v: &str) -> (u16, u16, u16) {
    let mut parts = v.split('.').map(|p| p.parse::<u16>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

fn find_rc_exe() -> Option<PathBuf> {
    if Command::new("rc.exe").arg("/?").output().is_ok() {
        return Some(PathBuf::from("rc.exe"));
    }

    let arch = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("x86") => "x86",
        Ok("aarch64") => "arm64",
        _ => "x64",
    };

    let pf86 = env::var_os("ProgramFiles(x86)").or_else(|| env::var_os("ProgramFiles"))?;
    let kits_bin = PathBuf::from(pf86).join("Windows Kits").join("10").join("bin");
    if !kits_bin.is_dir() {
        return None;
    }

    let mut version_dirs: Vec<PathBuf> = fs::read_dir(&kits_bin)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.is_dir()
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|s| s.starts_with("10."))
                    .unwrap_or(false)
        })
        .collect();
    version_dirs.sort();
    version_dirs.reverse();

    for dir in version_dirs {
        let candidate = dir.join(arch).join("rc.exe");
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    let fallback = kits_bin.join(arch).join("rc.exe");
    if fallback.is_file() {
        return Some(fallback);
    }
    None
}

/// Generates a multi-resolution 32-bit BGRA Windows .ico file with a monochrome gear emblem.
fn generate_app_ico(sizes: &[u32]) -> Vec<u8> {
    let mut images: Vec<(u32, Vec<u8>)> = Vec::with_capacity(sizes.len());
    for &sz in sizes {
        images.push((sz, build_ico_dib(sz)));
    }

    let count = images.len() as u16;
    let mut out = Vec::new();
    // ICONDIR header
    out.extend_from_slice(&0u16.to_le_bytes()); // reserved
    out.extend_from_slice(&1u16.to_le_bytes()); // type: 1 = ICO
    out.extend_from_slice(&count.to_le_bytes());

    let mut offset = 6u32 + (images.len() as u32) * 16u32;
    for (sz, data) in &images {
        let dim = if *sz >= 256 { 0u8 } else { *sz as u8 };
        out.push(dim); // width
        out.push(dim); // height
        out.push(0); // color count
        out.push(0); // reserved
        out.extend_from_slice(&1u16.to_le_bytes()); // planes
        out.extend_from_slice(&32u16.to_le_bytes()); // bpp
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }

    for (_, data) in images {
        out.extend_from_slice(&data);
    }
    out
}

fn build_ico_dib(sz: u32) -> Vec<u8> {
    let mask_stride = ((sz + 31) / 32) * 4;
    let mask_size = mask_stride * sz;
    let pixel_size = sz * sz * 4;
    let mut buf = Vec::with_capacity(40 + (pixel_size + mask_size) as usize);

    // BITMAPINFOHEADER (height is doubled to include AND mask)
    buf.extend_from_slice(&40u32.to_le_bytes());
    buf.extend_from_slice(&(sz as i32).to_le_bytes());
    buf.extend_from_slice(&((sz * 2) as i32).to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&32u16.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    buf.extend_from_slice(&(pixel_size + mask_size).to_le_bytes());
    buf.extend_from_slice(&0i32.to_le_bytes());
    buf.extend_from_slice(&0i32.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());

    // Bottom-up BGRA pixels with 4x4 supersampling
    let s = sz as f32;
    for y_inv in 0..sz {
        let y = (sz - 1 - y_inv) as f32;
        for x_i in 0..sz {
            let x = x_i as f32;
            let mut r_acc = 0.0f32;
            let mut g_acc = 0.0f32;
            let mut b_acc = 0.0f32;
            let mut a_acc = 0.0f32;

            for sy in 0..4 {
                for sx in 0..4 {
                    let nx = (x + (sx as f32 + 0.5) / 4.0) / s - 0.5;
                    let ny = (y + (sy as f32 + 0.5) / 4.0) / s - 0.5;
                    let (r, g, b, a) = sample_icon_pixel(nx, ny);
                    r_acc += r * a;
                    g_acc += g * a;
                    b_acc += b * a;
                    a_acc += a;
                }
            }

            let a = (a_acc / 16.0).clamp(0.0, 1.0);
            let (r, g, b) = if a_acc > 0.0 {
                (
                    (r_acc / a_acc).clamp(0.0, 1.0),
                    (g_acc / a_acc).clamp(0.0, 1.0),
                    (b_acc / a_acc).clamp(0.0, 1.0),
                )
            } else {
                (0.0, 0.0, 0.0)
            };

            buf.push((b * 255.0).round() as u8);
            buf.push((g * 255.0).round() as u8);
            buf.push((r * 255.0).round() as u8);
            buf.push((a * 255.0).round() as u8);
        }
    }

    // AND mask (all 0 because 32-bit alpha channel controls transparency)
    buf.resize(buf.len() + mask_size as usize, 0u8);
    buf
}

fn sample_icon_pixel(nx: f32, ny: f32) -> (f32, f32, f32, f32) {
    // Rounded dark square backdrop (#1e1f22) with subtle border (#3a3d44) and white gear (#ffffff)
    let half = 0.44;
    let radius = 0.14;
    let qx = nx.abs() - (half - radius);
    let qy = ny.abs() - (half - radius);
    let sd_box = (qx.max(0.0).hypot(qy.max(0.0))) + qx.max(qy).min(0.0) - radius;

    if sd_box > 0.0 {
        return (0.0, 0.0, 0.0, 0.0);
    }

    let dist = nx.hypot(ny);
    let angle = ny.atan2(nx);
    let tooth = (angle * 8.0).cos();
    let outer_r = 0.255 + 0.065 * (tooth * 3.0).clamp(-1.0, 1.0) * 0.5 + 0.0325;
    let inner_r = 0.115;

    if dist <= outer_r && dist >= inner_r {
        return (1.0, 1.0, 1.0, 1.0);
    }

    // Subtle light border on the dark badge
    if sd_box > -0.025 {
        return (0.24, 0.25, 0.28, 1.0);
    }

    (0.118, 0.122, 0.133, 1.0)
}
