use std::{env, fs, io::Write, path::Path};

fn main() {
    println!("cargo:rerun-if-changed=assets/libmpv-2.dll");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");

    // Pack the video engine (libmpv) into the exe so it ships as ONE file.
    // runtime.rs unpacks it to %LOCALAPPDATA% on first launch.
    let src = Path::new("assets/libmpv-2.dll");
    let data = fs::read(src).expect(
        "assets/libmpv-2.dll is missing. The GitHub workflow downloads it before building.",
    );
    let mut enc = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::new(6));
    enc.write_all(&data).expect("compress libmpv");
    let packed = enc.finish().expect("finish compression");
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("libmpv.gz");
    fs::write(out, packed).expect("write libmpv.gz");

    // Exe icon + version info (only when building on Windows)
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "BitPlay");
        res.set("FileDescription", "BitPlay Media Player");
        res.set("LegalCopyright", "BitPlay");
        res.compile().expect("compile Windows resources");
    }
}
