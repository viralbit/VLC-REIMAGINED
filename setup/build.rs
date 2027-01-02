fn main() {
    println!("cargo:rerun-if-changed=../assets/icon.ico");
    println!("cargo:rerun-if-changed=payload/BitPlay.exe");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../assets/icon.ico");
        res.set("ProductName", "BitPlay Setup");
        res.set("FileDescription", "BitPlay Setup");
        res.compile().expect("compile Windows resources");
    }
}
