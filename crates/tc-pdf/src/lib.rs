#![forbid(unsafe_code)]

use std::fmt::Write;
use std::fs;
use std::path::Path;
use tc_core::TaxReturnResult;

#[derive(Debug, Clone)]
pub struct PdfTradeRow {
    pub symbol: String,
    pub acquired: String,
    pub sold: String,
    pub proceeds: String,
    pub basis: String,
    pub disallowed: String,
    pub net: String,
    pub flag: String,
}

fn pdf_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            c if c.is_ascii() && (c as u32) >= 32 => out.push(c),
            '—' | '–' => out.push('-'),
            '↔' => out.push_str("<->"),
            '§' => out.push_str("Sec."),
            _ => out.push(' '),
        }
    }
    out
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(max.saturating_sub(3)).collect();
        t.push_str("...");
        t
    }
}

fn assemble_multipage_pdf(page_streams: &[String]) -> Vec<u8> {
    // Object numbering:
    // 1 = Catalog, 2 = Pages, 3 = F1 (Helvetica), 4 = F2 (Helvetica-Bold), 5 = F3 (Courier-Bold)
    // For each page i: page obj = 6 + 2*i, content obj = 7 + 2*i
    let mut objects: Vec<String> = Vec::new();
    let kids: Vec<String> = (0..page_streams.len())
        .map(|i| format!("{} 0 R", 6 + 2 * i))
        .collect();

    objects.push("1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_string());
    objects.push(format!(
        "2 0 obj\n<< /Type /Pages /Kids [{}] /Count {} >>\nendobj\n",
        kids.join(" "),
        page_streams.len()
    ));
    objects.push(
        "3 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n".to_string(),
    );
    objects.push(
        "4 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >>\nendobj\n"
            .to_string(),
    );
    objects.push(
        "5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Courier-Bold >>\nendobj\n".to_string(),
    );

    for (i, stream) in page_streams.iter().enumerate() {
        let page_id = 6 + 2 * i;
        let content_id = 7 + 2 * i;
        objects.push(format!(
            "{page_id} 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents {content_id} 0 R /Resources << /Font << /F1 3 0 R /F2 4 0 R /F3 5 0 R >> >> >>\nendobj\n"
        ));
        objects.push(format!(
            "{content_id} 0 obj\n<< /Length {} >>\nstream\n{}endstream\nendobj\n",
            stream.len(),
            stream
        ));
    }

    let mut pdf = Vec::<u8>::new();
    pdf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");
    let mut offsets = vec![0usize];
    for obj in &objects {
        offsets.push(pdf.len());
        pdf.extend_from_slice(obj.as_bytes());
    }

    let xref_pos = pdf.len();
    let mut xref = format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len());
    for off in offsets.iter().skip(1) {
        let _ = writeln!(xref, "{:010} 00000 n ", off);
    }
    let trailer = format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n",
        offsets.len(),
        xref_pos
    );
    pdf.extend_from_slice(xref.as_bytes());
    pdf.extend_from_slice(trailer.as_bytes());
    pdf
}

fn line_table_header(s: &mut String, y: i32) {
    let _ = writeln!(s, "0.13 0.15 0.20 rg 36 {} 540 20 re f", y - 5);
    let _ = writeln!(s, "1 1 1 rg BT /F2 9 Tf 44 {y} Td (FORM & LINE) Tj ET");
    let _ = writeln!(
        s,
        "1 1 1 rg BT /F2 9 Tf 165 {y} Td (DESCRIPTION & FORMULA) Tj ET"
    );
    let _ = writeln!(s, "1 1 1 rg BT /F2 9 Tf 478 {y} Td (AMOUNT) Tj ET");
}

fn trade_table_header(s: &mut String, y: i32) {
    let _ = writeln!(s, "0.13 0.15 0.20 rg 36 {} 540 20 re f", y - 5);
    for (x, name) in [
        (42, "SYMBOL"),
        (98, "ACQUIRED"),
        (168, "SOLD"),
        (236, "PROCEEDS"),
        (318, "BASIS/ACB"),
        (400, "WASH/SL"),
        (482, "NET GAIN"),
    ] {
        let _ = writeln!(s, "1 1 1 rg BT /F2 8.5 Tf {x} {y} Td ({name}) Tj ET");
    }
}

/// Makes a printable summary: every line of the return with its formula, then every trade.
/// Both tables run on to as many pages as they need.
pub fn render_return_pdf_with_trades(
    taxpayer: &str,
    result: &TaxReturnResult,
    trades: &[PdfTradeRow],
) -> Vec<u8> {
    let mut pages = Vec::new();
    let mut s1 = String::new();

    // Header banner
    let _ = writeln!(s1, "0.09 0.11 0.15 rg 36 726 540 44 re f");
    let _ = writeln!(s1, "0.88 0.43 0.12 rg 36 723 540 3 re f");
    let _ = writeln!(
        s1,
        "1 1 1 rg BT /F2 16 Tf 48 748 Td (TaxCraft 2026 - Tax Estimate Summary) Tj ET"
    );
    let _ = writeln!(
        s1,
        "0.80 0.84 0.90 rg BT /F1 9 Tf 48 733 Td ({}  |  Taxpayer: {}) Tj ET",
        pdf_escape(&result.jurisdiction),
        pdf_escape(taxpayer)
    );

    // Summary box
    let _ = writeln!(s1, "0.96 0.97 0.98 rg 36 636 540 76 re f");
    let _ = writeln!(s1, "0.82 0.84 0.88 RG 0.5 w 36 636 540 76 re S");

    let status_label = if result.refund_or_owing.cents >= 0 {
        "ESTIMATED REFUND"
    } else {
        "ESTIMATED BALANCE OWING"
    };

    let _ = writeln!(s1, "0.10 0.12 0.16 rg");
    let _ = writeln!(
        s1,
        "BT /F2 10 Tf 48 692 Td (Gross Income: {}) Tj ET",
        pdf_escape(&result.gross_income.format())
    );
    let _ = writeln!(
        s1,
        "BT /F2 10 Tf 230 692 Td (Taxable Income: {}) Tj ET",
        pdf_escape(&result.taxable_income.format())
    );
    let _ = writeln!(
        s1,
        "BT /F2 10 Tf 410 692 Td (Total Tax: {}) Tj ET",
        pdf_escape(&result.total_tax.format())
    );
    let _ = writeln!(
        s1,
        "BT /F1 9 Tf 48 672 Td (Effective Rate: {:.2}%   |   Marginal Rate: {:.2}%   |   Withheld/Paid: {}) Tj ET",
        result.effective_rate_bps as f64 / 100.0,
        result.marginal_rate_bps as f64 / 100.0,
        pdf_escape(&result.tax_withheld.format())
    );
    if result.refund_or_owing.cents >= 0 {
        let _ = writeln!(s1, "0.02 0.52 0.34 rg");
    } else {
        let _ = writeln!(s1, "0.78 0.15 0.15 rg");
    }
    let _ = writeln!(
        s1,
        "BT /F2 13 Tf 48 648 Td ({}: {}) Tj ET",
        status_label,
        pdf_escape(&result.refund_or_owing.format())
    );

    // Table Header
    let mut y: i32 = 606;
    line_table_header(&mut s1, y);
    y -= 24;

    for (idx, line) in result.lines.iter().enumerate() {
        if y < 96 {
            pages.push(std::mem::take(&mut s1));
            y = 748;
            line_table_header(&mut s1, y);
            y -= 24;
        }
        if idx % 2 == 1 {
            let _ = writeln!(s1, "0.97 0.98 0.99 rg 36 {} 540 28 re f", y - 13);
        }
        let _ = writeln!(s1, "0.10 0.12 0.16 rg");
        let form_line = truncate(&format!("{} {}", line.form, line.line_ref), 22);
        let label = truncate(&line.label, 52);
        let formula = truncate(
            &format!("Formula: {} [{}]", line.formula, line.citation),
            84,
        );
        let amt = line.amount.format();

        let _ = writeln!(
            s1,
            "BT /F2 8.5 Tf 44 {} Td ({}) Tj ET",
            y,
            pdf_escape(&form_line)
        );
        let _ = writeln!(
            s1,
            "BT /F2 8.5 Tf 165 {} Td ({}) Tj ET",
            y,
            pdf_escape(&label)
        );
        let _ = writeln!(
            s1,
            "BT /F3 8.5 Tf 478 {} Td ({}) Tj ET",
            y,
            pdf_escape(&amt)
        );
        let _ = writeln!(s1, "0.38 0.42 0.48 rg");
        let _ = writeln!(
            s1,
            "BT /F1 7.2 Tf 165 {} Td ({}) Tj ET",
            y - 10,
            pdf_escape(&formula)
        );
        let _ = writeln!(
            s1,
            "0.88 0.90 0.92 RG 0.4 w 36 {} m 576 {} l S",
            y - 15,
            y - 15
        );
        y -= 30;
    }

    let footer_y = y.min(82).max(48);
    let _ = writeln!(s1, "0.35 0.38 0.44 rg");
    for (i, note) in result.notes.iter().take(2).enumerate() {
        let _ = writeln!(
            s1,
            "BT /F1 7.5 Tf 36 {} Td (* {}) Tj ET",
            footer_y - (i as i32 * 10),
            pdf_escape(&truncate(note, 112))
        );
    }
    pages.push(s1);

    if !trades.is_empty() {
        let mut s2 = String::new();
        let _ = writeln!(s2, "0.09 0.11 0.15 rg 36 726 540 44 re f");
        let _ = writeln!(s2, "0.88 0.43 0.12 rg 36 723 540 3 re f");
        let _ = writeln!(
            s2,
            "1 1 1 rg BT /F2 15 Tf 48 748 Td (Form 8949 / Schedule 3 - Capital Dispositions & Wash-Sale Ledger) Tj ET"
        );
        let _ = writeln!(
            s2,
            "0.80 0.84 0.90 rg BT /F1 9 Tf 48 733 Td ({}  |  Taxpayer: {}  |  {} trades) Tj ET",
            pdf_escape(&result.jurisdiction),
            pdf_escape(taxpayer),
            trades.len()
        );

        let mut ty: i32 = 690;
        trade_table_header(&mut s2, ty);
        ty -= 22;

        for (idx, tr) in trades.iter().enumerate() {
            if ty < 70 {
                pages.push(std::mem::take(&mut s2));
                ty = 748;
                trade_table_header(&mut s2, ty);
                ty -= 22;
            }
            if idx % 2 == 1 {
                let _ = writeln!(s2, "0.97 0.98 0.99 rg 36 {} 540 20 re f", ty - 6);
            }
            let _ = writeln!(s2, "0.10 0.12 0.16 rg");
            let _ = writeln!(
                s2,
                "BT /F2 8.5 Tf 42 {} Td ({}) Tj ET",
                ty,
                pdf_escape(&truncate(&tr.symbol, 8))
            );
            let _ = writeln!(
                s2,
                "BT /F1 8 Tf 98 {} Td ({}) Tj ET",
                ty,
                pdf_escape(&truncate(&tr.acquired, 10))
            );
            let _ = writeln!(
                s2,
                "BT /F1 8 Tf 168 {} Td ({}) Tj ET",
                ty,
                pdf_escape(&truncate(&tr.sold, 10))
            );
            let _ = writeln!(
                s2,
                "BT /F3 8 Tf 236 {} Td ({}) Tj ET",
                ty,
                pdf_escape(&tr.proceeds)
            );
            let _ = writeln!(
                s2,
                "BT /F3 8 Tf 318 {} Td ({}) Tj ET",
                ty,
                pdf_escape(&tr.basis)
            );
            if !tr.flag.is_empty() {
                let _ = writeln!(s2, "0.78 0.15 0.15 rg");
            }
            let _ = writeln!(
                s2,
                "BT /F3 8 Tf 400 {} Td ({}) Tj ET",
                ty,
                pdf_escape(&tr.disallowed)
            );
            let _ = writeln!(s2, "0.10 0.12 0.16 rg");
            let _ = writeln!(
                s2,
                "BT /F3 8 Tf 482 {} Td ({}) Tj ET",
                ty,
                pdf_escape(&tr.net)
            );
            let _ = writeln!(
                s2,
                "0.88 0.90 0.92 RG 0.4 w 36 {} m 576 {} l S",
                ty - 7,
                ty - 7
            );
            ty -= 21;
        }

        pages.push(s2);
    }

    let total = pages.len();
    for (i, page) in pages.iter_mut().enumerate() {
        let _ = writeln!(
            page,
            "0.35 0.38 0.44 rg BT /F1 7.5 Tf 36 24 Td (TaxCraft estimate - not an official IRS or CRA form - Page {} of {total}) Tj ET",
            i + 1
        );
    }
    assemble_multipage_pdf(&pages)
}

pub fn render_return_pdf(taxpayer: &str, result: &TaxReturnResult) -> Vec<u8> {
    render_return_pdf_with_trades(taxpayer, result, &[])
}

pub fn write_return_pdf(
    path: &Path,
    taxpayer: &str,
    result: &TaxReturnResult,
) -> Result<(), String> {
    let bytes = render_return_pdf(taxpayer, result);
    fs::write(path, bytes).map_err(|e| format!("Failed to write PDF {}: {e}", path.display()))
}

pub fn write_return_pdf_with_trades(
    path: &Path,
    taxpayer: &str,
    result: &TaxReturnResult,
    trades: &[PdfTradeRow],
) -> Result<(), String> {
    let bytes = render_return_pdf_with_trades(taxpayer, result, trades);
    fs::write(path, bytes).map_err(|e| format!("Failed to write PDF {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tc_core::{Currency, LineItem, Money};

    #[test]
    fn long_returns_keep_every_line_and_trade() {
        let money = Money::zero(Currency::CAD);
        let line = |n: usize| LineItem {
            id: format!("l{n}"),
            form: "T1".into(),
            line_ref: format!("L{n}"),
            label: format!("Label{n}."),
            amount: money,
            formula: String::new(),
            citation: String::new(),
            inputs: vec![],
        };
        let result = TaxReturnResult {
            jurisdiction: "Canada".into(),
            tax_year: 2026,
            currency: Currency::CAD,
            gross_income: money,
            net_business_income: money,
            taxable_income: money,
            federal_tax: money,
            regional_tax: money,
            payroll_se_tax: money,
            credits: money,
            total_tax: money,
            tax_withheld: money,
            refund_or_owing: money,
            effective_rate_bps: 0,
            marginal_rate_bps: 0,
            lines: (0..60).map(line).collect(),
            notes: vec![],
        };
        let trades: Vec<_> = (0..90)
            .map(|n| PdfTradeRow {
                symbol: format!("S{n}."),
                acquired: String::new(),
                sold: String::new(),
                proceeds: String::new(),
                basis: String::new(),
                disallowed: String::new(),
                net: String::new(),
                flag: String::new(),
            })
            .collect();
        let pdf = String::from_utf8_lossy(&render_return_pdf_with_trades("A", &result, &trades))
            .into_owned();
        for n in 0..60 {
            assert!(pdf.contains(&format!("(Label{n}.)")), "line {n}");
        }
        for n in 0..90 {
            assert!(pdf.contains(&format!("(S{n}.)")), "trade {n}");
        }
        assert!(
            pdf.contains("Page 7 of 7") || pdf.contains("Page 6 of 6"),
            "pages are numbered"
        );
    }
}
