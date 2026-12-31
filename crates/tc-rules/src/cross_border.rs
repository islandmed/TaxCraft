use crate::CreatorExpenses;
use crate::ca_2026::{CaProvince, CaReturnInput2026, calculate_ca_2026};
use crate::us_2026::{UsFilingStatus, UsReturnInput2026, calculate_us_2026};
use serde::{Deserialize, Serialize};
use tc_core::{Currency, FxRate, Money, TaxReturnResult, rate_bps};

/// Dual-filing US <-> Canada scenario (e.g., US citizen resident in BC, or Canadian creator with US-sourced income).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CrossBorderInput2026 {
    pub taxpayer_name: String,
    pub ca_province: CaProvince,
    pub us_filing_status: UsFilingStatus,
    pub fx: FxRate,
    /// USD creator/client income (e.g. Stripe/Gumroad/US clients)
    pub us_sourced_freelance_usd_cents: i64,
    /// CAD local employment or Canadian client revenue
    pub ca_sourced_income_cad_cents: i64,
    /// Business expenses paid in USD
    pub expenses_usd: CreatorExpenses,
    pub rrsp_contrib_cad_cents: i64,
    pub us_withheld_usd_cents: i64,
    pub ca_withheld_cad_cents: i64,
}

impl Default for CrossBorderInput2026 {
    fn default() -> Self {
        Self {
            taxpayer_name: "Sam Rivera (US/CA Cross-Border)".to_string(),
            ca_province: CaProvince::BC,
            us_filing_status: UsFilingStatus::Single,
            fx: FxRate::default(),
            us_sourced_freelance_usd_cents: 85_000_00,
            ca_sourced_income_cad_cents: 35_000_00,
            expenses_usd: CreatorExpenses {
                hardware_equipment_cents: 3_500_00,
                software_cloud_cents: 2_600_00,
                home_studio_cents: 3_000_00,
                contractors_cents: 5_000_00,
                platform_fees_cents: 2_900_00,
                other_cents: 1_000_00,
            },
            rrsp_contrib_cad_cents: 12_000_00,
            us_withheld_usd_cents: 0,
            ca_withheld_cad_cents: 24_000_00,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrossBorderResult2026 {
    pub fx: FxRate,
    pub ca_return: TaxReturnResult,
    pub us_return: TaxReturnResult,
    pub ftc_applied_usd: Money,
    pub combined_worldwide_income_cad: Money,
    pub combined_net_tax_cad: Money,
    pub combined_effective_rate_bps: i64,
    pub summary_note: String,
}

pub fn calculate_cross_border_2026(input: &CrossBorderInput2026) -> CrossBorderResult2026 {
    let fx = input.fx;
    let us_gross_usd = Money::from_cents(input.us_sourced_freelance_usd_cents, Currency::USD);
    let us_gross_cad = fx.convert(us_gross_usd, Currency::CAD);
    let ca_income_cad = Money::from_cents(input.ca_sourced_income_cad_cents, Currency::CAD);
    let ca_income_usd = fx.convert(ca_income_cad, Currency::USD);

    let conv_exp_cad = CreatorExpenses {
        hardware_equipment_cents: fx
            .convert(
                Money::from_cents(input.expenses_usd.hardware_equipment_cents, Currency::USD),
                Currency::CAD,
            )
            .cents,
        software_cloud_cents: fx
            .convert(
                Money::from_cents(input.expenses_usd.software_cloud_cents, Currency::USD),
                Currency::CAD,
            )
            .cents,
        home_studio_cents: fx
            .convert(
                Money::from_cents(input.expenses_usd.home_studio_cents, Currency::USD),
                Currency::CAD,
            )
            .cents,
        contractors_cents: fx
            .convert(
                Money::from_cents(input.expenses_usd.contractors_cents, Currency::USD),
                Currency::CAD,
            )
            .cents,
        platform_fees_cents: fx
            .convert(
                Money::from_cents(input.expenses_usd.platform_fees_cents, Currency::USD),
                Currency::CAD,
            )
            .cents,
        other_cents: fx
            .convert(
                Money::from_cents(input.expenses_usd.other_cents, Currency::USD),
                Currency::CAD,
            )
            .cents,
    };

    // 1. Primary residence return in Canada (worldwide income in CAD)
    let ca_input = CaReturnInput2026 {
        taxpayer_name: input.taxpayer_name.clone(),
        province: input.ca_province,
        employment_t4_cents: ca_income_cad.cents,
        freelance_gross_cents: us_gross_cad.cents,
        expenses: conv_exp_cad,
        interest_dividends_cents: 0,
        capital_gains_cents: 0,
        rrsp_fhsa_contrib_cents: input.rrsp_contrib_cad_cents,
        foreign_tax_paid_cents: 0,
        tax_withheld_cents: input.ca_withheld_cad_cents,
        ..Default::default()
    };
    let ca_return = calculate_ca_2026(&ca_input);

    // 2. US return (worldwide income in USD) claiming Canadian income tax paid as Form 1116 FTC
    // Note: Under the US-Canada Totalization Agreement, Canadian residents paying CPP are generally exempt from US SE tax,
    // which we explicitly highlight while showing the Form 1116 income tax credit offset.
    let ca_income_tax_usd = fx.convert(
        ca_return.federal_tax.add(ca_return.regional_tax),
        Currency::USD,
    );
    let us_input = UsReturnInput2026 {
        taxpayer_name: input.taxpayer_name.clone(),
        filing_status: input.us_filing_status,
        state_code: "NON-RESIDENT".into(),
        wages_w2_cents: ca_income_usd.cents,
        freelance_gross_cents: us_gross_usd.cents,
        expenses: input.expenses_usd.clone(),
        interest_dividends_cents: 0,
        long_term_cap_gains_cents: 0,
        retirement_contrib_cents: 0,
        itemized_deductions_cents: 0,
        foreign_tax_paid_cents: ca_income_tax_usd.cents,
        federal_withheld_cents: input.us_withheld_usd_cents,
        // The childless Earned Income Credit needs a home in the US
        under_25: true,
        ..Default::default()
    };
    let us_return = calculate_us_2026(&us_input);

    let us_net_income_tax_cad = fx.convert(us_return.federal_tax, Currency::CAD);
    let combined_net_tax_cad = ca_return.total_tax.add(us_net_income_tax_cad);
    let combined_worldwide_income_cad = ca_return.gross_income;
    let combined_effective_rate_bps = rate_bps(combined_net_tax_cad, combined_worldwide_income_cad);

    CrossBorderResult2026 {
        fx,
        ftc_applied_usd: us_return.credits,
        summary_note: format!(
            "Canada residence tax ({}) generates {} Form 1116 FTC on US 1040, reducing US federal income tax to {} (US SE tax generally exempt under US-Canada Totalization Agreement when contributing to CPP).",
            ca_return.federal_tax.add(ca_return.regional_tax),
            us_return.credits,
            us_return.federal_tax
        ),
        ca_return,
        us_return,
        combined_worldwide_income_cad,
        combined_net_tax_cad,
        combined_effective_rate_bps,
    }
}
