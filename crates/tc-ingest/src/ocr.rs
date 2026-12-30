use crate::pdf_text::extract_pdf_layout_text;
use crate::{IngestSummary, import_creator_csv};
use serde::{Deserialize, Serialize};
#[cfg(not(target_arch = "wasm32"))]
use std::fs;
use std::path::Path;
#[cfg(not(target_arch = "wasm32"))]
use std::process::Command;
#[cfg(not(target_arch = "wasm32"))]
use std::time::{SystemTime, UNIX_EPOCH};
use tc_core::{Currency, FxRate, Money};
use tc_rules::CreatorExpenses;

/// Hard cap for local document intake (25 MiB) to guard against zip/image bombs or runaway memory use.
pub const MAX_DOC_BYTES: u64 = 25 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DocKind {
    UsW2,
    CaT4,
    CaRl1,
    CaT5008,
    Us1099Nec,
    InvestmentSlip,
    RetirementReceipt,
    MedicalReceipt,
    CharityReceipt,
    BusinessReceipt,
    CreatorCsv,
    Unknown,
}

impl DocKind {
    pub fn label(self) -> &'static str {
        match self {
            DocKind::UsW2 => "US Form W-2",
            DocKind::CaT4 => "Canada T4 Slip",
            DocKind::CaRl1 => "Quebec RL-1 Slip",
            DocKind::CaT5008 => "Canada T5008 Slip",
            DocKind::Us1099Nec => "1099-NEC / 1099-K",
            DocKind::InvestmentSlip => "1099-INT/DIV / T5",
            DocKind::RetirementReceipt => "RRSP / IRA Receipt",
            DocKind::MedicalReceipt => "Medical Receipt",
            DocKind::CharityReceipt => "Charity Receipt",
            DocKind::BusinessReceipt => "Business Receipt",
            DocKind::CreatorCsv => "Creator Payouts CSV",
            DocKind::Unknown => "Unclassified Document",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractedField {
    pub key: String,
    pub label: String,
    pub amount_cents: i64,
    pub currency: Currency,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractedDocument {
    pub filename: String,
    pub method: String,
    pub kind: DocKind,
    #[serde(default)]
    pub institution: Option<String>,
    pub fields: Vec<ExtractedField>,
    pub csv_summary: Option<IngestSummary>,
    pub expense_category: Option<String>,
    pub raw_text_preview: String,
    pub applied: bool,
}

fn detect_institution(text_lower: &str, fname_lower: &str) -> Option<String> {
    let haystack = format!("{text_lower} {fname_lower}");
    let providers = [
        ("wealthsimple", "Wealthsimple"),
        ("questrade", "Questrade"),
        ("sun life", "Sun Life"),
        ("sunlife", "Sun Life"),
        ("manulife", "Manulife"),
        ("canada life", "Canada Life"),
        ("canadalife", "Canada Life"),
        ("desjardins", "Desjardins"),
        ("national bank", "National Bank"),
        ("scotiabank", "Scotiabank"),
        ("scotia itrade", "Scotiabank"),
        ("rbc direct", "RBC"),
        ("royal bank", "RBC"),
        ("td direct", "TD"),
        ("td waterhouse", "TD"),
        ("td canada", "TD"),
        ("bmo investorline", "BMO"),
        ("bank of montreal", "BMO"),
        ("cibc", "CIBC"),
        ("eq bank", "EQ Bank"),
        ("ci direct", "CI Direct"),
        ("fidelity", "Fidelity"),
        ("vanguard", "Vanguard"),
        ("charles schwab", "Charles Schwab"),
        ("schwab", "Charles Schwab"),
        ("empower", "Empower"),
        ("morgan stanley", "Morgan Stanley"),
        ("betterment", "Betterment"),
        ("interactive brokers", "IBKR"),
    ];
    for (needle, label) in providers {
        if haystack.contains(needle) {
            return Some(label.to_string());
        }
    }
    None
}

/// Runs a helper program without flashing a console window on Windows.
#[cfg(not(target_arch = "wasm32"))]
fn quiet_command(program: &str) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

#[cfg(not(target_arch = "wasm32"))]
fn run_pdftotext(path: &Path) -> Result<String, String> {
    let out = quiet_command("pdftotext")
        .arg("-layout")
        .arg(path)
        .arg("-")
        .output()
        .map_err(|e| format!("pdftotext unavailable: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

#[cfg(not(target_arch = "wasm32"))]
fn run_tesseract_file(path: &Path) -> Result<String, String> {
    let out = quiet_command("tesseract")
        .arg(path)
        .arg("stdout")
        .arg("--psm")
        .arg("6")
        .output()
        .map_err(|e| format!("tesseract unavailable: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

#[cfg(not(target_arch = "wasm32"))]
fn run_pdf_ocr_fallback(path: &Path) -> Result<String, String> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp_prefix = std::env::temp_dir().join(format!("tc_ocr_{}_{}", std::process::id(), nanos));
    let render = quiet_command("pdftoppm")
        .arg("-png")
        .arg("-f")
        .arg("1")
        .arg("-l")
        .arg("1")
        .arg("-r")
        .arg("200")
        .arg(path)
        .arg(&tmp_prefix)
        .output()
        .map_err(|e| format!("pdftoppm unavailable: {e}"))?;
    let page_img = Path::new(&format!("{}-1.png", tmp_prefix.display())).to_path_buf();
    if !render.status.success() {
        let _ = fs::remove_file(&page_img);
        return Err(String::from_utf8_lossy(&render.stderr).to_string());
    }
    let res = run_tesseract_file(&page_img);
    let _ = fs::remove_file(&page_img);
    res
}

/// Column-aware money extractor for multi-column tax slips (PDF layout text & Tesseract).
/// Checks the same line near the label (stopping before adjacent columns), then scans 1-4 lines
/// beneath the label, between where its column starts and where the next column starts.
/// A box that is printed but holds zero, a dash or nothing yields `None`: the search never
/// moves on to a neighbouring box or to a mention of the box elsewhere in the document.
fn extract_money_near(text: &str, keywords: &[&str]) -> Option<i64> {
    let lines: Vec<&str> = text.lines().collect();
    let lower_lines: Vec<String> = lines.iter().map(|l| l.to_lowercase()).collect();

    for kw in keywords {
        let kw_low = kw.to_lowercase();
        for (row, low_line) in lower_lines.iter().enumerate() {
            let Some(byte_col) = find_whole_label(low_line, &kw_low) else {
                continue;
            };
            // Lowercasing keeps byte positions for the English and French text on slips.
            let line = if low_line.len() == lines[row].len() {
                lines[row]
            } else {
                low_line.as_str()
            };
            let rest = line.get(byte_col + kw_low.len()..).unwrap_or("");

            // 1. Same line, right after the label, stopping at a wide column gap (>= 4 spaces)
            let same_col = rest.split("    ").next().unwrap_or(rest);
            if let Some(c) = find_first_dollar_amount(same_col) {
                return Some(c);
            }

            // 2. Up to 4 lines below, inside this label's own column
            let chars: Vec<char> = line.chars().collect();
            let label_col = line.get(..byte_col).map_or(0, |s| s.chars().count());
            let (win_start, win_end) =
                column_bounds(&chars, label_col, label_col + kw.chars().count());
            for next_line in lines.iter().skip(row + 1).take(4) {
                let cell = column_slice(next_line, win_start, win_end);
                if let Some(c) = find_first_dollar_amount(&cell) {
                    return Some(c);
                }
                if is_empty_box_value(&cell) || starts_new_box(&cell) {
                    return None;
                }
            }

            // 3. Fallback: immediate linear window (for single-column / unwrapped OCR text)
            let joined = lower_lines[row..(row + 3).min(lines.len())].join(" ");
            if let Some(pos) = joined.find(&kw_low) {
                let tail: String = joined[pos + kw_low.len()..].chars().take(90).collect();
                if let Some(c) = find_first_dollar_amount(&tail) {
                    return Some(c);
                }
            }
        }
    }
    None
}

/// Finds a label that is not the tail of a longer number or word ("box 1" is not in "box 14").
fn find_whole_label(line: &str, label: &str) -> Option<usize> {
    let numbered = |c: char| c.is_ascii_digit();
    line.match_indices(label).map(|(i, _)| i).find(|&i| {
        let before = line[..i].chars().next_back();
        let after = line[i + label.len()..].chars().next();
        let clash_before = label.starts_with(numbered) && before.is_some_and(numbered);
        let clash_after = label.ends_with(numbered) && after.is_some_and(numbered);
        !clash_before && !clash_after
    })
}

/// The label's column: from the start of its own text run to the start of the next one.
fn column_bounds(line: &[char], label_start: usize, label_end: usize) -> (usize, usize) {
    const GAP: usize = 3;
    let blank = |i: usize| line.get(i).is_none_or(|c| *c == ' ');
    let mut start = label_start.min(line.len());
    while start > 0 && !(1..=GAP).all(|k| start < k || blank(start - k)) {
        start -= 1;
    }
    let mut end = label_end;
    while end < line.len() && !(0..GAP).all(|k| blank(end + k)) {
        end += 1;
    }
    let next = (end..line.len()).find(|&i| line[i] != ' ');
    (
        start.saturating_sub(3),
        next.map_or(end + 60, |n| n.saturating_sub(1)),
    )
}

/// Cuts a column out of a line without splitting numbers that straddle its edges.
fn column_slice(line: &str, start: usize, end: usize) -> String {
    let chars: Vec<char> = line.chars().collect();
    let (mut from, mut to) = (start.min(chars.len()), end.min(chars.len()));
    if from > 0 && chars[from - 1] != ' ' {
        while from < chars.len() && chars[from] != ' ' {
            from += 1;
        }
    }
    while to > from && to < chars.len() && chars[to - 1] != ' ' && chars[to] != ' ' {
        to += 1;
    }
    chars[from.min(to)..to].iter().collect()
}

/// "0.00", "$0.00", "-" or an em dash on its own: the box is there and empty.
fn is_empty_box_value(cell: &str) -> bool {
    cell.split_whitespace().next_back().is_some_and(|t| {
        let t = t.trim_start_matches('$');
        matches!(t, "-" | "–" | "—" | "0.00" | "0,00")
    })
}

/// A cell that opens with another box label, such as "24 EI insurable earnings" or "Box 22 ...".
fn starts_new_box(cell: &str) -> bool {
    let cell = cell.trim_start().to_lowercase();
    let cell = cell.strip_prefix("box ").unwrap_or(&cell);
    let digits = cell.chars().take_while(|c| c.is_ascii_digit()).count();
    if !(1..=2).contains(&digits) {
        return false;
    }
    // Sub-boxes carry one letter: 16A, 17A.
    let rest = &cell[digits..];
    let rest = rest
        .strip_prefix(|c: char| c.is_ascii_lowercase())
        .unwrap_or(rest);
    rest.starts_with(' ') && rest.chars().filter(|c| c.is_alphabetic()).count() >= 3
}

/// Scan a text snippet for currency numbers like `$72,500.00`, `CA$4,210.50`, `84 520.15`, or `84 520,15`.
fn find_first_dollar_amount(s: &str) -> Option<i64> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let is_dollar_sign = bytes[i] == b'$';
        let is_digit = bytes[i].is_ascii_digit();
        if is_dollar_sign || is_digit {
            let start = if is_dollar_sign { i + 1 } else { i };
            // Skip optional spaces right after '$'
            let mut s_idx = start;
            while s_idx < bytes.len() && bytes[s_idx] == b' ' {
                s_idx += 1;
            }
            let mut j = s_idx;
            while j < bytes.len() {
                let b = bytes[j];
                if b.is_ascii_digit() || b == b',' || b == b'.' {
                    j += 1;
                } else if b == b' '
                    && j + 3 < bytes.len()
                    && bytes[j + 1].is_ascii_digit()
                    && bytes[j + 2].is_ascii_digit()
                    && bytes[j + 3].is_ascii_digit()
                    && (j + 4 >= bytes.len() || !bytes[j + 4].is_ascii_digit())
                {
                    // French / CRA space thousands separator like "84 520.15"
                    j += 1;
                } else {
                    break;
                }
            }
            // A full stop after a number is punctuation: "line 10100." is not money.
            let token = s[s_idx..j].trim().trim_end_matches(['.', ',']);
            let has_decimal_or_comma_or_dollar =
                is_dollar_sign || token.contains('.') || token.contains(',') || token.contains(' ');
            if has_decimal_or_comma_or_dollar && token.chars().any(|c| c.is_ascii_digit()) {
                // Handle French decimal comma like "84 520,15" (comma followed by exactly 2 digits at end)
                let normalized = if !token.contains('.')
                    && token.len() >= 3
                    && token.as_bytes()[token.len() - 3] == b','
                    && token.as_bytes()[token.len() - 2].is_ascii_digit()
                    && token.as_bytes()[token.len() - 1].is_ascii_digit()
                {
                    let mut chars: Vec<char> = token.chars().collect();
                    let idx_comma = chars.len() - 3;
                    chars[idx_comma] = '.';
                    chars.into_iter().collect::<String>()
                } else {
                    token.to_string()
                };
                let clean: String = normalized
                    .chars()
                    .filter(|c| c.is_ascii_digit() || *c == '.')
                    .collect();
                if let Ok(val) = clean.parse::<f64>() {
                    let looks_like_year = !is_dollar_sign
                        && !normalized.contains('.')
                        && (1990.0..=2035.0).contains(&val);
                    // Also ignore bare small integers like box numbers "14", "16", "22" unless preceded by $
                    let looks_like_box_num =
                        !is_dollar_sign && !normalized.contains('.') && val < 100.0;
                    if !looks_like_year && !looks_like_box_num && val > 0.0 && val < 50_000_000.0 {
                        return Some((val * 100.0).round() as i64);
                    }
                }
            }
            i = j.max(i + 1);
        } else {
            i += 1;
        }
    }
    None
}

fn find_largest_dollar_amount(s: &str) -> Option<i64> {
    let mut best: Option<i64> = None;
    for line in s.lines() {
        if let Some(c) = find_first_dollar_amount(line) {
            if best.map(|b| c > b).unwrap_or(true) {
                best = Some(c);
            }
        }
    }
    best
}

pub fn parse_tax_text(
    filename: &str,
    method: &str,
    text: &str,
    default_currency: Currency,
) -> ExtractedDocument {
    let lower = text.to_lowercase();
    let fname_low = filename.to_lowercase();
    let institution = detect_institution(&lower, &fname_low);
    let mut fields = Vec::new();
    let mut expense_category = None;

    let kind = if lower.contains("relevé 1")
        || lower.contains("releve 1")
        || lower.contains("rl-1")
        || lower.contains("revenu québec")
        || lower.contains("revenu quebec")
        || fname_low.contains("rl1")
        || fname_low.contains("rl-1")
    {
        if let Some(c) = extract_money_near(
            text,
            &["box a", "case a", "revenus d'emploi", "employment income"],
        ) {
            fields.push(ExtractedField {
                key: "t4.employment".into(),
                label: "RL-1 Box A Employment Income".into(),
                amount_cents: c,
                currency: Currency::CAD,
            });
        }
        if let Some(c) = extract_money_near(
            text,
            &[
                "box e",
                "case e",
                "impôt du québec",
                "quebec income tax",
                "québec income tax",
            ],
        ) {
            fields.push(ExtractedField {
                key: "rl1.qc_tax".into(),
                label: "RL-1 Box E Quebec Tax Deducted (Line 43800)".into(),
                amount_cents: c,
                currency: Currency::CAD,
            });
        }
        DocKind::CaRl1
    } else if lower.contains("t5008")
        || lower.contains("statement of securities transactions")
        || fname_low.contains("t5008")
    {
        let proceeds = extract_money_near(text, &["box 21", "proceeds of disposition", "proceeds"]);
        let book_val = extract_money_near(text, &["box 20", "cost or book value", "book value"]);
        if let Some(p) = proceeds {
            let cost = book_val.unwrap_or(0);
            let gain = (p - cost).max(0);
            fields.push(ExtractedField {
                key: "t5008.cap_gain".into(),
                label: if book_val.is_some() {
                    "T5008 Net Capital Gain (Box 21 - Box 20)".into()
                } else {
                    "T5008 Proceeds (Box 20 Cost Blank — Verify ACB!)".into()
                },
                amount_cents: gain,
                currency: Currency::CAD,
            });
        }
        DocKind::CaT5008
    } else if !(lower.contains("t4fhsa")
        || lower.contains("fhsa")
        || fname_low.contains("t4fhsa")
        || fname_low.contains("fhsa"))
        && (lower.contains("statement of remuneration paid")
            || lower.contains("t4 ")
            || lower.contains("t4\n")
            || lower.contains("box 14")
            || lower.contains("employment income - box 14")
            || (fname_low.contains("t4")
                && !fname_low.contains("t4rsp")
                && !fname_low.contains("t4rif")))
    {
        if let Some(c) = extract_money_near(
            text,
            &[
                "14 employment income",
                "employment income",
                "revenus d'emploi",
                "box 14",
                "line 10100",
            ],
        ) {
            fields.push(ExtractedField {
                key: "t4.employment".into(),
                label: "T4 Box 14 — Employment Income".into(),
                amount_cents: c,
                currency: Currency::CAD,
            });
        }
        if let Some(c) = extract_money_near(
            text,
            &[
                "22 income tax deducted",
                "income tax deducted",
                "impôt sur le revenu retenu",
                "box 22",
                "tax deducted",
            ],
        ) {
            fields.push(ExtractedField {
                key: "t4.tax_withheld".into(),
                label: "T4 Box 22 — Income Tax Deducted".into(),
                amount_cents: c,
                currency: Currency::CAD,
            });
        }
        if let Some(c) = extract_money_near(
            text,
            &[
                "20 rpp contributions",
                "rpp contributions",
                "cotisations à un rpa",
                "box 20",
            ],
        ) {
            fields.push(ExtractedField {
                key: "t4.rpp_box20".into(),
                label: "T4 Box 20 — RPP Pension Contributions (Line 20700)".into(),
                amount_cents: c,
                currency: Currency::CAD,
            });
        }
        if let Some(c) = extract_money_near(
            text,
            &[
                "52 pension adjustment",
                "pension adjustment",
                "facteur d'équivalence",
                "box 52",
            ],
        ) {
            fields.push(ExtractedField {
                key: "t4.pa_box52".into(),
                label: "T4 Box 52 — Pension Adjustment / DPSP PA (2027 Room)".into(),
                amount_cents: c,
                currency: Currency::CAD,
            });
        }
        DocKind::CaT4
    } else if lower.contains("w-2") || lower.contains("wage and tax statement") {
        if let Some(c) = extract_money_near(text, &["wages, tips", "box 1", "wages"]) {
            fields.push(ExtractedField {
                key: "w2.wages".into(),
                label: "W-2 Box 1 — Wages, tips, other comp".into(),
                amount_cents: c,
                currency: Currency::USD,
            });
        }
        if let Some(c) = extract_money_near(
            text,
            &["federal income tax withheld", "box 2", "tax withheld"],
        ) {
            fields.push(ExtractedField {
                key: "w2.withheld".into(),
                label: "W-2 Box 2 — Federal Tax Withheld".into(),
                amount_cents: c,
                currency: Currency::USD,
            });
        }
        if let Some(c) = extract_money_near(
            text,
            &[
                "box 12d",
                "box 12 code d",
                "code d",
                "12a d",
                "401(k)",
                "401k",
                "box 12 code e",
                "403(b)",
                "code aa",
            ],
        ) {
            fields.push(ExtractedField {
                key: "w2.box12_401k".into(),
                label: "W-2 Box 12 (Code D/E) — 401(k) / 403(b) Deferral".into(),
                amount_cents: c,
                currency: Currency::USD,
            });
        }
        if let Some(c) = extract_money_near(
            text,
            &["box 12w", "box 12 code w", "code w", "employer hsa"],
        ) {
            fields.push(ExtractedField {
                key: "w2.box12_hsa".into(),
                label: "W-2 Box 12 (Code W) — HSA Contribution".into(),
                amount_cents: c,
                currency: Currency::USD,
            });
        }
        if let Some(c) = extract_money_near(text, &["state income tax", "box 17"]) {
            fields.push(ExtractedField {
                key: "w2.state_withheld".into(),
                label: "W-2 Box 17 — State Income Tax Withheld".into(),
                amount_cents: c,
                currency: Currency::USD,
            });
        }
        DocKind::UsW2
    } else if lower.contains("1099-nec")
        || lower.contains("1099-k")
        || lower.contains("nonemployee compensation")
    {
        if let Some(c) = extract_money_near(
            text,
            &["nonemployee compensation", "gross amount", "box 1", "total"],
        ) {
            fields.push(ExtractedField {
                key: "1099.freelance_gross".into(),
                label: "1099-NEC / 1099-K Gross Compensation".into(),
                amount_cents: c,
                currency: Currency::USD,
            });
        }
        DocKind::Us1099Nec
    } else if lower.contains("1099-int") || lower.contains("1099-div") || lower.contains("t5 ") {
        let cur = if lower.contains("t5 ") || lower.contains("cad") {
            Currency::CAD
        } else {
            default_currency
        };
        // Canadian dividends have their own boxes and their own tax credit, so they can't be read as interest.
        let t5 = lower.contains("t5 ");
        if t5 {
            for (key, label, names) in [
                (
                    "inv.ca.eligible_div",
                    "T5 Box 24 Eligible Dividends",
                    ["actual amount of eligible dividends", "box 24"],
                ),
                (
                    "inv.ca.other_div",
                    "T5 Box 10 Other Dividends",
                    [
                        "actual amount of dividends other than eligible dividends",
                        "box 10",
                    ],
                ),
            ] {
                if let Some(c) = extract_money_near(text, &names).filter(|c| *c > 0) {
                    fields.push(ExtractedField {
                        key: key.into(),
                        label: label.into(),
                        amount_cents: c,
                        currency: cur,
                    });
                }
            }
        }
        let interest_names: &[&str] = if t5 {
            &["interest from canadian sources", "box 13"]
        } else {
            &["interest", "dividends", "box 1", "box 13", "total"]
        };
        if let Some(c) = extract_money_near(text, interest_names) {
            fields.push(ExtractedField {
                key: "inv.interest_div".into(),
                label: "Interest / Dividends".into(),
                amount_cents: c,
                currency: cur,
            });
        }
        DocKind::InvestmentSlip
    } else if lower.contains("rrsp")
        || lower.contains("reer")
        || lower.contains("fhsa")
        || lower.contains("t4fhsa")
        || lower.contains("celiapp")
        || lower.contains("first home savings")
        || lower.contains("dpsp")
        || lower.contains("deferred profit sharing")
        || lower.contains("solo 401")
        || lower.contains("401(k)")
        || lower.contains("401k")
        || lower.contains("403(b)")
        || lower.contains("form 5498")
        || lower.contains("5498-sa")
        || lower.contains("ira contribution")
        || lower.contains("roth ira")
        || lower.contains("sep ira")
        || lower.contains("sep-ira")
        || lower.contains("hsa contribution")
        || lower.contains("health savings account")
        || fname_low.contains("rrsp")
        || fname_low.contains("fhsa")
        || fname_low.contains("5498")
        || fname_low.contains("401k")
        || fname_low.contains("ira")
        || fname_low.contains("hsa")
    {
        let is_ca_ret = lower.contains("rrsp")
            || lower.contains("reer")
            || lower.contains("fhsa")
            || lower.contains("t4fhsa")
            || lower.contains("celiapp")
            || lower.contains("first home savings")
            || lower.contains("dpsp")
            || lower.contains("deferred profit sharing")
            || fname_low.contains("rrsp")
            || fname_low.contains("fhsa");
        let cur = if is_ca_ret {
            Currency::CAD
        } else {
            Currency::USD
        };

        let (field_key, field_label) = if is_ca_ret {
            if lower.contains("fhsa")
                || lower.contains("t4fhsa")
                || lower.contains("celiapp")
                || lower.contains("first home savings")
                || fname_low.contains("fhsa")
            {
                ("ret.ca.fhsa", "FHSA Contribution (T4FHSA / Receipt)")
            } else if lower.contains("spousal")
                || lower.contains("common-law partner")
                || lower.contains("conjoint")
            {
                ("ret.ca.spousal_rrsp", "Spousal RRSP Contribution")
            } else if lower.contains("dpsp") || lower.contains("deferred profit sharing") {
                ("ret.ca.dpsp", "Employer DPSP Pension Adjustment (Box 52)")
            } else if lower.contains("group rrsp") || lower.contains("grrsp") {
                ("ret.ca.group_rrsp", "Group RRSP Contribution")
            } else {
                ("ret.ca.rrsp", "Personal RRSP Contribution")
            }
        } else if lower.contains("5498-sa")
            || lower.contains("hsa")
            || lower.contains("health savings account")
            || fname_low.contains("hsa")
        {
            if lower.contains("family") {
                (
                    "ret.us.hsa_family",
                    "HSA Contribution — Family HDHP (Form 5498-SA)",
                )
            } else {
                ("ret.us.hsa", "HSA Contribution — Self-Only (Form 5498-SA)")
            }
        } else if lower.contains("roth ira") || lower.contains("box 10") {
            (
                "ret.us.roth_ira",
                "Roth IRA Contribution (Form 5498 Box 10)",
            )
        } else if lower.contains("solo 401")
            || lower.contains("sep-ira")
            || lower.contains("sep ira")
            || lower.contains("box 8")
        {
            (
                "ret.us.solo401k",
                "Solo 401(k) / SEP-IRA Contribution (Form 5498 Box 8)",
            )
        } else if lower.contains("401(k)")
            || lower.contains("401k")
            || lower.contains("403(b)")
            || fname_low.contains("401k")
        {
            ("ret.us.401k", "Workplace 401(k) / 403(b) Contribution")
        } else {
            (
                "ret.us.trad_ira",
                "Traditional IRA Contribution (Form 5498 Box 1)",
            )
        };

        // Check explicit total or IRS/CRA box numbers first; sum Mar-Dec + First 60 Days if split
        let total_amt = extract_money_near(
            text,
            &[
                "total contribution",
                "total contributions",
                "total rrsp",
                "total fhsa",
                "total amount",
                "total deductible",
                "box 18", // T4FHSA Box 18 contributions
                "box 10", // Form 5498 Box 10 Roth IRA contributions
                "box 8",  // Form 5498 Box 8 SEP contributions
                "box 2",  // Form 5498-SA Box 2 Total HSA contributions
                "box 1",  // Form 5498 Box 1 IRA contributions
                "ira contributions",
                "roth ira contributions",
                "sep contributions",
                "contribution amount",
                "amount contributed",
            ],
        );
        let amount = if let Some(t) = total_amt {
            Some(t)
        } else {
            let mar_dec =
                extract_money_near(text, &["march", "mar ", "remainder of year", "mar-dec"]);
            let first_60 =
                extract_money_near(text, &["first 60 days", "60 days", "january", "jan-feb"]);
            match (mar_dec, first_60) {
                (Some(a), Some(b)) if a != b => Some(a + b),
                (Some(a), _) => Some(a),
                (_, Some(b)) => Some(b),
                (None, None) => extract_money_near(text, &["contribution", "amount", "total"])
                    .or_else(|| find_largest_dollar_amount(text)),
            }
        };

        if let Some(c) = amount {
            let inst_suffix = institution
                .as_deref()
                .map(|i| format!(" — {i}"))
                .unwrap_or_default();
            fields.push(ExtractedField {
                key: field_key.into(),
                label: format!("{field_label}{inst_suffix}"),
                amount_cents: c,
                currency: cur,
            });
        }
        DocKind::RetirementReceipt
    } else if lower.contains("official donation receipt")
        || lower.contains("charitable registration")
        || lower.contains("501(c)(3)")
        || lower.contains("donation receipt")
        || lower.contains("charitable donation")
        || lower.contains("eligible amount of gift")
    {
        let cur = if lower.contains("cra")
            || lower.contains("cad")
            || lower.contains("ca$")
            || lower.contains("rr0001")
        {
            Currency::CAD
        } else {
            default_currency
        };
        if let Some(c) = extract_money_near(
            text,
            &[
                "eligible amount",
                "donation amount",
                "gift amount",
                "total donation",
                "amount",
                "total",
            ],
        )
        .or_else(|| find_largest_dollar_amount(text))
        {
            fields.push(ExtractedField {
                key: "credit.charity".into(),
                label: "Eligible Charitable Donation".into(),
                amount_cents: c,
                currency: cur,
            });
        }
        DocKind::CharityReceipt
    } else if lower.contains("dental")
        || lower.contains("dentist")
        || lower.contains("pharmacy")
        || lower.contains("prescription")
        || lower.contains("optometry")
        || lower.contains("physiotherapy")
        || lower.contains("chiropractic")
        || lower.contains("medical receipt")
        || lower.contains("patient responsibility")
        || lower.contains("clinic")
    {
        let cur = if lower.contains("cad")
            || lower.contains("ca$")
            || lower.contains("bc")
            || lower.contains("ontario")
        {
            Currency::CAD
        } else {
            default_currency
        };
        if let Some(c) = extract_money_near(
            text,
            &[
                "patient paid",
                "patient responsibility",
                "amount paid",
                "total paid",
                "balance paid",
                "total",
            ],
        )
        .or_else(|| find_largest_dollar_amount(text))
        {
            fields.push(ExtractedField {
                key: "credit.medical".into(),
                label: "Eligible Medical Expense".into(),
                amount_cents: c,
                currency: cur,
            });
        }
        DocKind::MedicalReceipt
    } else if lower.contains("invoice")
        || lower.contains("receipt")
        || lower.contains("total")
        || lower.contains("amount paid")
        || lower.contains("subtotal")
    {
        let cat = if lower.contains("gpu")
            || lower.contains("rtx")
            || lower.contains("wacom")
            || lower.contains("monitor")
            || lower.contains("macbook")
            || lower.contains("hardware")
            || lower.contains("computer")
        {
            "hardware"
        } else if lower.contains("cloud")
            || lower.contains("anthropic")
            || lower.contains("openai")
            || lower.contains("aws")
            || lower.contains("software")
            || lower.contains("hosting")
        {
            "software"
        } else if lower.contains("internet")
            || lower.contains("fiber")
            || lower.contains("studio")
            || lower.contains("rent")
        {
            "studio"
        } else if lower.contains("contractor")
            || lower.contains("upwork")
            || lower.contains("freelance")
        {
            "contractor"
        } else if lower.contains("stripe") || lower.contains("gumroad") || lower.contains("fee") {
            "fee"
        } else {
            "other"
        };
        expense_category = Some(cat.to_string());
        let cur = if lower.contains("cad")
            || lower.contains("ca$")
            || lower.contains("gst")
            || lower.contains("pst")
        {
            Currency::CAD
        } else {
            default_currency
        };
        if let Some(c) = extract_money_near(
            text,
            &[
                "total paid",
                "amount paid",
                "grand total",
                "total",
                "balance due",
            ],
        )
        .or_else(|| find_largest_dollar_amount(text))
        {
            fields.push(ExtractedField {
                key: format!("expense.{cat}"),
                label: format!("Business Expense ({cat})"),
                amount_cents: c,
                currency: cur,
            });
        }
        DocKind::BusinessReceipt
    } else {
        if let Some(c) = find_largest_dollar_amount(text) {
            fields.push(ExtractedField {
                key: "expense.other".into(),
                label: "Detected Dollar Amount".into(),
                amount_cents: c,
                currency: default_currency,
            });
        }
        DocKind::Unknown
    };

    let preview: String = text.chars().take(1_200).collect();
    ExtractedDocument {
        filename: filename.to_string(),
        method: method.to_string(),
        kind,
        institution,
        fields,
        csv_summary: None,
        expense_category,
        raw_text_preview: preview,
        applied: false,
    }
}

/// 100% in-memory document intake (works identically in WebAssembly browser tabs and desktop).
pub fn ingest_bytes(
    filename: &str,
    bytes: &[u8],
    target_currency: Currency,
    fx: FxRate,
) -> Result<ExtractedDocument, String> {
    if bytes.len() as u64 > MAX_DOC_BYTES {
        return Err(format!(
            "File exceeds 25 MiB local intake safety limit ({} bytes).",
            bytes.len()
        ));
    }
    let ext = Path::new(filename)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();

    if ext == "csv" {
        let sum = import_creator_csv(bytes, target_currency, fx)?;
        let exp_total = sum.expenses.total(target_currency).cents;
        let fields = vec![
            ExtractedField {
                key: "csv.freelance_gross".into(),
                label: format!("Creator Gross Receipts ({} rows)", sum.rows_processed),
                amount_cents: sum.freelance_gross_cents,
                currency: target_currency,
            },
            ExtractedField {
                key: "csv.expenses_total".into(),
                label: "Categorized Business Write-Offs".into(),
                amount_cents: exp_total,
                currency: target_currency,
            },
        ];
        return Ok(ExtractedDocument {
            filename: filename.to_string(),
            method: "BROWSER LOCAL CSV".into(),
            kind: DocKind::CreatorCsv,
            institution: None,
            fields,
            csv_summary: Some(sum),
            expense_category: None,
            raw_text_preview:
                "Structured CSV parsed locally inside your browser with zero uploads.".into(),
            applied: false,
        });
    }

    let (method, text) = match ext.as_str() {
        "txt" => (
            "BROWSER LOCAL TEXT".to_string(),
            String::from_utf8_lossy(bytes).to_string(),
        ),
        "pdf" => {
            let extracted = extract_pdf_layout_text(bytes)?;
            if extracted.trim().len() < 15 {
                return Err("This PDF is a scanned picture with no readable text. TaxCraft can't read pictures in the browser yet, so please type the amounts in.".into());
            }
            ("BROWSER LOCAL PDF".to_string(), extracted)
        }
        _ => {
            return Err("TaxCraft can read PDF, CSV and TXT files in the browser. Photos aren't supported here yet.".into());
        }
    };

    Ok(parse_tax_text(filename, &method, &text, target_currency))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn ingest_file(
    path: &Path,
    target_currency: Currency,
    fx: FxRate,
) -> Result<ExtractedDocument, String> {
    let meta = fs::symlink_metadata(path).map_err(|e| format!("Cannot inspect file: {e}"))?;
    if meta.file_type().is_symlink() {
        return Err("Refusing to ingest symbolic link for security reasons.".into());
    }
    if !meta.file_type().is_file() {
        return Err("Input path must be a regular file.".into());
    }
    if meta.len() > MAX_DOC_BYTES {
        return Err(format!(
            "File exceeds 25 MiB local intake safety limit ({} bytes).",
            meta.len()
        ));
    }

    let filename = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("document")
        .to_string();
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();

    if ext == "csv" {
        let f = fs::File::open(path).map_err(|e| format!("Cannot open CSV: {e}"))?;
        let sum = import_creator_csv(f, target_currency, fx)?;
        let exp_total = sum.expenses.total(target_currency).cents;
        let fields = vec![
            ExtractedField {
                key: "csv.freelance_gross".into(),
                label: format!("Creator Gross Receipts ({} rows)", sum.rows_processed),
                amount_cents: sum.freelance_gross_cents,
                currency: target_currency,
            },
            ExtractedField {
                key: "csv.expenses_total".into(),
                label: "Categorized Business Write-Offs".into(),
                amount_cents: exp_total,
                currency: target_currency,
            },
        ];
        return Ok(ExtractedDocument {
            filename,
            method: "LOCAL CSV".into(),
            kind: DocKind::CreatorCsv,
            institution: None,
            fields,
            csv_summary: Some(sum),
            expense_category: None,
            raw_text_preview: "Structured CSV parsed locally with zero cloud uploads.".into(),
            applied: false,
        });
    }

    let (method, text) = match ext.as_str() {
        "pdf" => {
            // Same reader as the browser first, then the external tools if they are installed.
            let own = fs::read(path)
                .ok()
                .and_then(|b| extract_pdf_layout_text(&b).ok());
            let text = own
                .filter(|t| t.trim().len() >= 30)
                .or_else(|| run_pdftotext(path).ok().filter(|t| t.trim().len() >= 30));
            match text {
                Some(t) => ("LOCAL PDF TEXT".to_string(), t),
                None => (
                    "LOCAL PDF + TESSERACT OCR".to_string(),
                    run_pdf_ocr_fallback(path)?,
                ),
            }
        }
        "png" | "jpg" | "jpeg" | "webp" | "tif" | "tiff" | "bmp" => {
            let ocr = run_tesseract_file(path)?;
            ("LOCAL TESSERACT OCR".to_string(), ocr)
        }
        "txt" => {
            let t = fs::read_to_string(path).map_err(|e| format!("Cannot read text file: {e}"))?;
            ("LOCAL TEXT".to_string(), t)
        }
        _ => {
            return Err(format!(
                "Unsupported file type '.{ext}'. Drop a PDF, PNG/JPG photo, CSV, or TXT tax slip."
            ));
        }
    };

    Ok(parse_tax_text(&filename, &method, &text, target_currency))
}

pub fn add_expense_by_category(expenses: &mut CreatorExpenses, cat: &str, cents: i64) {
    match cat {
        "hardware" => expenses.hardware_equipment_cents += cents,
        "software" => expenses.software_cloud_cents += cents,
        "studio" => expenses.home_studio_cents += cents,
        "contractor" => expenses.contractors_cents += cents,
        "fee" => expenses.platform_fees_cents += cents,
        _ => expenses.other_cents += cents,
    }
}

pub fn convert_field_cents(field: &ExtractedField, target: Currency, fx: FxRate) -> i64 {
    fx.convert(
        Money::from_cents(field.amount_cents, field.currency),
        target,
    )
    .cents
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_w2_text() {
        let sample = "Form W-2 Wage and Tax Statement 2026\nBox 1 Wages, tips, other compensation: $84,500.00\nBox 2 Federal income tax withheld: $14,250.00";
        let doc = parse_tax_text("w2_2026.pdf", "LOCAL PDF TEXT", sample, Currency::USD);
        assert_eq!(doc.kind, DocKind::UsW2);
        assert_eq!(doc.fields.len(), 2);
        assert_eq!(doc.fields[0].amount_cents, 84_500_00);
        assert_eq!(doc.fields[1].amount_cents, 14_250_00);
    }

    #[test]
    fn t5_dividends_are_not_read_as_interest() {
        let sample = "T5 Statement of Investment Income 2026\nBox 24 Actual amount of eligible dividends: $1,000.00\nBox 25 Taxable amount of eligible dividends: $1,380.00\nBox 10 Actual amount of dividends other than eligible dividends: $400.00\nBox 11 Taxable amount: $460.00\nBox 13 Interest from Canadian sources: $75.00";
        let doc = parse_tax_text("t5.pdf", "TEXT", sample, Currency::CAD);
        let got: Vec<_> = doc
            .fields
            .iter()
            .map(|f| (f.key.as_str(), f.amount_cents))
            .collect();
        assert_eq!(
            got,
            [
                ("inv.ca.eligible_div", 1_000_00),
                ("inv.ca.other_div", 400_00),
                ("inv.interest_div", 75_00)
            ]
        );
    }

    #[test]
    fn parses_ca_t4_with_box20_and_box52() {
        let sample = "T4 Statement of Remuneration Paid 2026\nBox 14 Employment income: $92,400.00\nBox 22 Income tax deducted: $21,300.00\nBox 20 RPP contributions: $4,200.00\nBox 52 Pension adjustment: $8,400.00";
        let doc = parse_tax_text("t4_2026.png", "LOCAL TESSERACT OCR", sample, Currency::CAD);
        assert_eq!(doc.kind, DocKind::CaT4);
        assert_eq!(doc.fields.len(), 4);
        assert_eq!(doc.fields[0].amount_cents, 92_400_00);
        assert_eq!(doc.fields[1].amount_cents, 21_300_00);
        assert_eq!(doc.fields[2].amount_cents, 4_200_00);
        assert_eq!(doc.fields[3].amount_cents, 8_400_00);
    }

    #[test]
    fn parses_quebec_rl1_medical_and_charity() {
        let rl1 = "Relevé 1 (RL-1) Revenu Québec 2026\nBox A Employment income: $78,000.00\nBox E Quebec income tax withheld: $11,200.00";
        let d_rl1 = parse_tax_text("rl1_2026.pdf", "LOCAL PDF TEXT", rl1, Currency::CAD);
        assert_eq!(d_rl1.kind, DocKind::CaRl1);
        assert_eq!(d_rl1.fields[1].key, "rl1.qc_tax");
        assert_eq!(d_rl1.fields[1].amount_cents, 11_200_00);

        let med = "Pacific Dental Clinic - Medical Receipt\nRoot Canal & Crown\nPatient Paid: CA$1,450.00";
        let d_med = parse_tax_text("dental.jpg", "LOCAL TESSERACT OCR", med, Currency::CAD);
        assert_eq!(d_med.kind, DocKind::MedicalReceipt);
        assert_eq!(d_med.fields[0].key, "credit.medical");
        assert_eq!(d_med.fields[0].amount_cents, 1_450_00);

        let ch = "Official Donation Receipt for Income Tax Purposes\nCharitable Registration #123456789 RR0001\nEligible Amount of Gift: $1,200.00";
        let d_ch = parse_tax_text("redcross.pdf", "LOCAL PDF TEXT", ch, Currency::CAD);
        assert_eq!(d_ch.kind, DocKind::CharityReceipt);
        assert_eq!(d_ch.fields[0].key, "credit.charity");
        assert_eq!(d_ch.fields[0].amount_cents, 1_200_00);
    }

    #[test]
    fn parses_multicolumn_cra_t4_layout_accurately() {
        // Real pdftotext -layout multi-column CRA T4 structure where values sit 2 lines below headers!
        let cra_layout = "\
T4 Statement of Remuneration Paid                                  Year 2026
14 Employment income              16 Employee's CPP contributions    22 Income tax deducted
   Revenus d'emploi                  Cotisations au RPC                 Impôt sur le revenu retenu
        84 520.15                         4,034.10                           18,210.40

20 RPP contributions              52 Pension adjustment
        3,200.00                          6,400.00
";
        let doc = parse_tax_text(
            "T4_2026_real.pdf",
            "LOCAL PDF TEXT",
            cra_layout,
            Currency::CAD,
        );
        assert_eq!(doc.kind, DocKind::CaT4);
        let emp = doc
            .fields
            .iter()
            .find(|f| f.key == "t4.employment")
            .unwrap();
        let tax = doc
            .fields
            .iter()
            .find(|f| f.key == "t4.tax_withheld")
            .unwrap();
        let rpp = doc.fields.iter().find(|f| f.key == "t4.rpp_box20").unwrap();
        let pa = doc.fields.iter().find(|f| f.key == "t4.pa_box52").unwrap();
        assert_eq!(emp.amount_cents, 84_520_15);
        assert_eq!(tax.amount_cents, 18_210_40);
        assert_eq!(rpp.amount_cents, 3_200_00);
        assert_eq!(pa.amount_cents, 6_400_00);
    }

    #[test]
    fn t4_ignores_box_mentions_in_notes_and_empty_boxes() {
        let slip = "\
Statement of Remuneration Paid                                                          T4
Employer's name                    14 Employment income              22 Income tax deducted
SAMPLE LTD.                                     65,000.00                          9,246.62
                                   16 Employee's CPP                 24 EI insurable earnings
                                                 3,659.25                         65,000.00
                                   20 RPP contributions              52 Pension adjustment
                                                     0.00                                 —
Benefits are already included in Box 14.
24 / 26   Pensionable earnings   $65,000.00   Matches Box 14 up to the ceilings ($68,900 for EI)
Box 52 limits: $37,000.00
";
        let doc = parse_tax_text("slip.pdf", "TEST", slip, Currency::CAD);
        let got: Vec<_> = doc
            .fields
            .iter()
            .map(|f| (f.key.as_str(), f.amount_cents))
            .collect();
        assert_eq!(
            got,
            [("t4.employment", 65_000_00), ("t4.tax_withheld", 9_246_62)]
        );
    }

    #[test]
    fn line_numbers_in_instructions_are_not_money() {
        let back = "T4 Statement of Remuneration Paid\n14 - Employment income: Report on line 10100. \n22 - Income tax deducted: Report on line 43700.\n20 - RPP contributions: line 20700, see guide.";
        let doc = parse_tax_text("blank.pdf", "TEST", back, Currency::CAD);
        assert_eq!(doc.fields.len(), 0, "{:?}", doc.fields);
    }

    #[test]
    fn blank_box_never_borrows_the_box_below() {
        let slip = "\
T4 Statement of Remuneration Paid
14 Employment income              22 Income tax deducted

        48,000.00
16 Employee's CPP                 24 EI insurable earnings
         2,500.00                         48,000.00
";
        let doc = parse_tax_text("slip.pdf", "TEST", slip, Currency::CAD);
        let got: Vec<_> = doc
            .fields
            .iter()
            .map(|f| (f.key.as_str(), f.amount_cents))
            .collect();
        assert_eq!(got, [("t4.employment", 48_000_00)]);
    }

    #[test]
    fn parses_rrsp_fhsa_and_5498_receipts_with_institution() {
        let ws_rrsp = "Wealthsimple Investments Inc.\nOfficial RRSP Contribution Receipt\nMarch 2 to December 31, 2026: $6,500.00\nFirst 60 days of 2027: $2,500.00\nTotal Contribution: $9,000.00";
        let d1 = parse_tax_text("ws_rrsp_2026.pdf", "LOCAL PDF TEXT", ws_rrsp, Currency::CAD);
        assert_eq!(d1.kind, DocKind::RetirementReceipt);
        assert_eq!(d1.institution.as_deref(), Some("Wealthsimple"));
        assert_eq!(d1.fields[0].key, "ret.ca.rrsp");
        assert_eq!(d1.fields[0].amount_cents, 9_000_00);

        let sl_group =
            "Sun Life Financial\nGroup RRSP Contribution Receipt\nContribution Amount: CA$4,800.00";
        let d2 = parse_tax_text(
            "sunlife_grrsp.pdf",
            "LOCAL PDF TEXT",
            sl_group,
            Currency::CAD,
        );
        assert_eq!(d2.institution.as_deref(), Some("Sun Life"));
        assert_eq!(d2.fields[0].key, "ret.ca.group_rrsp");
        assert_eq!(d2.fields[0].amount_cents, 4_800_00);

        let fhsa = "Questrade Inc.\nT4FHSA First Home Savings Account Statement\nBox 18 Contributions: $8,000.00";
        let d3 = parse_tax_text(
            "questrade_t4fhsa.pdf",
            "LOCAL PDF TEXT",
            fhsa,
            Currency::CAD,
        );
        assert_eq!(d3.institution.as_deref(), Some("Questrade"));
        assert_eq!(d3.fields[0].key, "ret.ca.fhsa");
        assert_eq!(d3.fields[0].amount_cents, 8_000_00);
    }

    #[test]
    fn parses_us_w2_box12_and_form_5498_hsa() {
        let w2 = "Form W-2 Wage and Tax Statement 2026\nBox 1 Wages, tips: $115,000.00\nBox 2 Federal income tax withheld: $19,800.00\nBox 12 Code D 401(k): $18,500.00\nBox 17 State income tax: $4,200.00";
        let dw = parse_tax_text("w2_job1.pdf", "LOCAL PDF TEXT", w2, Currency::USD);
        assert_eq!(dw.kind, DocKind::UsW2);
        assert_eq!(
            dw.fields
                .iter()
                .find(|f| f.key == "w2.box12_401k")
                .unwrap()
                .amount_cents,
            18_500_00
        );
        assert_eq!(
            dw.fields
                .iter()
                .find(|f| f.key == "w2.state_withheld")
                .unwrap()
                .amount_cents,
            4_200_00
        );

        let f5498 = "Fidelity Investments\nForm 5498 IRA Contribution Information 2026\nBox 1 IRA contributions: $7,500.00";
        let d_ira = parse_tax_text("fidelity_5498.pdf", "LOCAL PDF TEXT", f5498, Currency::USD);
        assert_eq!(d_ira.kind, DocKind::RetirementReceipt);
        assert_eq!(d_ira.institution.as_deref(), Some("Fidelity"));
        assert_eq!(d_ira.fields[0].key, "ret.us.trad_ira");
        assert_eq!(d_ira.fields[0].amount_cents, 7_500_00);

        let hsa = "Vanguard Health Savings Account\nForm 5498-SA (Family HDHP)\nBox 2 Total contributions made in 2026: $8,750.00";
        let d_hsa = parse_tax_text("vanguard_5498sa.pdf", "LOCAL PDF TEXT", hsa, Currency::USD);
        assert_eq!(d_hsa.institution.as_deref(), Some("Vanguard"));
        assert_eq!(d_hsa.fields[0].key, "ret.us.hsa_family");
        assert_eq!(d_hsa.fields[0].amount_cents, 8_750_00);
    }

    #[test]
    fn parses_hardware_receipt() {
        let sample = "RECEIPT - Memory Express BC\nNVIDIA RTX 5090 Workstation GPU\nGST + PST included\nTotal Paid: CA$3,199.99";
        let doc = parse_tax_text(
            "rtx_receipt.jpg",
            "LOCAL TESSERACT OCR",
            sample,
            Currency::CAD,
        );
        assert_eq!(doc.kind, DocKind::BusinessReceipt);
        assert_eq!(doc.expense_category.as_deref(), Some("hardware"));
        assert_eq!(doc.fields[0].amount_cents, 3_199_99);
    }
}
