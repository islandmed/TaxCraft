#![forbid(unsafe_code)]

pub mod vault;

use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Currency {
    USD,
    CAD,
}

impl Currency {
    pub fn symbol(self) -> &'static str {
        match self {
            Currency::USD => "US$",
            Currency::CAD => "CA$",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Currency::USD => "USD",
            Currency::CAD => "CAD",
        }
    }
}

/// Fixed-point money stored strictly in integer minor units (cents).
/// Zero floating-point arithmetic is used in tax totals.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub struct Money {
    pub cents: i64,
    pub currency: Currency,
}

impl Default for Currency {
    fn default() -> Self {
        Currency::USD
    }
}

impl Money {
    pub const fn from_cents(cents: i64, currency: Currency) -> Self {
        Self { cents, currency }
    }

    pub const fn from_dollars(dollars: i64, currency: Currency) -> Self {
        Self {
            cents: dollars * 100,
            currency,
        }
    }

    pub const fn zero(currency: Currency) -> Self {
        Self { cents: 0, currency }
    }

    pub fn max_zero(self) -> Self {
        Self {
            cents: self.cents.max(0),
            currency: self.currency,
        }
    }

    pub fn add(self, other: Self) -> Self {
        assert_eq!(self.currency, other.currency, "currency mismatch");
        Self {
            cents: self.cents.saturating_add(other.cents),
            currency: self.currency,
        }
    }

    pub fn sub(self, other: Self) -> Self {
        assert_eq!(self.currency, other.currency, "currency mismatch");
        Self {
            cents: self.cents.saturating_sub(other.cents),
            currency: self.currency,
        }
    }

    pub fn min(self, other: Self) -> Self {
        assert_eq!(self.currency, other.currency, "currency mismatch");
        Self {
            cents: self.cents.min(other.cents),
            currency: self.currency,
        }
    }

    /// Multiply by basis points (10_000 bps = 100.00%) using round-half-up integer math.
    pub fn mul_bps(self, bps: i64) -> Self {
        let num = (self.cents as i128) * (bps as i128);
        let rounded = if num >= 0 {
            (num + 5_000) / 10_000
        } else {
            (num - 5_000) / 10_000
        };
        Self {
            cents: rounded as i64,
            currency: self.currency,
        }
    }

    /// Multiply by a rational num/den using round-half-up integer math.
    pub fn mul_ratio(self, num: i64, den: i64) -> Self {
        assert!(den > 0, "denominator must be positive");
        let n = (self.cents as i128) * (num as i128);
        let d = den as i128;
        let rounded = if n >= 0 {
            (n + d / 2) / d
        } else {
            (n - d / 2) / d
        };
        Self {
            cents: rounded as i64,
            currency: self.currency,
        }
    }

    /// Format with thousands separators, e.g. `US$12,345.67` or `-CA$420.00`.
    pub fn format(self) -> String {
        let neg = self.cents < 0;
        let abs = self.cents.unsigned_abs();
        let dollars = abs / 100;
        let cents = abs % 100;
        let d_str = format_with_commas(dollars);
        if neg {
            format!("-{}{}.{:02}", self.currency.symbol(), d_str, cents)
        } else {
            format!("{}{}.{:02}", self.currency.symbol(), d_str, cents)
        }
    }

    pub fn dollars_f64(self) -> f64 {
        self.cents as f64 / 100.0
    }
}

impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.format())
    }
}

fn format_with_commas(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

/// Offline Bank of Canada / IRS FX conversion using integer micro-rates (1_000_000 = 1.000000).
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub struct FxRate {
    /// How many CAD cents per 1.000000 USD cent, scaled by 1_000_000 (e.g. 1_380_000 = 1.38 CAD/USD).
    pub cad_per_usd_micro: i64,
    #[serde(skip)]
    pub source_note: &'static str,
}

impl Default for FxRate {
    fn default() -> Self {
        Self {
            cad_per_usd_micro: 1_380_000,
            source_note: "2026 planning rate (1 USD = 1.3800 CAD; override with BoC/IRS annual avg)",
        }
    }
}

impl FxRate {
    pub fn convert(self, money: Money, to: Currency) -> Money {
        if money.currency == to {
            return money;
        }
        match (money.currency, to) {
            (Currency::USD, Currency::CAD) => {
                let n = (money.cents as i128) * (self.cad_per_usd_micro as i128);
                let rounded = if n >= 0 {
                    (n + 500_000) / 1_000_000
                } else {
                    (n - 500_000) / 1_000_000
                };
                Money::from_cents(rounded as i64, Currency::CAD)
            }
            (Currency::CAD, Currency::USD) => {
                let n = (money.cents as i128) * 1_000_000i128;
                let d = self.cad_per_usd_micro as i128;
                let rounded = if n >= 0 {
                    (n + d / 2) / d
                } else {
                    (n - d / 2) / d
                };
                Money::from_cents(rounded as i64, Currency::USD)
            }
            _ => money,
        }
    }
}

/// Progressive tax bracket table evaluated strictly in integer cents & basis points.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Bracket {
    /// Upper bound in whole dollars (`None` = infinity).
    pub up_to_dollars: Option<i64>,
    /// Rate in basis points (e.g., 1400 = 14.00%, 506 = 5.06%).
    pub rate_bps: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BracketEval {
    pub tax: Money,
    pub marginal_rate_bps: i64,
    pub breakdown: String,
}

pub fn eval_brackets(taxable: Money, brackets: &[Bracket]) -> BracketEval {
    let taxable = taxable.max_zero();
    let mut prev_cap_cents: i64 = 0;
    let mut total_cents: i64 = 0;
    let mut marginal_bps = brackets.first().map(|b| b.rate_bps).unwrap_or(0);
    let mut parts = Vec::new();

    for b in brackets {
        let cap_cents = b.up_to_dollars.map(|d| d * 100).unwrap_or(i64::MAX);
        if taxable.cents > prev_cap_cents {
            let slice_cents = taxable.cents.min(cap_cents) - prev_cap_cents;
            let slice = Money::from_cents(slice_cents, taxable.currency);
            let slice_tax = slice.mul_bps(b.rate_bps);
            total_cents += slice_tax.cents;
            marginal_bps = b.rate_bps;
            parts.push(format!(
                "{:.2}% on {} = {}",
                b.rate_bps as f64 / 100.0,
                slice,
                slice_tax
            ));
        }
        if cap_cents == i64::MAX || taxable.cents <= cap_cents {
            break;
        }
        prev_cap_cents = cap_cents;
    }

    BracketEval {
        tax: Money::from_cents(total_cents, taxable.currency),
        marginal_rate_bps: marginal_bps,
        breakdown: if parts.is_empty() {
            "0.00 (no taxable income)".to_string()
        } else {
            parts.join(" + ")
        },
    }
}

/// A single auditable line on a tax return with full provenance.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LineItem {
    pub id: String,
    pub form: String,
    pub line_ref: String,
    pub label: String,
    pub amount: Money,
    pub formula: String,
    pub citation: String,
    pub inputs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaxReturnResult {
    pub jurisdiction: String,
    pub tax_year: u16,
    pub currency: Currency,
    pub gross_income: Money,
    pub net_business_income: Money,
    pub taxable_income: Money,
    pub federal_tax: Money,
    pub regional_tax: Money,
    pub payroll_se_tax: Money,
    pub credits: Money,
    pub total_tax: Money,
    pub tax_withheld: Money,
    /// Positive = Refund owed to taxpayer. Negative = Balance owing to government.
    pub refund_or_owing: Money,
    pub effective_rate_bps: i64,
    pub marginal_rate_bps: i64,
    pub lines: Vec<LineItem>,
    pub notes: Vec<String>,
}

impl TaxReturnResult {
    pub fn find_line(&self, id: &str) -> Option<&LineItem> {
        self.lines
            .iter()
            .find(|l| l.id.eq_ignore_ascii_case(id) || l.line_ref.eq_ignore_ascii_case(id))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WhatIfDiff {
    pub description: String,
    pub base_total_tax: Money,
    pub new_total_tax: Money,
    /// Positive = tax saved by the scenario.
    pub tax_saved: Money,
    pub base_refund_or_owing: Money,
    pub new_refund_or_owing: Money,
    pub base_effective_bps: i64,
    pub new_effective_bps: i64,
}

impl WhatIfDiff {
    pub fn compute(
        description: impl Into<String>,
        base: &TaxReturnResult,
        next: &TaxReturnResult,
    ) -> Self {
        Self {
            description: description.into(),
            base_total_tax: base.total_tax,
            new_total_tax: next.total_tax,
            tax_saved: base.total_tax.sub(next.total_tax),
            base_refund_or_owing: base.refund_or_owing,
            new_refund_or_owing: next.refund_or_owing,
            base_effective_bps: base.effective_rate_bps,
            new_effective_bps: next.effective_rate_bps,
        }
    }
}

pub fn rate_bps(part: Money, whole: Money) -> i64 {
    if whole.cents <= 0 || part.cents <= 0 {
        return 0;
    }
    let num = (part.cents as i128) * 10_000i128;
    let den = whole.cents as i128;
    ((num + den / 2) / den) as i64
}
