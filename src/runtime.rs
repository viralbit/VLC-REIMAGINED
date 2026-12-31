//! The video engine (libmpv-2.dll) is compressed inside the exe.
//! On first launch it is unpacked to %LOCALAPPDATA%\BitPlay\runtime and loaded from there.

use flate2::read::GzDecoder;
use std::{fs, io, path::PathBuf};

static LIBMPV_GZ: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/libmpv.gz"));

pub fn libmpv_path() -> Result<PathBuf, String> {
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("TEMP"))
        .ok_or_else(|| "no writable app data folder found".to_string())?;
    let dir = PathBuf::from(base).join("BitPlay").join("runtime");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    // File name changes whenever the embedded engine changes, so updates re-extract.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in LIBMPV_GZ.iter().step_by(4099) {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    let name = format!("libmpv-{:x}-{}.dll", h, LIBMPV_GZ.len());
    let target = dir.join(&name);
    if target.exists() {
        return Ok(target);
    }

    let part = dir.join(format!("{name}.part"));
    {
        let mut out = fs::File::create(&part).map_err(|e| e.to_string())?;
        let mut dec = GzDecoder::new(LIBMPV_GZ);
        io::copy(&mut dec, &mut out).map_err(|e| e.to_string())?;
    }
    if fs::rename(&part, &target).is_err() && !target.exists() {
        return Err("could not finish unpacking the video engine".into());
    }
    let _ = fs::remove_file(&part);

    // Remove engines left behind by older versions.
    if let Ok(rd) = fs::read_dir(&dir) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if n.starts_with("libmpv-") && n != name {
                let _ = fs::remove_file(e.path());
            }
        }
    }
    Ok(target)
}
