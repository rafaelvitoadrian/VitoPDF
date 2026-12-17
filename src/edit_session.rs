mod export;
use crate::preview::Raster;
use crate::workbench::call;
use pdfcraft_automation::Automation;
use pdfcraft_engine::DocId;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, Copy, Default, PartialEq)]
pub enum Inspector {
    #[default]
    Pages,
    Text,
    Comments,
    Forms,
    Bookmarks,
    Search,
    Protect,
    Ocr,
    Sign,
    Markup,
    Export,
    Redact,
}

pub enum Change {
    MoveTo(usize, usize),
    Mark(&'static str, String),
    Ink(Vec<Vec<[f32; 2]>>),
    Signature(PathBuf, [f32; 4]),
    Redact(String),
    Rotate(i32),
    Move(i32),
    Delete,
    Blank,
    Duplicate,
    Ocr,
    Bookmark(String),
    Protect(String),
    Insert(PathBuf),
    EditText {
        paragraph: u64,
        text: String,
    },
    AddText {
        at: [f32; 2],
        text: String,
        size: f32,
    },
    Note {
        at: [f32; 2],
        text: String,
    },
    DeleteNote(u64),
    Fill {
        name: String,
        value: Value,
    },
    Undo,
    Redo,
}

pub struct View {
    pub count: usize,
    pub page: usize,
    pub size: [f32; 2],
    pub dirty: bool,
    pub undo: bool,
    pub redo: bool,
    pub read_only: Option<String>,
    pub detail: Result<Arc<[Value]>, String>,
    pub raster: Option<Result<Raster, String>>,
}

pub struct EditSession {
    engine: Automation,
    id: DocId,
    page: usize,
    dirty: bool,
    matches: Vec<Value>,
}

impl EditSession {
    pub fn open(path: &Path, password: Option<&str>) -> Result<Self, String> {
        crate::pdf_ops::validate_input_file_size(path)?;
        let path = path.to_str().ok_or("Nama file harus berupa Unicode.")?;
        let mut engine = Automation::new();
        let mut args = json!({"path": path});
        if let Some(password) = password {
            args["password"] = json!(password);
        }
        let opened = call(&mut engine, "doc_open", &args)?;
        let id = DocId(opened["doc"].as_u64().ok_or("Dokumen tidak terbuka.")?);
        if opened["pages"].as_u64() == Some(0) {
            return Err("PDF tidak berisi halaman.".into());
        }
        Ok(Self {
            engine,
            id,
            page: 1,
            dirty: false,
            matches: vec![],
        })
    }

    fn doc(&self) -> Result<&pdfcraft_engine::Document, String> {
        self.engine
            .session()
            .get(self.id)
            .ok_or_else(|| "Dokumen telah ditutup.".into())
    }

    pub fn set_page(&mut self, page: usize) -> Result<(), String> {
        self.page = page.clamp(1, self.doc()?.info.pages.len().max(1));
        Ok(())
    }

    fn command(&mut self, tool: &str, mut args: Value) -> Result<Value, String> {
        args["doc"] = json!(self.id.0);
        call(&mut self.engine, tool, &args)
    }

    pub fn search(&mut self, query: &str) -> Result<bool, String> {
        let mut result = self.command(
            "text_find",
            json!({"query":query,"limit":200,"stop_at_limit":true}),
        )?;
        self.matches = result["matches"]
            .take()
            .as_array()
            .cloned()
            .unwrap_or_default();
        Ok(result["complete"].as_bool().unwrap_or(false))
    }

    pub fn change(&mut self, change: Change) -> Result<(), String> {
        let page = self.page;
        let count = self.doc()?.info.pages.len();
        let width = self.doc()?.info.pages[page - 1].width;
        let (tool, args, next) = match change {
            Change::MoveTo(from, to)
                if from != to && (1..=count).contains(&from) && (1..=count).contains(&to) =>
            {
                (
                    "page_move",
                    json!({"pages":[from],"to":if from<to {to+1}else{to}}),
                    to,
                )
            }
            Change::MoveTo(..) => return Err("Urutan halaman tidak valid.".into()),
            Change::Mark(kind, find) => (
                "comment_add",
                json!({"page":page,"type":kind,"find":find,"all":true}),
                page,
            ),
            Change::Ink(strokes) => (
                "comment_add",
                json!({"page":page,"type":"ink","strokes":strokes,"color":"black"}),
                page,
            ),
            Change::Signature(path, rect) => {
                crate::pdf_ops::validate_input_file_size(&path)?;
                (
                    "page_add_image",
                    json!({"page":page,"path":path,"rect":rect}),
                    page,
                )
            }
            Change::Redact(find) => {
                if self.doc()?.is_signed() {
                    return Err("Redaksi memerlukan PDF tanpa tanda tangan digital.".into());
                }
                if find.trim().is_empty() {
                    return Err("Masukkan teks untuk dihapus.".into());
                }
                let hits = self.command("text_find", json!({"query":find,"limit":1}))?;
                if hits["count"] == 0 {
                    return Err("Teks tidak ditemukan.".into());
                }
                self.command("redact_mark", json!({"find":find}))?;
                self.dirty = true;
                ("redact_apply", json!({}), page)
            }
            Change::Rotate(degrees) => (
                "page_rotate",
                json!({"pages":[page],"degrees":degrees}),
                page,
            ),
            Change::Move(-1) if page > 1 => {
                ("page_move", json!({"pages":[page],"to":page - 1}), page - 1)
            }
            Change::Move(1) if page < count => {
                ("page_move", json!({"pages":[page],"to":page + 2}), page + 1)
            }
            Change::Move(_) => return Err("Halaman sudah berada di batas dokumen.".into()),
            Change::Delete if count > 1 => ("page_delete", json!({"pages":[page]}), page),
            Change::Delete => return Err("Sisakan minimal satu halaman.".into()),
            Change::Ocr => {
                crate::workbench::install_ocr()?;
                (
                    "ocr_recognize",
                    json!({"engine":"ocrs","output_mode":"searchable","pages":[page]}),
                    page,
                )
            }
            Change::Duplicate => ("page_duplicate", json!({"pages":[page]}), page + 1),
            Change::Bookmark(title) => ("bookmark_add", json!({"page":page,"title":title}), page),
            Change::Protect(password) => ("doc_protect", json!({"open_password":password}), page),
            Change::Blank => ("page_insert_blank", json!({"at": page + 1}), page + 1),
            Change::Insert(path) => {
                crate::pdf_ops::validate_input_file_size(&path)?;
                let path = path.to_str().ok_or("Nama file harus berupa Unicode.")?;
                (
                    "page_insert_file",
                    json!({"path": path, "at": page + 1}),
                    page + 1,
                )
            }
            Change::EditText { paragraph, text } => (
                "text_edit",
                json!({"page":page,"paragraph":paragraph,"text":text}),
                page,
            ),
            Change::AddText { at, text, size } => (
                "page_add_text",
                json!({"page":page,"at":at,"text":text,"size":size,"width":(width - at[0]).clamp(1.0, 260.0)}),
                page,
            ),
            Change::Note { at, text } => (
                "comment_add",
                json!({"page":page,"type":"note","at":at,"contents":text}),
                page,
            ),
            Change::DeleteNote(index) => {
                ("comment_delete", json!({"page":page,"index":index}), page)
            }
            Change::Fill { name, value } => ("form_fill", json!({"values":{(name):value}}), page),
            Change::Undo => ("edit_undo", json!({}), page),
            Change::Redo => ("edit_redo", json!({}), page),
        };
        self.command(tool, args)?;
        self.matches.clear();
        self.dirty = true;
        self.set_page(next)
    }

    pub fn sign_copy(
        &mut self,
        certificate: &Path,
        password: &str,
        output: &Path,
    ) -> Result<(), String> {
        let staging = tempfile::tempdir().map_err(|e| e.to_string())?;
        let staged = staging.path().join("signed.pdf");
        self.command(
            "sign_document",
            json!({"id":certificate,"password":password,"page":self.page,"out":staged}),
        )?;
        crate::pdf_ops::publish_pdf(output, |file| {
            std::io::copy(&mut std::fs::File::open(&staged)?, file).map(|_| ())
        })
        .map(|_| ())
    }

    pub fn save(&mut self, output: &Path) -> Result<(), String> {
        let session = self.engine.session();
        let bytes = if self.doc()?.is_signed() {
            session.save_bytes(self.id)
        } else {
            session.save_full_bytes(self.id)
        }
        .map_err(|e| e.to_string())?;
        session
            .check_save(self.id, &bytes)
            .map_err(|e| e.to_string())?;
        crate::pdf_ops::publish_pdf(output, |file| std::io::Write::write_all(file, &bytes))?;
        self.dirty = false;
        Ok(())
    }

    pub fn view(&mut self, tab: Inspector, render: bool) -> Result<View, String> {
        let doc = self.doc()?;
        let page_info = doc
            .info
            .pages
            .get(self.page - 1)
            .ok_or("Halaman tidak tersedia.")?;
        let size = [page_info.width, page_info.height];
        let mut result = View {
            count: doc.info.pages.len(),
            page: self.page,
            size,
            dirty: self.dirty,
            undo: doc.can_undo().is_some(),
            redo: doc.can_redo().is_some(),
            read_only: doc.read_only_reason.clone(),
            detail: Ok(Arc::from([])),
            raster: None,
        };
        let page = self.page;
        result.detail = match tab {
            Inspector::Markup
            | Inspector::Export
            | Inspector::Redact
            | Inspector::Pages
            | Inspector::Protect
            | Inspector::Ocr
            | Inspector::Sign => Ok(Vec::new()),
            Inspector::Bookmarks => self.detail("bookmark_list", "bookmarks", json!({})),
            Inspector::Search => Ok(self.matches.clone()),
            Inspector::Text => self.detail("text_paragraphs", "paragraphs", json!({"page":page})),
            Inspector::Comments => self.detail("comment_list", "comments", json!({"page":page})),
            Inspector::Forms => {
                self.detail("form_fields", "fields", json!({}))
                    .map(|mut fields| {
                        fields.retain(|field| {
                            field["page"].as_u64().is_none_or(|n| n == page as u64)
                        });
                        fields
                    })
            }
        }
        .map(Arc::from);
        if render {
            result.raster = Some(self.raster(page, 1100.));
        }
        Ok(result)
    }

    fn detail(&mut self, tool: &str, key: &str, args: Value) -> Result<Vec<Value>, String> {
        let mut value = self.command(tool, args)?;
        Ok(value[key].take().as_array().cloned().unwrap_or_default())
    }

    pub fn raster(&mut self, page: usize, edge: f32) -> Result<Raster, String> {
        let info = self
            .doc()?
            .info
            .pages
            .get(page.saturating_sub(1))
            .ok_or("Halaman tidak ada.")?;
        let size = [info.width, info.height];
        // Request raw pixels from the session's renderer instead of encoding
        // a PNG and immediately decoding it on every page or thumbnail request.
        let scale = (edge / size[0].max(size[1])).min(300. / 72.);
        let (w, h, pixels) = self
            .engine
            .render_pixels(self.id.0, page, scale)
            .map_err(|e| e.to_string())?;
        let width = u16::try_from(w).map_err(|e| e.to_string())?;
        let height = u16::try_from(h).map_err(|e| e.to_string())?;
        if width == 0 || height == 0 || pixels.len() != width as usize * height as usize * 4 {
            return Err("Ukuran pratinjau tidak valid.".into());
        }
        Ok(Raster {
            width,
            height,
            rgba: pixels.to_vec(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn document_exports_marks_and_redaction() {
        let d = tempfile::tempdir().unwrap();
        let path = d.path().join("original.pdf");
        crate::pdf_ops::create_sample_pdf(&path, 3, "Sensitive").unwrap();
        let mut doc = EditSession::open(&path, None).unwrap();
        doc.change(Change::MoveTo(1, 3)).unwrap();
        assert_eq!(doc.page, 3);
        for ext in ["docx", "xlsx", "png"] {
            let out = d.path().join(format!("page.{ext}"));
            doc.export(&out).unwrap();
            assert!(doc.export(&out).is_err());
            let bytes = std::fs::read(out).unwrap();
            assert!(if ext == "png" {
                bytes.starts_with(b"\x89PNG")
            } else {
                bytes.starts_with(b"PK")
            });
        }
        doc.change(Change::Signature(
            d.path().join("page.png"),
            [30., 100., 120., 155.],
        ))
        .unwrap();
        for kind in ["highlight", "underline", "strikeout"] {
            doc.change(Change::Mark(kind, "Sensitive".into())).unwrap();
        }
        doc.change(Change::Ink(vec![vec![[30., 80.], [70., 90.], [65., 72.]]]))
            .unwrap();
        assert!(
            doc.view(Inspector::Comments, false)
                .unwrap()
                .detail
                .unwrap()
                .len()
                >= 4
        );
        doc.change(Change::Redact("Sensitive".into())).unwrap();
        let out = d.path().join("clean.pdf");
        doc.save(&out).unwrap();
        let mut saved = EditSession::open(&out, None).unwrap();
        saved.search("Sensitive").unwrap();
        assert!(saved.matches.is_empty());
    }

    #[test]
    fn duplicate_search_bookmark_and_encrypt() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("doc.pdf");
        let output = dir.path().join("protected.pdf");
        crate::pdf_ops::create_sample_pdf(&input, 1, "Original").unwrap();
        let mut editor = EditSession::open(&input, None).unwrap();
        editor.change(Change::Duplicate).unwrap();
        assert_eq!(editor.view(Inspector::Pages, false).unwrap().count, 2);
        editor.change(Change::Bookmark("Salinan".into())).unwrap();
        assert_eq!(
            editor
                .view(Inspector::Bookmarks, false)
                .unwrap()
                .detail
                .unwrap()[0]["page"],
            2
        );
        editor.search("Original").unwrap();
        assert_eq!(
            editor
                .view(Inspector::Search, false)
                .unwrap()
                .detail
                .unwrap()
                .len(),
            2
        );
        editor
            .change(Change::Protect("example-secret".into()))
            .unwrap();
        editor.save(&output).unwrap();
        assert!(EditSession::open(&output, None).is_err());
        assert!(EditSession::open(&output, Some("example-secret")).is_ok());
    }

    #[test]
    fn editing_text_notes_forms_and_save_as_keep_the_source() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("source.pdf");
        let output = dir.path().join("result.pdf");
        crate::pdf_ops::create_sample_pdf(&input, 1, "Original").unwrap();
        crate::pdf_ops::tests::add_document_structure(&input);
        let original = std::fs::read(&input).unwrap();
        let mut editor = EditSession::open(&input, None).unwrap();
        let view = editor.view(Inspector::Text, true).unwrap();
        assert!(view.raster.unwrap().is_ok());
        let id = view.detail.unwrap()[0]["paragraph"].as_u64().unwrap();
        editor
            .change(Change::EditText {
                paragraph: id,
                text: "Revised".into(),
            })
            .unwrap();
        editor
            .change(Change::AddText {
                at: [72.0, 380.0],
                text: "New content".into(),
                size: 14.0,
            })
            .unwrap();
        editor
            .change(Change::Note {
                at: [80.0, 90.0],
                text: "Review note".into(),
            })
            .unwrap();
        assert!(
            editor
                .view(Inspector::Comments, false)
                .unwrap()
                .detail
                .unwrap()
                .iter()
                .any(|comment| comment["contents"] == "Review note")
        );
        let fields = editor
            .view(Inspector::Forms, false)
            .unwrap()
            .detail
            .unwrap();
        let name = fields[0]["name"].as_str().unwrap().to_owned();
        editor
            .change(Change::Fill {
                name,
                value: json!("Edited field"),
            })
            .unwrap();
        assert_eq!(
            editor
                .view(Inspector::Forms, false)
                .unwrap()
                .detail
                .unwrap()[0]["value"],
            "Edited field"
        );
        assert!(editor.save(&input).is_err());
        assert!(editor.view(Inspector::Pages, false).unwrap().dirty);
        editor.save(&output).unwrap();
        assert!(!editor.view(Inspector::Pages, false).unwrap().dirty);
        assert_eq!(std::fs::read(input).unwrap(), original);
        let text = lopdf::Document::load(output)
            .unwrap()
            .extract_text(&[1])
            .unwrap();
        assert!(
            text.contains("Revised") && text.contains("New content"),
            "{text}"
        );
    }

    #[test]
    fn page_tools_use_the_working_revision_and_support_undo_redo() {
        let dir = tempfile::tempdir().unwrap();
        let input = dir.path().join("source.pdf");
        let insert = dir.path().join("insert.pdf");
        let output = dir.path().join("edited.pdf");
        crate::pdf_ops::create_sample_pdf(&input, 2, "Original").unwrap();
        crate::pdf_ops::create_sample_pdf(&insert, 1, "Inserted source").unwrap();
        let mut editor = EditSession::open(&input, None).unwrap();
        editor.change(Change::Rotate(90)).unwrap();
        assert!(editor.view(Inspector::Pages, false).unwrap().size[0] > 800.0);
        editor.change(Change::Move(1)).unwrap();
        assert_eq!(editor.page, 2);
        editor.change(Change::Move(-1)).unwrap();
        assert_eq!(editor.page, 1);
        editor.change(Change::Blank).unwrap();
        assert_eq!(editor.view(Inspector::Pages, false).unwrap().count, 3);
        editor.change(Change::Undo).unwrap();
        assert_eq!(editor.view(Inspector::Pages, false).unwrap().count, 2);
        editor.change(Change::Redo).unwrap();
        editor.set_page(2).unwrap();
        editor.change(Change::Delete).unwrap();
        editor.set_page(1).unwrap();
        editor.change(Change::Insert(insert)).unwrap();
        editor.save(&output).unwrap();
        let result = lopdf::Document::load(output).unwrap();
        assert_eq!(result.get_pages().len(), 3);
        assert!(
            result
                .extract_text(&[2])
                .unwrap()
                .contains("Inserted source")
        );
    }
}
