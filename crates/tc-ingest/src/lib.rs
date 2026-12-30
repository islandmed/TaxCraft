#![forbid(unsafe_code)]

pub mod brokerage;
pub mod ocr;
pub mod pdf_text;

use serde::{Deserialize, Serialize};
use std::io::Read;
use tc_core::{Currency, FxRate, Money};
use tc_rules::CreatorExpenses;

#[derive(Debug, Clone, Deserialize)]
struct CsvTxRow {
    #[serde(default)]
    date: String,
    #[serde(default)]
    source: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    category: String,
    #[serde(default)]
    currency: String,
    amount: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IngestSummary {
    pub target_currency: Currency,
    pub rows_processed: usize,
    pub freelance_gross_cents: i64,
    pub expenses: CreatorExpenses,
    pub sources_seen: Vec<String>,
}

pub fn import_creator_csv<R: Read>(
    reader: R,
    target_currency: Currency,
    fx: FxRate,
) -> Result<IngestSummary, String> {
    let mut rdr = csv::ReaderBuilder::new()
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(reader);

    let mut summary = IngestSummary {
        target_currency,
        rows_processed: 0,
        freelance_gross_cents: 0,
        expenses: CreatorExpenses::default(),
        sources_seen: Vec::new(),
    };

    for result in rdr.deserialize::<CsvTxRow>() {
        let row = result.map_err(|e| format!("CSV parse error: {e}"))?;
        let _ = &row.date;
        summary.rows_processed += 1;
        if !row.source.is_empty() && !summary.sources_seen.contains(&row.source) {
            summary.sources_seen.push(row.source.clone());
        }

        let row_cur = match row.currency.trim().to_uppercase().as_str() {
            "CAD" | "CA$" => Currency::CAD,
            _ => Currency::USD,
        };
        let cents_raw = (row.amount * 100.0).round() as i64;
        let converted = fx.convert(Money::from_cents(cents_raw.abs(), row_cur), target_currency);

        let cat = format!("{} {} {}", row.category, row.source, row.description).to_lowercase();
        let is_income = row.amount > 0.0
            || cat.contains("payout")
            || cat.contains("income")
            || cat.contains("revenue");

        if is_income && row.amount >= 0.0 {
            summary.freelance_gross_cents += converted.cents;
        } else if cat.contains("hardware")
            || cat.contains("gpu")
            || cat.contains("tablet")
            || cat.contains("wacom")
            || cat.contains("equipment")
        {
            summary.expenses.hardware_equipment_cents += converted.cents;
        } else if cat.contains("software")
            || cat.contains("cloud")
            || cat.contains("ai")
            || cat.contains("hosting")
            || cat.contains("domain")
        {
            summary.expenses.software_cloud_cents += converted.cents;
        } else if cat.contains("studio")
            || cat.contains("office")
            || cat.contains("rent")
            || cat.contains("internet")
        {
            summary.expenses.home_studio_cents += converted.cents;
        } else if cat.contains("contractor")
            || cat.contains("freelancer")
            || cat.contains("subcontract")
        {
            summary.expenses.contractors_cents += converted.cents;
        } else if cat.contains("fee")
            || cat.contains("stripe")
            || cat.contains("gumroad")
            || cat.contains("paypal")
        {
            summary.expenses.platform_fees_cents += converted.cents;
        } else {
            summary.expenses.other_cents += converted.cents;
        }
    }

    Ok(summary)
}
