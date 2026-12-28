//! CSV and XLSX export of one table block, built from the same page JSON the screen shows.
//! Reading only: export is never gated by the licence.

use crate::cabook::service::PageQuery;
use crate::data_io::csv::write_csv_row;
use crate::data_io::formula::neutralize_cell;
use crate::data_io::xlsx::generate_xlsx;
use crate::error::CafError;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::Cursor;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Csv,
    Xlsx,
}

/// What the print screen asks for.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Request {
    pub book: String,
    pub query: PageQuery,
    pub block: String,
    pub path: String,
    pub format: Format,
    pub lang: String,
}

fn invalid(message: &str) -> CafError {
    CafError::generic(message.to_owned())
}

/// The label in the given language, falling back to any language present.
fn label(value: Option<&Value>, lang: &str) -> String {
    match value {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Object(map)) => map
            .get(lang)
            .or_else(|| map.values().next())
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned(),
        _ => String::new(),
    }
}

fn find_by<'a>(list: Option<&'a Value>, key: &str, wanted: &str) -> Option<&'a Value> {
    list?
        .as_array()?
        .iter()
        .find(|v| v.get(key).and_then(Value::as_str) == Some(wanted))
}

/// Numbers stay as typed (a minus sign is not a formula); everything else is neutralised.
fn cell(view: &Value, column: &Value, value: Option<&Value>, lang: &str) -> String {
    let kind = column
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let one = |v: &Value| -> String {
        let Some(text) = v.as_str() else {
            return match v {
                Value::Null => String::new(),
                other => other.to_string(),
            };
        };
        let named = find_by(column.get("options"), "key", text)
            .map(|o| label(o.get("label"), lang))
            .or_else(|| {
                find_by(view.get("people"), "id", text).map(|p| label(p.get("name"), lang))
            });
        match named {
            Some(name) => neutralize_cell(&name).into_owned(),
            None if matches!(kind, "money" | "number" | "percent" | "rating") => text.to_owned(),
            None => neutralize_cell(text).into_owned(),
        }
    };
    match value {
        Some(Value::Array(items)) => items.iter().map(one).collect::<Vec<_>>().join(", "),
        Some(v) => one(v),
        None => String::new(),
    }
}

/// The bytes of one table of a page, in the requested format.
pub fn table(view: &Value, block: &str, format: Format, lang: &str) -> Result<Vec<u8>, CafError> {
    let block = find_by(view.get("blocks"), "ref", block)
        .filter(|b| b.get("type").and_then(Value::as_str) == Some("table"))
        .ok_or_else(|| invalid("that table is not on this page"))?;
    let columns = block
        .get("columns")
        .and_then(Value::as_array)
        .ok_or_else(|| invalid("the table has no columns"))?;
    let headers: Vec<String> = columns
        .iter()
        .map(|c| neutralize_cell(&label(c.get("label"), lang)).into_owned())
        .collect();
    let rows: Vec<Vec<String>> = block
        .get("rows")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|row| {
            columns
                .iter()
                .map(|column| {
                    let key = column
                        .get("key")
                        .and_then(Value::as_str)
                        .unwrap_or_default();
                    let value = row.get("values").and_then(|v| v.get(key));
                    cell(view, column, value, lang)
                })
                .collect()
        })
        .collect();
    let headers: Vec<&str> = headers.iter().map(String::as_str).collect();
    let mut out = Cursor::new(Vec::new());
    match format {
        Format::Csv => {
            // The byte order mark makes Excel read UTF-8.
            out.get_mut().extend_from_slice("\u{feff}".as_bytes());
            out.set_position(out.get_ref().len() as u64);
            write_csv_row(&mut out, &headers, false)?;
            for row in &rows {
                let row: Vec<&str> = row.iter().map(String::as_str).collect();
                write_csv_row(&mut out, &row, false)?;
            }
        }
        Format::Xlsx => generate_xlsx(&mut out, &headers, &rows, false)?,
    }
    Ok(out.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn view() -> Value {
        json!({
            "people": [{"id": "p1", "name": "Aisyah"}],
            "blocks": [{
                "ref": "kas.tabel",
                "type": "table",
                "columns": [
                    {"key": "what", "type": "text", "label": {"id": "Uraian"}},
                    {"key": "who", "type": "person", "label": {"id": "Siapa"}},
                    {"key": "sum", "type": "money", "label": {"id": "Jumlah"}},
                ],
                "rows": [{"id": "r1", "values": {"what": "=1+1, \"x\"", "who": "p1", "sum": "-5000"}}],
            }],
        })
    }

    #[test]
    fn csv_keeps_numbers_and_disarms_formulas() {
        let bytes = table(&view(), "kas.tabel", Format::Csv, "id").expect("csv");
        let text = String::from_utf8(bytes).expect("utf-8");
        let mut lines = text.trim_start_matches('\u{feff}').lines();
        assert_eq!(lines.next(), Some("Uraian,Siapa,Jumlah"));
        let row = lines.next().expect("a row");
        assert!(row.starts_with("\"'=1+1, \"\"x\"\"\""), "{row}");
        assert!(row.ends_with(",Aisyah,-5000"), "{row}");
    }

    #[test]
    fn xlsx_is_a_zip_and_an_unknown_block_is_refused() {
        let bytes = table(&view(), "kas.tabel", Format::Xlsx, "id").expect("xlsx");
        assert!(bytes.starts_with(b"PK"));
        assert!(table(&view(), "kas.lain", Format::Csv, "id").is_err());
    }
}
