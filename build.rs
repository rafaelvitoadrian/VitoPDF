fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/vitopdf.ico");
        println!("cargo:rerun-if-changed=assets/vitopdf.manifest");

        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/vitopdf.ico");
        res.set_manifest_file("assets/vitopdf.manifest");
        res.set("ProductName", "VitoPDF");
        res.set("FileDescription", "VitoPDF - Studio PDF Offline");
        res.set("CompanyName", "Rafael Vito Adrian");
        res.set("LegalCopyright", "Copyright (c) 2026 Rafael Vito Adrian");
        res.set("OriginalFilename", "vitopdf.exe");
        res.set("InternalName", "vitopdf");
        if let Err(err) = res.compile() {
            panic!("Failed to compile Windows resources: {err}");
        }
    }
}
