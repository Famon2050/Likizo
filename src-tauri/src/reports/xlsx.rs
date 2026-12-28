//! One worksheet: a letterhead, the table with a frozen, filterable header, and totals.
use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder, Workbook, XlsxError};

use super::Table;

const INK: Color = Color::RGB(0x1D3E8F);
const BAND: Color = Color::RGB(0xEEF3FD);
/// The first table row, counted from 0: three letterhead lines and a gap.
const HEAD: u32 = 4;

pub fn render(t: &Table, organisation: &str, details: &str, generated: &str, totals: Option<&[String]>) -> Result<Vec<u8>, XlsxError> {
    let mut book = Workbook::new();
    let sheet = book.add_worksheet();
    sheet.set_name("Report")?;
    let last = t.header.len().saturating_sub(1) as u16;

    let name = Format::new().set_bold().set_font_size(16).set_font_color(INK);
    let title = Format::new().set_bold().set_font_size(12);
    let small = Format::new().set_font_size(9).set_font_color(Color::RGB(0x55607A));
    sheet.write_string_with_format(0, 0, if organisation.is_empty() { "Likizo" } else { organisation }, &name)?;
    sheet.write_string_with_format(1, 0, details, &small)?;
    sheet.write_string_with_format(2, 0, &t.title, &title)?;
    sheet.write_string_with_format(2, last.max(2), generated, &small)?;

    let head = Format::new().set_bold().set_font_color(Color::White).set_background_color(INK).set_align(FormatAlign::VerticalCenter);
    for (c, h) in t.header.iter().enumerate() {
        sheet.write_string_with_format(HEAD, c as u16, h, &head)?;
    }
    let plain = Format::new().set_border_bottom(FormatBorder::Hair).set_border_bottom_color(Color::RGB(0xC9D1E3));
    let striped = plain.clone().set_background_color(BAND);
    let total = Format::new().set_bold().set_border_top(FormatBorder::Thin);
    let put = |sheet: &mut rust_xlsxwriter::Worksheet, row: u32, col: usize, text: &str, format: &Format| -> Result<(), XlsxError> {
        match text.parse::<f64>() {
            Ok(n) if t.counts(col) => sheet.write_number_with_format(row, col as u16, n, format)?,
            _ => sheet.write_string_with_format(row, col as u16, text, format)?,
        };
        Ok(())
    };
    for (r, row) in t.rows.iter().enumerate() {
        let format = if r % 2 == 1 { &striped } else { &plain };
        for (c, cell) in row.iter().enumerate() {
            put(sheet, HEAD + 1 + r as u32, c, cell, format)?;
        }
    }
    if let Some(totals) = totals {
        for (c, cell) in totals.iter().enumerate() {
            put(sheet, HEAD + 1 + t.rows.len() as u32, c, cell, &total)?;
        }
    }
    for (c, h) in t.header.iter().enumerate() {
        let longest = t.rows.iter().map(|r| r[c].chars().count()).max().unwrap_or(0).max(h.chars().count());
        sheet.set_column_width(c as u16, (longest + 3).clamp(10, 48) as f64)?;
    }
    sheet.set_freeze_panes(HEAD + 1, 0)?;
    sheet.autofilter(HEAD, 0, HEAD + t.rows.len() as u32, last)?;
    sheet.set_landscape();
    sheet.set_print_fit_to_pages(1, 0);
    sheet.set_repeat_rows(HEAD, HEAD)?;
    book.save_to_buffer()
}
