use pdfcraft_automation::{Automation, Content};
use serde_json::{Value, json};
use std::path::Path;

const COMMANDS: &[&str] = &[
    "bookmark_add",
    "bookmark_list",
    "comment_add",
    "comment_edit",
    "comment_list",
    "comment_reply",
    "doc_hidden_info",
    "doc_info",
    "doc_protect",
    "doc_remove_hidden",
    "doc_unprotect",
    "edit_redo",
    "edit_undo",
    "form_fields",
    "form_fill",
    "ocr_recognize",
    "page_delete",
    "page_duplicate",
    "page_insert_blank",
    "page_insert_file",
    "page_move",
    "page_rotate",
    "redact_apply",
    "redact_clear",
    "redact_mark",
    "sign_document",
    "sign_list",
    "text_find",
];

pub fn catalogue() -> Result<String, String> {
    let list: Vec<_> = pdfcraft_automation::tools()
        .into_iter()
        .filter(|tool| COMMANDS.contains(&tool.name))
        .map(|tool| {
            json!({
                "tool": tool.name,
                "description": tool.description,
                "arguments": tool.input_schema,
            })
        })
        .collect();
    serde_json::to_string_pretty(&list).map_err(|error| error.to_string())
}

pub(crate) fn call(engine: &mut Automation, tool: &str, args: &Value) -> Result<Value, String> {
    let parts = engine
        .call(tool, args)
        .map_err(|e| format!("{tool}: {e}"))?;
    if let [Content::Json(result)] = parts.as_slice() {
        return Ok(result.clone());
    }
    Err(format!("{tool}: respons JSON tidak tersedia."))
}

pub fn run(input: &Path, output: &Path, recipe: Value) -> Result<String, String> {
    let input = input
        .to_str()
        .ok_or("Path PDF harus menggunakan Unicode.")?;
    let steps = recipe
        .get("steps")
        .and_then(Value::as_array)
        .filter(|steps| !steps.is_empty() && steps.len() <= 100)
        .ok_or("Skrip harus berisi antara 1 dan 100 langkah.")?;
    crate::pdf_ops::validate_input_file_size(Path::new(input))?;
    if output.try_exists().map_err(|e| e.to_string())? {
        return Err(format!("File tujuan sudah ada: {}", output.display()));
    }

    let staging = tempfile::tempdir().map_err(|e| e.to_string())?;
    let staged = staging.path().join("result.pdf");
    let mut engine = Automation::new();
    let mut open = json!({"path": input});
    if let Some(password) = recipe.get("password") {
        open["password"] = password.clone();
    }
    let doc = call(&mut engine, "doc_open", &open)?;
    let id = doc["doc"].as_u64().ok_or("Dokumen tidak terbuka.")?;
    let mut results = Vec::with_capacity(steps.len());
    let mut signed = false;
    for (index, step) in steps.iter().enumerate() {
        let tool = step
            .get("tool")
            .and_then(Value::as_str)
            .filter(|name| COMMANDS.contains(name))
            .ok_or_else(|| {
                format!(
                    "Alat pada langkah {} tidak didukung. Lihat --cli tools.",
                    index + 1
                )
            })?;
        let mut args = match step.get("args") {
            Some(Value::Object(args)) => args.clone(),
            Some(_) => {
                return Err(format!(
                    "Argumen langkah {} harus berupa objek JSON.",
                    index + 1
                ));
            }
            None => serde_json::Map::new(),
        };
        args.insert("doc".into(), id.into());
        if tool == "ocr_recognize" {
            install_ocr()?;
            args.insert("engine".into(), "ocrs".into());
            args.insert("output_mode".into(), "searchable".into());
        }
        if tool == "sign_document" {
            if index + 1 != steps.len() {
                return Err("Penandatanganan harus menjadi langkah terakhir.".into());
            }
            args.insert("out".into(), json!(staged));
            signed = true;
        }
        let result = call(&mut engine, tool, &Value::Object(args))?;
        results.push(json!({"tool": tool, "result": result}));
    }

    if !signed {
        call(&mut engine, "doc_save", &json!({"doc": id, "path": staged}))?;
    }
    crate::pdf_ops::publish_pdf(output, |target| {
        std::io::copy(&mut std::fs::File::open(&staged)?, target).map(|_| ())
    })?;
    serde_json::to_string_pretty(&json!({"output": output, "steps": results}))
        .map_err(|e| e.to_string())
}

pub fn ocr(input: &Path, output: &Path) -> Result<String, String> {
    run(input, output, json!({"steps": [{"tool": "ocr_recognize"}]}))
}

#[cfg(embedded_ocr)]
pub(crate) fn install_ocr() -> Result<(), String> {
    static INSTALLED: std::sync::OnceLock<Result<(), String>> = std::sync::OnceLock::new();
    INSTALLED
        .get_or_init(|| {
            let model = pdfcraft_ocr::Ocr::from_bytes(
                include_bytes!(concat!(env!("OUT_DIR"), "/text-detection.onnx")).to_vec(),
                include_bytes!(concat!(env!("OUT_DIR"), "/text-recognition.onnx")).to_vec(),
            )
            .map_err(|e| e.to_string())?;
            pdfcraft_engine::ocr::install(model);
            Ok(())
        })
        .clone()
}

#[cfg(not(embedded_ocr))]
pub(crate) fn install_ocr() -> Result<(), String> {
    Err("Model OCR tidak tertanam di build ini. Gunakan EXE dari GitHub Release atau set VITOPDF_OCR_MODELS saat build.".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_and_undo_are_saved_without_overwriting_source() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("source.pdf");
        let output = dir.path().join("result.pdf");
        crate::pdf_ops::create_sample_pdf(&input, 2, "Workbench").unwrap();
        let initial_file = std::fs::read(&input).unwrap();
        let steps = json!({"steps": [
            {"tool": "page_insert_blank", "args": {"at": 2}},
            {"tool": "edit_undo"},
            {"tool": "edit_redo"}
        ]});
        run(&input, &output, steps.clone()).unwrap();
        assert_eq!(crate::pdf_ops::get_pdf_info(&output).unwrap().page_count, 3);
        assert_eq!(std::fs::read(&input).unwrap(), initial_file);
        assert!(run(&input, &input, steps).is_err());
    }

    #[test]
    fn redaction_removes_searchable_text_and_passwords_survive_the_save() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("original.pdf");
        let redacted = dir.path().join("redacted.pdf");
        let protected = dir.path().join("protected.pdf");
        crate::pdf_ops::create_sample_pdf(&input, 1, "Confidential").unwrap();

        run(
            &input,
            &redacted,
            json!({"steps": [
                {"tool": "redact_mark", "args": {"find": "Confidential"}},
                {"tool": "redact_apply"}
            ]}),
        )
        .unwrap();
        assert!(
            crate::pdf_ops::search_pages(&redacted, "Confidential")
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            crate::pdf_ops::search_pages(&input, "Confidential")
                .unwrap()
                .len(),
            1
        );

        run(&redacted, &protected, json!({"steps": [
            {"tool": "doc_protect", "args": {"open_password": "test-passphrase", "compatibility": "aes-256"}}
        ]})).unwrap();
        let bytes = std::sync::Arc::new(std::fs::read(protected).unwrap());
        assert!(pdfcraft_cos::Document::open(bytes.clone()).is_err());
        assert!(pdfcraft_cos::Document::open_with_password(bytes, Some("test-passphrase")).is_ok());
    }

    #[test]
    fn saves_a_signed_pdf_without_rewriting_the_signed_revision() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("original.pdf");
        let output = dir.path().join("signed.pdf");
        let certificate = dir.path().join("fixture.p12");
        crate::pdf_ops::create_sample_pdf(&input, 1, "Signature").unwrap();

        let mut engine = Automation::new();
        call(&mut engine, "sign_id_create", &json!({
            "name": "VitoPDF Test", "key": "p256", "path": certificate, "password": "test-passphrase"
        })).unwrap();
        let editor_output = dir.path().join("editor-signed.pdf");
        let mut editor = crate::edit_session::EditSession::open(&input, None).unwrap();
        editor
            .sign_copy(&certificate, "test-passphrase", &editor_output)
            .unwrap();
        let opened = call(&mut engine, "doc_open", &json!({"path":editor_output})).unwrap();
        let signatures = call(&mut engine, "sign_list", &json!({"doc":opened["doc"]})).unwrap();
        assert_eq!(signatures["signed"], 1);
        run(&input, &output, json!({"steps": [
            {"tool": "sign_document", "args": {"id": certificate, "password": "test-passphrase", "page": 1}}
        ]})).unwrap();
        let opened = call(&mut engine, "doc_open", &json!({"path": output})).unwrap();
        let checked = call(&mut engine, "sign_list", &json!({"doc": opened["doc"]})).unwrap();
        assert_eq!(checked["signed"], 1);
        assert_eq!(checked["signatures"][0]["modification"], "none");
        assert_ne!(checked["signatures"][0]["status"], "invalid");
    }

    #[cfg(embedded_ocr)]
    #[test]
    fn embedded_models_recognize_a_scanned_page() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("original.pdf");
        let scan = dir.path().join("scan.pdf");
        let png = dir.path().join("page.png");
        let output = dir.path().join("searchable.pdf");
        crate::pdf_ops::create_sample_pdf(&input, 1, "INVOICE SAMPLE").unwrap();
        let raster = crate::preview::render_page(&input, 1, 1800).unwrap();
        image::save_buffer(
            &png,
            &raster.rgba,
            u32::from(raster.width),
            u32::from(raster.height),
            image::ColorType::Rgba8,
        )
        .unwrap();
        crate::pdf_ops::images_to_pdf(
            &[png],
            crate::pdf_ops::ImagePageSize::A4Portrait,
            0.0,
            &scan,
        )
        .unwrap();
        assert!(
            crate::pdf_ops::search_pages(&scan, "invoice")
                .unwrap()
                .is_empty()
        );
        ocr(&scan, &output).unwrap();
        assert_eq!(
            crate::pdf_ops::search_pages(&output, "invoice")
                .unwrap()
                .len(),
            1
        );
    }
}
