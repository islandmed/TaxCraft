use crate::business_2026::{BusinessEntityType, BusinessReturnInput2026};
use crate::ca_2026::{CaReturnInput2026, calculate_ca_2026};
use crate::us_2026::{UsFilingStatus, UsReturnInput2026, calculate_us_2026};
use serde::{Deserialize, Serialize};
use tc_core::{Currency, Money, TaxReturnResult, WhatIfDiff};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum OptimizerAction {
    AddUsRetirement(i64),
    AddCaRrsp(i64),
    AddUsCharity(i64),
    AddCaCharity(i64),
    InfoOnly,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaxRecommendation {
    pub tag: String,
    pub title: String,
    pub explanation: String,
    pub estimated_savings: Money,
    pub action_label: Option<String>,
    pub action: OptimizerAction,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntelligenceReport {
    pub total_potential_savings: Money,
    pub recommendations: Vec<TaxRecommendation>,
}

/// US 2026 Federal bracket thresholds (dollars) for exact bracket-drop optimization.
fn us_bracket_floors(status: UsFilingStatus) -> &'static [i64] {
    match status {
        UsFilingStatus::Single => &[12_400, 50_400, 105_700, 201_775, 256_225, 640_600],
        UsFilingStatus::MarriedFilingSeparately => {
            &[12_400, 50_400, 105_700, 201_775, 256_225, 384_350]
        }
        UsFilingStatus::MarriedFilingJointly | UsFilingStatus::QualifyingSurvivingSpouse => {
            &[24_800, 100_800, 211_400, 403_550, 512_450, 768_700]
        }
        UsFilingStatus::HeadOfHousehold => &[17_700, 67_450, 105_700, 201_750, 256_200, 640_600],
    }
}

/// Canada 2026 Federal bracket thresholds (dollars) for exact RRSP/FHSA bracket-drop optimization.
const CA_FED_FLOORS: &[i64] = &[58_523, 117_045, 181_440, 258_482];

fn next_lower_bracket_drop_cents(
    taxable_cents: i64,
    floors_dollars: &[i64],
    max_drop_cents: i64,
) -> Option<(i64, i64)> {
    let mut best_floor: Option<i64> = None;
    for &f in floors_dollars {
        let fc = f * 100;
        if taxable_cents > fc {
            best_floor = Some(fc);
        }
    }
    let floor = best_floor?;
    let drop = (taxable_cents - floor).min(max_drop_cents);
    if drop >= 500_00 {
        Some((drop, floor))
    } else {
        None
    }
}

pub fn analyze_us_return(input: &UsReturnInput2026, res: &TaxReturnResult) -> IntelligenceReport {
    let mut recs = Vec::new();
    let mut total_savings = Money::zero(Currency::USD);

    // 1. Exact Bracket-Drop Retirement Optimization
    let max_room = (if input.freelance_gross_cents > 0 {
        72_000_00
    } else {
        24_500_00
    } - input.retirement_contrib_cents)
        .max(0);
    if max_room >= 1_000_00 && res.taxable_income.cents > 12_400_00 {
        let (drop_cents, reason) = if let Some((drop, floor)) = next_lower_bracket_drop_cents(
            res.taxable_income.cents,
            us_bracket_floors(input.filing_status),
            max_room,
        ) {
            (
                drop,
                format!(
                    "You are {} above the {} federal bracket threshold. Contributing that exact amount drops your top dollars into a lower bracket.",
                    Money::from_cents(drop, Currency::USD),
                    Money::from_cents(floor, Currency::USD)
                ),
            )
        } else {
            let suggested = max_room.min(5_000_00);
            (
                suggested,
                format!(
                    "Contributing {} to a Traditional IRA / 401(k) shelters income at your {:.1}% marginal rate.",
                    Money::from_cents(suggested, Currency::USD),
                    res.marginal_rate_bps as f64 / 100.0
                ),
            )
        };
        let mut sim = input.clone();
        sim.retirement_contrib_cents += drop_cents;
        let diff = WhatIfDiff::compute("", res, &calculate_us_2026(&sim));
        if diff.tax_saved.cents > 0 {
            total_savings = total_savings.add(diff.tax_saved);
            recs.push(TaxRecommendation {
                tag: "BRACKET DROP".into(),
                title: format!(
                    "Contribute {} to IRA / 401(k) to save {}",
                    Money::from_cents(drop_cents, Currency::USD),
                    diff.tax_saved
                ),
                explanation: reason,
                estimated_savings: diff.tax_saved,
                action_label: Some(format!(
                    "Apply +{}",
                    Money::from_cents(drop_cents, Currency::USD)
                )),
                action: OptimizerAction::AddUsRetirement(drop_cents),
            });
        }
    }

    // 2. Schedule A vs Standard Deduction "Bunching" Intelligence
    let std_ded_c = match input.filing_status {
        UsFilingStatus::Single | UsFilingStatus::MarriedFilingSeparately => 16_100_00,
        UsFilingStatus::MarriedFilingJointly | UsFilingStatus::QualifyingSurvivingSpouse => {
            32_200_00
        }
        UsFilingStatus::HeadOfHousehold => 24_150_00,
    };
    let itemized_c = input.charity_donations_cents
        + input.mortgage_interest_cents
        + input
            .state_local_tax_paid_cents
            .min(crate::us_2026::salt_cap_2026_cents(
                res.find_line("1040.line_11").map_or(0, |l| l.amount.cents),
                input.filing_status == UsFilingStatus::MarriedFilingSeparately,
            ));
    if itemized_c > 0 && itemized_c < std_ded_c {
        let gap = std_ded_c - itemized_c;
        recs.push(TaxRecommendation {
            tag: "DEDUCTION STRATEGY".into(),
            title: format!(
                "Standard Deduction beats your itemized deductions by {}",
                Money::from_cents(gap, Currency::USD)
            ),
            explanation: format!(
                "TaxCraft automatically applied the higher {} Standard Deduction. Tip: If you're within a few thousand dollars, bunching 2 years of charitable giving into one tax year unlocks extra Schedule A savings.",
                Money::from_cents(std_ded_c, Currency::USD)
            ),
            estimated_savings: Money::zero(Currency::USD),
            action_label: None,
            action: OptimizerAction::InfoOnly,
        });
    }

    // 3. S-Corp Election Intelligence for High-Earning Sole Proprietors
    if res.net_business_income.cents >= 75_000_00 {
        let reasonable_sal = (res.net_business_income.cents as f64 * 0.55) as i64;
        let dist = (res.net_business_income.cents - reasonable_sal).max(0);
        let est_se_saved = Money::from_cents(dist, Currency::USD).mul_bps(1_413);
        total_savings = total_savings.add(est_se_saved);
        recs.push(TaxRecommendation {
            tag: "ENTITY STRUCTURE".into(),
            title: format!("S-Corp Election (Form 2553) could save ~{est_se_saved}/yr in SE tax"),
            explanation: format!(
                "With {} in net Schedule C profit, you're paying {} in Self-Employment tax. Electing S-Corp status with a reasonable W-2 salary (~{}) can legally exempt remaining distributions from 15.3% SE tax.",
                res.net_business_income,
                res.payroll_se_tax,
                Money::from_cents(reasonable_sal, Currency::USD)
            ),
            estimated_savings: est_se_saved,
            action_label: None,
            action: OptimizerAction::InfoOnly,
        });
    }

    // 4. Penalty Avoidance Radar
    if res.refund_or_owing.cents < -1_000_00 {
        recs.push(TaxRecommendation {
            tag: "PENALTY SHIELD".into(),
            title: format!("Balance owing ({}) exceeds IRS $1,000 safe-harbor threshold", res.refund_or_owing),
            explanation: "To avoid IRS underpayment penalties next year, increase W-2 withholding or schedule quarterly 1040-ES estimated payments.".into(),
            estimated_savings: Money::zero(Currency::USD),
            action_label: None,
            action: OptimizerAction::InfoOnly,
        });
    }

    IntelligenceReport {
        total_potential_savings: total_savings,
        recommendations: recs,
    }
}

pub fn analyze_ca_return(input: &CaReturnInput2026, res: &TaxReturnResult) -> IntelligenceReport {
    let mut recs = Vec::new();
    let mut total_savings = Money::zero(Currency::CAD);

    // 1. Exact RRSP / FHSA Bracket-Drop Calculator
    let earned = (input.employment_t4_cents + res.net_business_income.cents.max(0)).max(0);
    let est_rrsp_room = ((earned as f64 * 0.18) as i64).min(33_810_00);
    let remaining_room = (est_rrsp_room - input.rrsp_fhsa_contrib_cents).max(0);

    if remaining_room >= 1_000_00 && res.taxable_income.cents > 20_000_00 {
        let (drop_cents, reason) = if let Some((drop, floor)) =
            next_lower_bracket_drop_cents(res.taxable_income.cents, CA_FED_FLOORS, remaining_room)
        {
            (
                drop,
                format!(
                    "You're {} above the {} federal tax bracket cutoff. Putting that exact amount into your RRSP or FHSA eliminates tax at your top {:.2}% combined {} marginal rate.",
                    Money::from_cents(drop, Currency::CAD),
                    Money::from_cents(floor, Currency::CAD),
                    res.marginal_rate_bps as f64 / 100.0,
                    input.province.code()
                ),
            )
        } else {
            let suggested = remaining_room.min(5_000_00);
            (
                suggested,
                format!(
                    "Contributing {} to an RRSP or FHSA reduces your taxable income at your {:.2}% combined {} marginal rate.",
                    Money::from_cents(suggested, Currency::CAD),
                    res.marginal_rate_bps as f64 / 100.0,
                    input.province.code()
                ),
            )
        };
        let mut sim = input.clone();
        sim.rrsp_fhsa_contrib_cents += drop_cents;
        let diff = WhatIfDiff::compute("", res, &calculate_ca_2026(&sim));
        if diff.tax_saved.cents > 0 {
            total_savings = total_savings.add(diff.tax_saved);
            recs.push(TaxRecommendation {
                tag: "RRSP / FHSA OPTIMIZER".into(),
                title: format!(
                    "Contribute {} to RRSP/FHSA to save {}",
                    Money::from_cents(drop_cents, Currency::CAD),
                    diff.tax_saved
                ),
                explanation: reason,
                estimated_savings: diff.tax_saved,
                action_label: Some(format!(
                    "Apply +{}",
                    Money::from_cents(drop_cents, Currency::CAD)
                )),
                action: OptimizerAction::AddCaRrsp(drop_cents),
            });
        }
    }

    // 2. CRA Charitable Donation 29% Tier Boost
    if input.charity_donations_cents > 0 && input.charity_donations_cents < 200_00 {
        let top_up = 500_00;
        let mut sim = input.clone();
        sim.charity_donations_cents += top_up;
        let diff = WhatIfDiff::compute("", res, &calculate_ca_2026(&sim));
        if diff.tax_saved.cents > 0 {
            recs.push(TaxRecommendation {
                tag: "CREDIT BOOST".into(),
                title: format!("Donations above CA$200 earn a 29% federal credit (+{} saved on +CA$500)", diff.tax_saved),
                explanation: "Your first CA$200 of charitable giving earns a 14% federal credit, while every dollar above CA$200 jumps to 29% (plus provincial credit). Combining donations with a spouse maximizes the 29% tier.".into(),
                estimated_savings: diff.tax_saved,
                action_label: Some("Simulate +CA$500".into()),
                action: OptimizerAction::AddCaCharity(top_up),
            });
        }
    }

    // 3. Incorporation Threshold Intelligence for Canadian Self-Employed
    if res.net_business_income.cents >= 100_000_00 {
        let est_deferral = res
            .net_business_income
            .sub(Money::from_dollars(60_000, Currency::CAD))
            .mul_bps(1_800);
        recs.push(TaxRecommendation {
            tag: "INCORPORATION RADAR".into(),
            title: format!("Incorporating (CCPC T2) could defer ~{est_deferral}/yr on retained profits"),
            explanation: format!(
                "Active business profits left inside a {} CCPC are taxed at the low small-business rate (~11-12%) instead of your {:.1}% personal marginal rate.",
                input.province.name(),
                res.marginal_rate_bps as f64 / 100.0
            ),
            estimated_savings: est_deferral,
            action_label: None,
            action: OptimizerAction::InfoOnly,
        });
    }

    // 4. CRA Instalment Radar
    if res.refund_or_owing.cents < -3_000_00 {
        recs.push(TaxRecommendation {
            tag: "CRA INSTALMENT ALERT".into(),
            title: format!("Balance owing ({}) exceeds CRA's CA$3,000 instalment threshold", res.refund_or_owing),
            explanation: "If net tax owing exceeds CA$3,000 in two consecutive years, CRA requires quarterly tax instalments to avoid instalment interest.".into(),
            estimated_savings: Money::zero(Currency::CAD),
            action_label: None,
            action: OptimizerAction::InfoOnly,
        });
    }

    IntelligenceReport {
        total_potential_savings: total_savings,
        recommendations: recs,
    }
}

pub fn analyze_business_return(
    input: &BusinessReturnInput2026,
    res: &TaxReturnResult,
) -> IntelligenceReport {
    let mut recs = Vec::new();
    match input.entity {
        BusinessEntityType::CaCorpT2 => {
            recs.push(TaxRecommendation {
                tag: "SMALL BUSINESS DEDUCTION".into(),
                title: format!(
                    "Retained earnings taxed at only {:.2}% combined SBD rate",
                    res.marginal_rate_bps as f64 / 100.0
                ),
                explanation: format!(
                    "In {}, leaving excess profits in your CCPC defers personal tax vs. drawing everything as T4 salary. Pay enough T4 salary to maximize RRSP room (18% up to $33,810) and retain the rest.",
                    input.ca_province.name()
                ),
                estimated_savings: Money::zero(Currency::CAD),
                action_label: None,
                action: OptimizerAction::InfoOnly,
            });
        }
        BusinessEntityType::UsCCorp1120 => {
            recs.push(TaxRecommendation {
                tag: "DOUBLE-TAX CHECK".into(),
                title: "Compare Form 1120 (C-Corp 21%) vs. Form 1120-S (S-Corp Pass-Through)".into(),
                explanation: "C-Corp profits face 21% corporate tax plus personal dividend tax when distributed. Unless you're raising VC or claiming QSBS (Sec. 1202), check S-Corp mode to see pass-through savings.".into(),
                estimated_savings: Money::zero(Currency::USD),
                action_label: None,
                action: OptimizerAction::InfoOnly,
            });
        }
        BusinessEntityType::UsSCorp1120S => {
            recs.push(TaxRecommendation {
                tag: "REASONABLE COMP".into(),
                title: "Verify your S-Corp Officer Salary vs. Distribution split".into(),
                explanation: "IRS requires S-Corp shareholder-employees to take a reasonable W-2 salary before taking SE-tax-free K-1 distributions. Document comparable market salaries annually.".into(),
                estimated_savings: Money::zero(Currency::USD),
                action_label: None,
                action: OptimizerAction::InfoOnly,
            });
        }
    }
    IntelligenceReport {
        total_potential_savings: Money::zero(res.currency),
        recommendations: recs,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_exact_ca_bracket_drop() {
        let mut inp = CaReturnInput2026::default();
        inp.employment_t4_cents = 130_000_00;
        inp.freelance_gross_cents = 0;
        inp.expenses = Default::default();
        inp.rrsp_fhsa_contrib_cents = 0;
        let res = calculate_ca_2026(&inp);
        let report = analyze_ca_return(&inp, &res);
        assert!(report.total_potential_savings.cents > 0);
        assert!(!report.recommendations.is_empty());
    }

    #[test]
    fn finds_us_retirement_and_scorp_savings() {
        let inp = UsReturnInput2026::default();
        let res = calculate_us_2026(&inp);
        let report = analyze_us_return(&inp, &res);
        assert!(report.total_potential_savings.cents > 0);
        assert!(!report.recommendations.is_empty());
    }
}
