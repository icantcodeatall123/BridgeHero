//! A minimal .xlsx (Office Open XML) writer for the chart issue spreadsheet: one sheet, inline strings, a bold grey
//! frozen header row with an autofilter, thin grey gridlines and zebra striping. Same layout as Bridge's exceljs output.

use std::io::{Cursor, Write};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use super::ChartIssueRow;

const HEADERS: [(&str, f64); 7] = [
	("Artist", 160.0 / 7.0),
	("Name", 400.0 / 7.0),
	("Charter", 160.0 / 7.0),
	("Issue Name", 160.0 / 7.0),
	(
		"Issue Description (a more detailed description of issue types can be found at https://docs.enchor.us/share/e7g7a5j1ot/p/chart-issues-r2NAZ5ovcq)",
		650.0 / 7.0,
	),
	("Fix Mandatory?", 120.0 / 7.0),
	("Path", 600.0 / 7.0),
];

/// Excel's limit on the characters in one cell.
const MAX_CELL_CHARS: usize = 32_767;

fn column_letter(mut column: usize) -> String {
	let mut letters = Vec::new();
	while column > 0 {
		let rem = (column - 1) % 26;
		letters.push(b'A' + rem as u8);
		column = (column - rem - 1) / 26;
	}
	letters.reverse();
	String::from_utf8(letters).unwrap_or_default()
}

/// Escapes text for XML and drops characters XML 1.0 can't hold.
fn xml_text(text: &str) -> String {
	let mut out = String::with_capacity(text.len());
	for c in text.chars().take(MAX_CELL_CHARS) {
		match c {
			'&' => out.push_str("&amp;"),
			'<' => out.push_str("&lt;"),
			'>' => out.push_str("&gt;"),
			'"' => out.push_str("&quot;"),
			'\t' | '\n' | '\r' => out.push(c),
			c if (c as u32) < 0x20 || c == '\u{FFFE}' || c == '\u{FFFF}' => {}
			c => out.push(c),
		}
	}
	out
}

fn cell(out: &mut String, col: usize, row: usize, style: u8, text: &str) {
	out.push_str(&format!(
		r#"<c r="{}{row}" s="{style}" t="inlineStr"><is><t xml:space="preserve">{}</t></is></c>"#,
		column_letter(col),
		xml_text(text)
	));
}

fn sheet_xml(rows: &[ChartIssueRow]) -> String {
	let last_col = column_letter(HEADERS.len());
	let last_row = rows.len() + 1;
	let mut xml = String::from(
		r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">"#,
	);
	xml.push_str(&format!(r#"<dimension ref="A1:{last_col}{last_row}"/>"#));
	xml.push_str(r#"<sheetViews><sheetView workbookViewId="0"><pane ySplit="1" topLeftCell="A2" activePane="bottomLeft" state="frozen"/><selection pane="bottomLeft" activeCell="A2" sqref="A2"/></sheetView></sheetViews>"#);
	xml.push_str(r#"<sheetFormatPr defaultRowHeight="15"/><cols>"#);
	for (i, (_, width)) in HEADERS.iter().enumerate() {
		xml.push_str(&format!(r#"<col min="{0}" max="{0}" width="{width:.4}" style="2" customWidth="1"/>"#, i + 1));
	}
	xml.push_str("</cols><sheetData><row r=\"1\">");
	for (i, (text, _)) in HEADERS.iter().enumerate() {
		cell(&mut xml, i + 1, 1, 1, text);
	}
	xml.push_str("</row>");
	for (i, issue) in rows.iter().enumerate() {
		let r = i + 2;
		xml.push_str(&format!("<row r=\"{r}\">"));
		let values = [
			issue.artist.as_str(),
			issue.name.as_str(),
			issue.charter.as_str(),
			issue.error_name.as_str(),
			issue.error_description.as_str(),
			if issue.fix_mandatory { "yes" } else { "no" },
			issue.path.as_str(),
		];
		for (c, value) in values.iter().enumerate() {
			cell(&mut xml, c + 1, r, 2, value);
		}
		xml.push_str("</row>");
	}
	xml.push_str("</sheetData>");
	xml.push_str(&format!(r#"<autoFilter ref="A1:{last_col}{last_row}"/>"#));
	if !rows.is_empty() {
		xml.push_str(&format!(
			r#"<conditionalFormatting sqref="A2:{last_col}{last_row}"><cfRule type="expression" dxfId="0" priority="1"><formula>MOD(ROW(),2)=0</formula></cfRule></conditionalFormatting>"#
		));
	}
	xml.push_str("</worksheet>");
	xml
}

const CONTENT_TYPES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/><Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/><Override PartName="/docProps/core.xml" ContentType="application/vnd.openxmlformats-package.core-properties+xml"/></Types>"#;

const ROOT_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" Target="docProps/core.xml"/></Relationships>"#;

const WORKBOOK_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/></Relationships>"#;

/// Style 1: bold header on light grey with gridlines. Style 2: body cell with gridlines. dxf 0: zebra stripe.
const STYLES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><fonts count="2"><font><sz val="11"/><name val="Calibri"/><family val="2"/></font><font><b/><sz val="11"/><name val="Calibri"/><family val="2"/></font></fonts><fills count="3"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill><fill><patternFill patternType="solid"><fgColor rgb="FFD3D3D3"/><bgColor indexed="64"/></patternFill></fill></fills><borders count="2"><border><left/><right/><top/><bottom/><diagonal/></border><border><left style="thin"><color rgb="FFD0D0D0"/></left><right style="thin"><color rgb="FFD0D0D0"/></right><top style="thin"><color rgb="FFD0D0D0"/></top><bottom style="thin"><color rgb="FFD0D0D0"/></bottom><diagonal/></border></borders><cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs><cellXfs count="3"><xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/><xf numFmtId="0" fontId="1" fillId="2" borderId="1" xfId="0" applyFont="1" applyFill="1" applyBorder="1"/><xf numFmtId="0" fontId="0" fillId="0" borderId="1" xfId="0" applyBorder="1"/></cellXfs><cellStyles count="1"><cellStyle name="Normal" xfId="0" builtinId="0"/></cellStyles><dxfs count="1"><dxf><fill><patternFill patternType="solid"><bgColor rgb="FFF7F7F7"/></patternFill></fill></dxf></dxfs></styleSheet>"#;

fn workbook_xml(last_row: usize) -> String {
	format!(
		r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><bookViews><workbookView/></bookViews><sheets><sheet name="Chart Issues" sheetId="1" r:id="rId1"/></sheets><definedNames><definedName name="_xlnm._FilterDatabase" localSheetId="0" hidden="1">'Chart Issues'!$A$1:${}${last_row}</definedName></definedNames></workbook>"#,
		column_letter(HEADERS.len())
	)
}

fn core_xml() -> String {
	let now = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ");
	format!(
		r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"><dc:creator>Chorus</dc:creator><dcterms:created xsi:type="dcterms:W3CDTF">{now}</dcterms:created><dcterms:modified xsi:type="dcterms:W3CDTF">{now}</dcterms:modified></cp:coreProperties>"#
	)
}

/// The issue spreadsheet as .xlsx bytes.
pub fn issues_workbook(rows: &[ChartIssueRow]) -> anyhow::Result<Vec<u8>> {
	let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
	let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
	let parts: [(&str, String); 7] = [
		("[Content_Types].xml", CONTENT_TYPES.to_string()),
		("_rels/.rels", ROOT_RELS.to_string()),
		("docProps/core.xml", core_xml()),
		("xl/workbook.xml", workbook_xml(rows.len() + 1)),
		("xl/_rels/workbook.xml.rels", WORKBOOK_RELS.to_string()),
		("xl/styles.xml", STYLES.to_string()),
		("xl/worksheets/sheet1.xml", sheet_xml(rows)),
	];
	for (name, content) in parts {
		zip.start_file(name, options)?;
		zip.write_all(content.as_bytes())?;
	}
	Ok(zip.finish()?.into_inner())
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn column_letters() {
		assert_eq!(column_letter(1), "A");
		assert_eq!(column_letter(7), "G");
		assert_eq!(column_letter(26), "Z");
		assert_eq!(column_letter(27), "AA");
		assert_eq!(column_letter(703), "AAA");
	}

	#[test]
	fn escapes_and_strips_control_chars() {
		assert_eq!(xml_text("a<b>&\"c\u{1}\u{7}d\n"), "a&lt;b&gt;&amp;&quot;cd\n");
	}

	#[test]
	fn writes_a_workbook_exceljs_can_read() {
		let rows = vec![ChartIssueRow {
			path: "D:/Songs/A & B".into(),
			artist: "A <B>".into(),
			name: "Song".into(),
			charter: "".into(),
			error_name: "noAudio".into(),
			error_description: "This chart has no audio".into(),
			fix_mandatory: true,
		}];
		let bytes = issues_workbook(&rows).unwrap();
		if let Ok(out) = std::env::var("XLSX_TEST_OUT") {
			std::fs::write(out, &bytes).unwrap();
		}
		let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
		let mut sheet = String::new();
		std::io::Read::read_to_string(&mut archive.by_name("xl/worksheets/sheet1.xml").unwrap(), &mut sheet).unwrap();
		assert!(sheet.contains("A &lt;B&gt;") && sheet.contains(r#"<autoFilter ref="A1:G2"/>"#));
	}
}
