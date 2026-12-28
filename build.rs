fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/fudaastra.manifest");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") { return; }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/icon.ico");
    res.set("ProductName", "FudaAstra");
    res.set("FileDescription", "FudaAstra");
    res.set("CompanyName", "luis1eng");
    res.set("LegalCopyright", "Copyright (C) 2026 luis1eng. GPL-3.0");
    res.set_manifest(include_str!("assets/fudaastra.manifest"));
    if let Err(e) = res.compile() { println!("cargo:warning=Could not add the icon: {e}"); }
}
