//! A small PDF writer for reports: A4 landscape, the built-in Helvetica fonts, an optional JPEG logo.

const W: f32 = 842.0;
const H: f32 = 595.0;
const M: f32 = 36.0;
const ROW: f32 = 14.0;
const SIZE: f32 = 8.0;

pub struct Page<'a> {
    pub organisation: &'a str,
    pub details: &'a str,
    pub title: &'a str,
    pub generated: &'a str,
    pub header: &'a [String],
    pub rows: &'a [Vec<String>],
    pub totals: Option<&'a [String]>,
    pub summary: &'a [(String, String)],
    /// Which columns are right-aligned.
    pub numeric: &'a [bool],
    pub logo: Option<&'a [u8]>,
}

/// Width, height and number of colour channels of a JPEG.
fn jpeg_size(d: &[u8]) -> Option<(u32, u32, u8)> {
    if !d.starts_with(&[0xFF, 0xD8]) { return None; }
    let mut i = 2;
    while i + 9 < d.len() {
        if d[i] != 0xFF { return None; }
        if matches!(d[i + 1], 0xC0..=0xC2) {
            let h = u32::from(d[i + 5]) << 8 | u32::from(d[i + 6]);
            let w = u32::from(d[i + 7]) << 8 | u32::from(d[i + 8]);
            return Some((w, h, d[i + 9]));
        }
        i += 2 + (usize::from(d[i + 2]) << 8 | usize::from(d[i + 3]));
    }
    None
}

/// A PDF string in WinAnsi; characters it cannot show become "?".
fn text(out: &mut Vec<u8>, x: f32, y: f32, size: f32, bold: bool, s: &str) {
    out.extend(format!("BT /{} {} Tf {:.1} {:.1} Td (", if bold { "B" } else { "R" }, size, x, y).bytes());
    for c in s.chars() {
        let b = match c {
            '(' | ')' | '\\' => { out.push(b'\\'); c as u8 }
            ' '..='~' | '\u{A0}'..='\u{FF}' => c as u8,
            '\u{2018}' | '\u{2019}' => b'\'',
            '\u{2013}' | '\u{2014}' => b'-',
            _ => b'?',
        };
        out.push(b);
    }
    out.extend(b") Tj ET\n");
}

/// Cuts text to about what fits in `width` points.
fn fit(s: &str, width: f32, size: f32) -> String {
    let max = (width / (size * 0.52)).max(3.0) as usize;
    if s.chars().count() <= max { s.to_string() } else { s.chars().take(max - 2).collect::<String>() + ".." }
}

pub fn render(p: &Page) -> Vec<u8> {
    let logo = p.logo.and_then(|d| jpeg_size(d).filter(|(w, h, n)| *w > 0 && *h > 0 && (*n == 1 || *n == 3)).map(|s| (d, s)));
    // columns are as wide as their longest text, within limits, then scaled to the page
    let widths: Vec<f32> = p.header.iter().enumerate().map(|(i, h)| {
        let longest = p.rows.iter().map(|r| r.get(i).map_or(0, |c| c.chars().count())).max().unwrap_or(0).max(h.chars().count());
        longest.clamp(5, 36) as f32
    }).collect();
    let total: f32 = widths.iter().sum::<f32>().max(1.0);
    let widths: Vec<f32> = widths.iter().map(|w| w / total * (W - 2.0 * M)).collect();

    // the band, the title and the summary boxes take the top of the first page
    let first_top = H - 178.0;
    let next_top = H - M - 10.0;
    let fits = |top: f32| ((top - M - 24.0) / ROW) as usize;
    let lines = p.rows.len() + usize::from(p.totals.is_some());
    let mut pages: Vec<std::ops::Range<usize>> = Vec::new();
    pages.push(0..lines.min(fits(first_top)));
    while pages[pages.len() - 1].end < lines {
        let from = pages[pages.len() - 1].end;
        pages.push(from..lines.min(from + fits(next_top)));
    }

    let cell = |s: &mut Vec<u8>, x: f32, y: f32, w: f32, bold: bool, right: bool, value: &str| {
        let shown = fit(value, w - 6.0, SIZE);
        // digits in Helvetica are all 0.556 em wide, so figures line up exactly
        let at = if right { x + w - 6.0 - shown.chars().count() as f32 * SIZE * 0.556 } else { x + 4.0 };
        text(s, at.max(x), y, SIZE, bold, &shown);
    };
    let fill = |s: &mut Vec<u8>, rgb: &str, x: f32, y: f32, w: f32, h: f32| s.extend(format!("q {rgb} rg {x:.1} {y:.1} {w:.1} {h:.1} re f Q\n").bytes());
    const INK: &str = "0.114 0.243 0.561";
    const PALE: &str = "0.933 0.953 0.992";

    let count = pages.len();
    let streams: Vec<Vec<u8>> = pages.into_iter().enumerate().map(|(n, range)| {
        let mut s = Vec::new();
        let mut y = next_top;
        if n == 0 {
            fill(&mut s, INK, 0.0, H - 76.0, W, 76.0);
            let mut x = M;
            if let Some((_, (w, h, _))) = logo {
                let scale = (44.0 / h as f32).min(110.0 / w as f32);
                let (lw, lh) = (w as f32 * scale, h as f32 * scale);
                fill(&mut s, "1 1 1", M - 4.0, H - 38.0 - lh / 2.0 - 4.0, lw + 8.0, lh + 8.0);
                s.extend(format!("q {lw:.1} 0 0 {lh:.1} {M} {:.1} cm /Logo Do Q\n", H - 38.0 - lh / 2.0).bytes());
                x += lw + 16.0;
            }
            s.extend(b"1 g\n");
            text(&mut s, x, H - 36.0, 17.0, true, p.organisation);
            text(&mut s, x, H - 54.0, SIZE, false, p.details);
            s.extend(b"0 g\n");
            text(&mut s, M, H - 106.0, 16.0, true, p.title);
            text(&mut s, W - M - 100.0, H - 106.0, SIZE, false, p.generated);
            let mut x = M;
            for (label, value) in p.summary.iter().take(5) {
                fill(&mut s, PALE, x, H - 160.0, 140.0, 40.0);
                fill(&mut s, INK, x, H - 160.0, 3.0, 40.0);
                text(&mut s, x + 12.0, H - 137.0, 14.0, true, value);
                text(&mut s, x + 12.0, H - 152.0, SIZE, false, &fit(label, 122.0, SIZE));
                x += 150.0;
            }
            y = first_top;
        }
        fill(&mut s, INK, M, y - 5.0, W - 2.0 * M, ROW + 2.0);
        s.extend(b"1 g\n");
        let mut x = M;
        for (i, (h, w)) in p.header.iter().zip(&widths).enumerate() {
            cell(&mut s, x, y, *w, true, p.numeric[i], h);
            x += w;
        }
        s.extend(b"0 g\n");
        for index in range {
            y -= ROW;
            let (row, total) = match p.rows.get(index) { Some(r) => (r.as_slice(), false), None => (p.totals.unwrap_or_default(), true) };
            if total {
                s.extend(format!("0.3 G 0.8 w {M} {0:.1} m {1} {0:.1} l S 0 G\n", y + ROW - 4.0, W - M).bytes());
            } else if index % 2 == 1 {
                fill(&mut s, PALE, M, y - 4.0, W - 2.0 * M, ROW);
            }
            let mut x = M;
            for (i, (c, w)) in row.iter().zip(&widths).enumerate() {
                cell(&mut s, x, y, *w, total, p.numeric[i], c);
                x += w;
            }
        }
        if p.rows.is_empty() { text(&mut s, M, y - ROW, SIZE, false, "There is nothing to report for this selection."); }
        text(&mut s, M, M - 14.0, SIZE, false, "Likizo");
        text(&mut s, W - M - 60.0, M - 14.0, SIZE, false, &format!("Page {} of {}", n + 1, count));
        s
    }).collect();

    assemble(W, H, &streams, logo)
}

type Logo<'a> = (&'a [u8], (u32, u32, u8));

fn assemble(width: f32, height: f32, streams: &[Vec<u8>], logo: Option<Logo>) -> Vec<u8> {
    // objects: 1 catalog, 2 page tree, 3 and 4 fonts, 5 logo, then a page and its content for each page
    let mut objects: Vec<Vec<u8>> = vec![b"<< /Type /Catalog /Pages 2 0 R >>".to_vec()];
    let kids: String = (0..streams.len()).map(|i| format!("{} 0 R ", 6 + i * 2)).collect();
    objects.push(format!("<< /Type /Pages /Kids [{kids}] /Count {} >>", streams.len()).into_bytes());
    for font in ["Helvetica", "Helvetica-Bold"] {
        objects.push(format!("<< /Type /Font /Subtype /Type1 /BaseFont /{font} /Encoding /WinAnsiEncoding >>").into_bytes());
    }
    objects.push(match logo {
        Some((data, (w, h, n))) => {
            let space = if n == 1 { "DeviceGray" } else { "DeviceRGB" };
            let mut o = format!("<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /{space} /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n", data.len()).into_bytes();
            o.extend_from_slice(data);
            o.extend(b"\nendstream");
            o
        }
        None => b"null".to_vec(),
    });
    let xobject = if logo.is_some() { "/XObject << /Logo 5 0 R >>" } else { "" };
    for (i, s) in streams.iter().enumerate() {
        objects.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} {height}] /Resources << /Font << /R 3 0 R /B 4 0 R >> {xobject} >> /Contents {} 0 R >>", 7 + i * 2).into_bytes());
        let mut o = format!("<< /Length {} >>\nstream\n", s.len()).into_bytes();
        o.extend_from_slice(s);
        o.extend(b"\nendstream");
        objects.push(o);
    }

    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n", i + 1).bytes());
        out.extend_from_slice(o);
        out.extend(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
    for o in offsets { out.extend(format!("{o:010} 00000 n \n").bytes()); }
    out.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1).bytes());
    out
}

/// One block of a document: a heading over either label and value pairs or a table.
pub struct Section {
    pub heading: String,
    pub header: Vec<String>,
    /// Relative column widths, one for each column of a row.
    pub widths: Vec<f32>,
    pub rows: Vec<Vec<String>>,
}

pub struct Document<'a> {
    pub organisation: &'a str,
    pub details: &'a str,
    pub title: &'a str,
    pub subtitle: &'a str,
    pub generated: &'a str,
    pub sections: &'a [Section],
    pub logo: Option<&'a [u8]>,
}

/// Wraps text to about `width` points, breaking words that are longer than a line.
fn wrap(s: &str, width: f32) -> Vec<String> {
    let max = (width / (9.0 * 0.52)).max(4.0) as usize;
    let mut lines = vec![String::new()];
    for word in s.split_whitespace() {
        let mut word: Vec<char> = word.chars().collect();
        loop {
            let line = lines.last_mut().expect("starts with one line");
            let used = line.chars().count();
            if used + usize::from(used > 0) + word.len() <= max {
                if used > 0 { line.push(' '); }
                line.extend(word.iter());
                break;
            }
            if used > 0 { lines.push(String::new()); continue; }
            line.extend(word.drain(..max));
            lines.push(String::new());
        }
    }
    lines
}

/// An A4 portrait document that runs on to as many pages as it needs.
pub fn document(d: &Document) -> Vec<u8> {
    const PW: f32 = 595.0;
    const PH: f32 = 842.0;
    const LINE: f32 = 12.0;
    const INK: &str = "0.114 0.243 0.561";
    let logo = d.logo.and_then(|l| jpeg_size(l).filter(|(w, h, n)| *w > 0 && *h > 0 && (*n == 1 || *n == 3)).map(|s| (l, s)));
    let fill = |s: &mut Vec<u8>, rgb: &str, x: f32, y: f32, w: f32, h: f32| s.extend(format!("q {rgb} rg {x:.1} {y:.1} {w:.1} {h:.1} re f Q\n").bytes());

    let mut s = Vec::new();
    fill(&mut s, INK, 0.0, PH - 80.0, PW, 80.0);
    let mut x = M;
    if let Some((_, (w, h, _))) = logo {
        let scale = (44.0 / h as f32).min(100.0 / w as f32);
        let (lw, lh) = (w as f32 * scale, h as f32 * scale);
        fill(&mut s, "1 1 1", M - 4.0, PH - 40.0 - lh / 2.0 - 4.0, lw + 8.0, lh + 8.0);
        s.extend(format!("q {lw:.1} 0 0 {lh:.1} {M} {:.1} cm /Logo Do Q\n", PH - 40.0 - lh / 2.0).bytes());
        x += lw + 16.0;
    }
    s.extend(b"1 g\n");
    text(&mut s, x, PH - 38.0, 16.0, true, &fit(d.organisation, PW - x - M, 16.0));
    text(&mut s, x, PH - 56.0, 8.0, false, &fit(d.details, PW - x - M, 8.0));
    s.extend(b"0 g\n");
    text(&mut s, M, PH - 112.0, 18.0, true, &fit(d.title, PW - 2.0 * M, 18.0));
    text(&mut s, M, PH - 128.0, 9.0, false, &fit(d.subtitle, PW - 2.0 * M - 110.0, 9.0));
    text(&mut s, PW - M - 100.0, PH - 128.0, 8.0, false, d.generated);

    let mut pages: Vec<Vec<u8>> = Vec::new();
    let mut y = PH - 154.0;
    let room = |s: &mut Vec<u8>, y: &mut f32, pages: &mut Vec<Vec<u8>>, need: f32| {
        if *y - need < M + 10.0 {
            pages.push(std::mem::take(s));
            *y = PH - M - 10.0;
            return true;
        }
        false
    };
    for section in d.sections {
        room(&mut s, &mut y, &mut pages, 60.0);
        text(&mut s, M, y, 11.0, true, &section.heading);
        fill(&mut s, INK, M, y - 5.0, PW - 2.0 * M, 1.2);
        y -= 19.0;
        let total: f32 = section.widths.iter().sum::<f32>().max(1.0);
        let widths: Vec<f32> = section.widths.iter().map(|w| w / total * (PW - 2.0 * M)).collect();
        let head = |s: &mut Vec<u8>, y: &mut f32| {
            if section.header.is_empty() { return; }
            let mut x = M;
            for (h, w) in section.header.iter().zip(&widths) {
                text(s, x + 2.0, *y, 8.0, true, &fit(h, *w - 4.0, 8.0));
                x += w;
            }
            *y -= LINE + 1.0;
        };
        head(&mut s, &mut y);
        if section.rows.is_empty() {
            text(&mut s, M + 2.0, y, 9.0, false, "Nothing on file.");
            y -= LINE;
        }
        for (n, row) in section.rows.iter().enumerate() {
            let cells: Vec<Vec<String>> = row.iter().zip(&widths).map(|(c, w)| wrap(c, *w - 8.0)).collect();
            let height = cells.iter().map(Vec::len).max().unwrap_or(1) as f32 * LINE;
            if room(&mut s, &mut y, &mut pages, height) { head(&mut s, &mut y); }
            if n % 2 == 1 { fill(&mut s, "0.933 0.953 0.992", M, y - height + LINE - 3.5, PW - 2.0 * M, height); }
            let mut x = M;
            for (i, (lines, w)) in cells.iter().zip(&widths).enumerate() {
                // in a label and value block the labels are bold
                let bold = section.header.is_empty() && i % 2 == 0;
                for (l, line) in lines.iter().enumerate() {
                    text(&mut s, x + 2.0, y - l as f32 * LINE, 9.0, bold, line);
                }
                x += w;
            }
            y -= height;
        }
        y -= 16.0;
    }
    pages.push(s);
    let count = pages.len();
    for (n, page) in pages.iter_mut().enumerate() {
        text(page, M, M - 14.0, 8.0, false, "Confidential: contains personal information.");
        text(page, PW - M - 60.0, M - 14.0, 8.0, false, &format!("Page {} of {}", n + 1, count));
    }
    assemble(PW, PH, &pages, logo)
}
