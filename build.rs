fn main() {
    println!("cargo:rustc-check-cfg=cfg(embedded_ocr)");
    println!("cargo:rerun-if-env-changed=VITOPDF_OCR_MODELS");
    if let Some(source) = std::env::var_os("VITOPDF_OCR_MODELS") {
        let directory = std::path::PathBuf::from(source);
        let output = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
        for name in ["text-detection.onnx", "text-recognition.onnx"] {
            let file = directory.join(name);
            println!("cargo:rerun-if-changed={}", file.display());
            std::fs::copy(&file, output.join(name))
                .unwrap_or_else(|e| panic!("Cannot embed {}: {e}", file.display()));
        }
        println!("cargo:rustc-cfg=embedded_ocr");
    }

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
