#![forbid(unsafe_code)]

use clap::{Parser, Subcommand};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tc_core::{Currency, FxRate, TaxReturnResult, WhatIfDiff};
use tc_ingest::brokerage::{CostBasisMethod, analyze_brokerage_csv};
use tc_ingest::import_creator_csv;
use tc_ingest::ocr::ingest_file;
use tc_pdf::write_return_pdf;
use tc_rules::ca_2026::{CaReturnInput2026, calculate_ca_2026};
use tc_rules::cross_border::{CrossBorderInput2026, calculate_cross_border_2026};
use tc_rules::us_2026::{UsReturnInput2026, calculate_us_2026};

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "country")]
enum ReturnFile {
    #[serde(rename = "US")]
    Us(UsReturnInput2026),
    #[serde(rename = "CA")]
    Ca(CaReturnInput2026),
}

#[derive(Parser)]
#[command(
    name = "taxcraft",
    about = "TaxCraft — Local-first Rust US & Canada Tax Engine (by the makers of SculptForge)"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Calculate a US or Canada 2026 return from a JSON file
    Calc {
        file: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Explain exact formula, inputs, and IRS/CRA citation for a specific line
    Explain { file: PathBuf, line_id: String },
    /// Run a what-if retirement / RRSP / Solo 401(k) or expense scenario
    WhatIf {
        file: PathBuf,
        #[arg(long, default_value_t = 0)]
        add_retirement: i64,
        #[arg(long, default_value_t = 0)]
        add_expense: i64,
    },
    /// Import creator/freelancer Stripe/Gumroad/expense CSV into categorized totals
    ImportCsv {
        csv_file: PathBuf,
        #[arg(long, default_value = "USD")]
        currency: String,
    },
    /// Scan & OCR a local PDF, PNG/JPG receipt, W-2, T4, 1099, or CSV offline
    Scan {
        file: PathBuf,
        #[arg(long, default_value = "USD")]
        currency: String,
    },
    /// Analyze brokerage 1099-B / T5008 CSV with FIFO/ACB and wash-sale / superficial-loss detection
    Brokerage {
        csv_file: PathBuf,
        #[arg(long, default_value = "US")]
        country: String,
    },
    /// Export a free ($0) printable PDF summary with full audit provenance
    ExportPdf {
        file: PathBuf,
        #[arg(short, long, default_value = "return_2026.pdf")]
        out: PathBuf,
    },
    /// Run a side-by-side US <-> Canada cross-border dual filing scenario
    CrossBorder {
        #[arg(long)]
        json: bool,
    },
}

fn load_return(path: &PathBuf) -> Result<(String, ReturnFile, TaxReturnResult), String> {
    let raw =
        fs::read_to_string(path).map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
    let parsed: ReturnFile =
        serde_json::from_str(&raw).map_err(|e| format!("Invalid JSON: {e}"))?;
    let (name, res) = match &parsed {
        ReturnFile::Us(u) => (u.taxpayer_name.clone(), calculate_us_2026(u)),
        ReturnFile::Ca(c) => (c.taxpayer_name.clone(), calculate_ca_2026(c)),
    };
    Ok((name, parsed, res))
}

fn print_return(name: &str, res: &TaxReturnResult) {
    println!("=========================================================================");
    println!(
        " TaxCraft 2026  |  {}  |  Taxpayer: {}",
        res.jurisdiction, name
    );
    println!("=========================================================================");
    for line in &res.lines {
        println!(
            " {:<14} {:<10} {:<42} {:>14}",
            line.form,
            line.line_ref,
            line.label,
            line.amount.format()
        );
    }
    println!("-------------------------------------------------------------------------");
    println!(
        " Effective Rate: {:.2}%   |   Marginal Rate: {:.2}%",
        res.effective_rate_bps as f64 / 100.0,
        res.marginal_rate_bps as f64 / 100.0
    );
    let label = if res.refund_or_owing.cents >= 0 {
        "ESTIMATED REFUND"
    } else {
        "ESTIMATED BALANCE OWING"
    };
    println!(" {}: {}", label, res.refund_or_owing.format());
    println!("-------------------------------------------------------------------------");
    for n in &res.notes {
        println!(" * {n}");
    }
}

fn main() {
    let cli = Cli::parse();
    let res: Result<(), String> = match cli.command {
        Commands::Calc { file, json } => load_return(&file).map(|(name, _, r)| {
            if json {
                println!("{}", serde_json::to_string_pretty(&r).unwrap());
            } else {
                print_return(&name, &r);
            }
        }),
        Commands::Explain { file, line_id } => load_return(&file).and_then(|(_, _, r)| {
            let line = r.find_line(&line_id).ok_or_else(|| {
                let ids: Vec<_> = r.lines.iter().map(|l| l.id.as_str()).collect();
                format!("Line '{line_id}' not found. Available: {}", ids.join(", "))
            })?;
            println!("Line:     {} ({} {})", line.id, line.form, line.line_ref);
            println!("Label:    {}", line.label);
            println!("Amount:   {}", line.amount);
            println!("Formula:  {}", line.formula);
            println!("Citation: {}", line.citation);
            println!("Inputs:   {}", line.inputs.join(" | "));
            Ok(())
        }),
        Commands::WhatIf {
            file,
            add_retirement,
            add_expense,
        } => load_return(&file).map(|(_, parsed, base)| {
            let next = match parsed {
                ReturnFile::Us(mut u) => {
                    u.retirement_contrib_cents += add_retirement * 100;
                    u.expenses.other_cents += add_expense * 100;
                    calculate_us_2026(&u)
                }
                ReturnFile::Ca(mut c) => {
                    c.rrsp_fhsa_contrib_cents += add_retirement * 100;
                    c.expenses.other_cents += add_expense * 100;
                    calculate_ca_2026(&c)
                }
            };
            let diff = WhatIfDiff::compute(
                format!("+${add_retirement} retirement, +${add_expense} business expenses"),
                &base,
                &next,
            );
            println!("Scenario:       {}", diff.description);
            println!(
                "Base Total Tax: {} (eff {:.2}%)",
                diff.base_total_tax,
                diff.base_effective_bps as f64 / 100.0
            );
            println!(
                "New Total Tax:  {} (eff {:.2}%)",
                diff.new_total_tax,
                diff.new_effective_bps as f64 / 100.0
            );
            println!("TAX SAVED:      {}", diff.tax_saved);
            println!(
                "Refund/Owing:   {} -> {}",
                diff.base_refund_or_owing, diff.new_refund_or_owing
            );
        }),
        Commands::ImportCsv { csv_file, currency } => {
            let cur = if currency.eq_ignore_ascii_case("CAD") {
                Currency::CAD
            } else {
                Currency::USD
            };
            fs::File::open(&csv_file)
                .map_err(|e| format!("Cannot open CSV {}: {e}", csv_file.display()))
                .and_then(|f| import_creator_csv(f, cur, FxRate::default()))
                .map(|summary| {
                    println!("{}", serde_json::to_string_pretty(&summary).unwrap());
                })
        }
        Commands::Scan { file, currency } => {
            let cur = if currency.eq_ignore_ascii_case("CAD") {
                Currency::CAD
            } else {
                Currency::USD
            };
            ingest_file(&file, cur, FxRate::default()).map(|doc| {
                println!("{}", serde_json::to_string_pretty(&doc).unwrap());
            })
        }
        Commands::Brokerage { csv_file, country } => {
            let method = if country.eq_ignore_ascii_case("CA") {
                CostBasisMethod::CanadaAcbSuperficialLoss
            } else {
                CostBasisMethod::UsFifoWashSale
            };
            fs::File::open(&csv_file)
                .map_err(|e| format!("Cannot open brokerage CSV {}: {e}", csv_file.display()))
                .and_then(|f| analyze_brokerage_csv(f, method, FxRate::default()))
                .map(|rep| {
                    println!("{}", serde_json::to_string_pretty(&rep).unwrap());
                })
        }
        Commands::ExportPdf { file, out } => load_return(&file).and_then(|(name, _, r)| {
            write_return_pdf(&out, &name, &r)?;
            println!("Wrote free ($0) local PDF to {}", out.display());
            Ok(())
        }),
        Commands::CrossBorder { json } => {
            let input = CrossBorderInput2026::default();
            let res = calculate_cross_border_2026(&input);
            if json {
                println!("{}", serde_json::to_string_pretty(&res).unwrap());
            } else {
                println!("=== TaxCraft 2026 Cross-Border (US <-> Canada) ===");
                println!(
                    "FX Rate: 1 USD = {:.4} CAD",
                    res.fx.cad_per_usd_micro as f64 / 1_000_000.0
                );
                println!("Canada Total Payable:     {}", res.ca_return.total_tax);
                println!("US Form 1116 FTC Applied: {}", res.ftc_applied_usd);
                println!("US Net Federal Income Tax:{}", res.us_return.federal_tax);
                println!(
                    "Combined Worldwide Tax:   {} ({:.2}% effective)",
                    res.combined_net_tax_cad,
                    res.combined_effective_rate_bps as f64 / 100.0
                );
                println!("\n{}", res.summary_note);
            }
            Ok(())
        }
    };

    if let Err(e) = res {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}
