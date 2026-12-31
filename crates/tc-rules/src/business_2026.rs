use crate::CreatorExpenses;
use crate::ca_2026::{CaProvince, CaProvinceAllocation, normalize_ca_allocations};
use crate::us_2026::US_2026_SS_WAGE_BASE_DOLLARS;
use serde::{Deserialize, Serialize};
use tc_core::{Currency, LineItem, Money, TaxReturnResult, rate_bps};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum BusinessEntityType {
    /// US C-Corporation (Form 1120 — 21% flat federal corporate rate)
    #[default]
    UsCCorp1120,
    /// US S-Corporation (Form 1120-S — pass-through; owner salary subject to payroll, distributions exempt from SE tax)
    UsSCorp1120S,
    /// Canada CCPC (Form T2 — 9.0% Federal SBD up to $500k + Provincial Small Business Rate)
    CaCorpT2,
}

impl BusinessEntityType {
    pub fn label(self) -> &'static str {
        match self {
            BusinessEntityType::UsCCorp1120 => "US C-Corp (Form 1120)",
            BusinessEntityType::UsSCorp1120S => "US S-Corp (Form 1120-S)",
            BusinessEntityType::CaCorpT2 => "Canada CCPC (Form T2)",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct BusinessReturnInput2026 {
    pub company_name: String,
    pub entity: BusinessEntityType,
    pub ca_province: CaProvince,
    /// CRA T2 Schedule 5: Optional multi-province permanent establishment allocation
    pub ca_schedule5_allocations: Vec<CaProvinceAllocation>,
    pub gross_revenue_cents: i64,
    pub owner_salary_cents: i64,
    pub expenses: CreatorExpenses,
    pub corporate_tax_instalments_cents: i64,
}

impl Default for BusinessReturnInput2026 {
    fn default() -> Self {
        Self {
            company_name: "Forge Interactive Inc.".into(),
            entity: BusinessEntityType::UsCCorp1120,
            ca_province: CaProvince::BC,
            ca_schedule5_allocations: Vec::new(),
            gross_revenue_cents: 240_000_00,
            owner_salary_cents: 75_000_00,
            expenses: CreatorExpenses {
                hardware_equipment_cents: 12_000_00,
                software_cloud_cents: 8_400_00,
                home_studio_cents: 4_800_00,
                contractors_cents: 24_000_00,
                platform_fees_cents: 7_200_00,
                other_cents: 3_600_00,
            },
            corporate_tax_instalments_cents: 18_000_00,
        }
    }
}

/// 2026 Canadian Provincial Small Business Corporate Tax Rate (bps) & General Rate (bps)
fn ca_prov_corp_rates_bps(prov: CaProvince) -> (i64, i64) {
    match prov {
        CaProvince::BC => (200, 1_200),
        CaProvince::AB => (200, 800),
        CaProvince::SK => (100, 1_200),
        CaProvince::MB => (0, 1_200),
        CaProvince::ON => (320, 1_150),
        CaProvince::QC => (320, 1_150),
        CaProvince::NB => (250, 1_400),
        CaProvince::NS => (150, 1_400),
        CaProvince::PE => (100, 1_600),
        CaProvince::NL => (250, 1_500),
        CaProvince::YT => (0, 1_200),
        CaProvince::NT => (200, 1_150),
        CaProvince::NU => (300, 1_200),
    }
}

pub fn calculate_business_2026(input: &BusinessReturnInput2026) -> TaxReturnResult {
    let cur = match input.entity {
        BusinessEntityType::CaCorpT2 => Currency::CAD,
        _ => Currency::USD,
    };
    let m = |c: i64| Money::from_cents(c, cur);
    let gross = m(input.gross_revenue_cents).max_zero();
    let owner_sal = m(input.owner_salary_cents).max_zero();
    let opex = input.expenses.total(cur).max_zero();
    // A US company also pays its half of Social Security and Medicare on the salary
    let wage_base = m(US_2026_SS_WAGE_BASE_DOLLARS * 100);
    let payroll = if input.entity == BusinessEntityType::CaCorpT2 {
        m(0)
    } else {
        owner_sal
            .min(wage_base)
            .mul_bps(620)
            .add(owner_sal.mul_bps(145))
    };
    let total_ded = owner_sal.add(opex).add(payroll);
    let profit = gross.sub(total_ded);
    let taxable = profit.max_zero();
    let payroll_line = |id: &str, form: &str, line: &str| LineItem {
        id: id.into(),
        form: form.into(),
        line_ref: line.into(),
        label: "Employer Social Security and Medicare on that salary".into(),
        amount: payroll,
        formula: format!(
            "6.2% of salary up to {wage_base} + 1.45% of all of it. Paid with Form 941."
        ),
        citation: format!("IRS {form}, {line} (taxes and licenses)"),
        inputs: vec![format!("owner_salary = {owner_sal}")],
    };
    let paid = m(input.corporate_tax_instalments_cents).max_zero();

    match input.entity {
        BusinessEntityType::UsCCorp1120 => {
            // 21% flat federal corporate tax (IRC Sec. 11)
            let fed_tax = taxable.mul_bps(2_100);
            let refund = paid.sub(fed_tax);
            let lines = vec![
                LineItem {
                    id: "1120.line_1a".into(),
                    form: "Form 1120".into(),
                    line_ref: "Line 1a".into(),
                    label: "Gross receipts or sales".into(),
                    amount: gross,
                    formula: "Total corporate gross revenue".into(),
                    citation: "IRS Form 1120, Line 1a".into(),
                    inputs: vec![format!("gross_revenue = {gross}")],
                },
                LineItem {
                    id: "1120.line_12".into(),
                    form: "Form 1120".into(),
                    line_ref: "Line 12".into(),
                    label: "Compensation of officers (owner W-2 salary)".into(),
                    amount: owner_sal,
                    formula: "Deductible officer W-2 salary".into(),
                    citation: "IRS Form 1120, Line 12".into(),
                    inputs: vec![format!("owner_salary = {owner_sal}")],
                },
                payroll_line("1120.line_17", "Form 1120", "Line 17"),
                LineItem {
                    id: "1120.line_26".into(),
                    form: "Form 1120".into(),
                    line_ref: "Lines 13-26".into(),
                    label: "Other business expenses".into(),
                    amount: opex,
                    formula: "Hardware + Software/Cloud + Studio + Contractors + Fees + Other"
                        .into(),
                    citation: "IRS Form 1120, Lines 13-26".into(),
                    inputs: input.expenses.summary_parts(cur),
                },
                LineItem {
                    id: "1120.line_30".into(),
                    form: "Form 1120".into(),
                    line_ref: "Line 30".into(),
                    label: "Corporate taxable income".into(),
                    amount: taxable,
                    formula: format!(
                        "{gross} income - {owner_sal} salary - {payroll} payroll tax - {opex} expenses = {profit}"
                    ),
                    citation: "IRS Form 1120, Line 30".into(),
                    inputs: vec![format!("total_deductions = {total_ded}")],
                },
                LineItem {
                    id: "1120.line_31".into(),
                    form: "Form 1120".into(),
                    line_ref: "Line 31".into(),
                    label: "Federal corporate income tax (21% flat)".into(),
                    amount: fed_tax,
                    formula: format!("21.00% * {taxable}"),
                    citation: "IRC Sec. 11 / Form 1120 Schedule J".into(),
                    inputs: vec![format!("taxable = {taxable}")],
                },
            ];

            TaxReturnResult {
                jurisdiction: "US C-Corp 2026 (Form 1120)".into(),
                tax_year: 2026,
                currency: cur,
                gross_income: gross,
                net_business_income: taxable,
                taxable_income: taxable,
                federal_tax: fed_tax,
                regional_tax: Money::zero(cur),
                payroll_se_tax: Money::zero(cur),
                credits: Money::zero(cur),
                total_tax: fed_tax,
                tax_withheld: paid,
                refund_or_owing: refund,
                effective_rate_bps: rate_bps(fed_tax, gross),
                marginal_rate_bps: 2_100,
                lines,
                notes: {
                    let mut notes = vec![
                        "State corporate income tax isn't included. Most states charge one.".into(),
                        "The employer's payroll tax on the owner's salary is worked out for you. Don't also enter it as an expense.".into(),
                    ];
                    if profit.cents < 0 {
                        notes.push(format!(
                            "The company lost {}. A corporation can carry that loss into later years.",
                            m(-profit.cents)
                        ));
                    }
                    notes
                },
            }
        }
        BusinessEntityType::UsSCorp1120S => {
            // S-Corp pays $0 entity-level federal income tax; net profit passes to owner K-1 without 15.3% SE tax!
            // What a sole owner would pay on this profit: Social Security stops at the wage
            // base, and the salary has used some of it already
            let se_base = taxable.mul_bps(9_235);
            let se_savings_est = se_base
                .min(wage_base.sub(owner_sal).max_zero())
                .mul_bps(1_240)
                .add(se_base.mul_bps(290));
            let lines = vec![
                LineItem {
                    id: "1120s.line_1a".into(),
                    form: "Form 1120-S".into(),
                    line_ref: "Line 1a".into(),
                    label: "Gross receipts or sales".into(),
                    amount: gross,
                    formula: "Total S-Corp gross receipts".into(),
                    citation: "IRS Form 1120-S, Line 1a".into(),
                    inputs: vec![format!("gross = {gross}")],
                },
                LineItem {
                    id: "1120s.line_7".into(),
                    form: "Form 1120-S".into(),
                    line_ref: "Line 7".into(),
                    label: "Reasonable owner W-2 salary".into(),
                    amount: owner_sal,
                    formula: "Officer salary reported on personal W-2".into(),
                    citation: "IRS Form 1120-S, Line 7".into(),
                    inputs: vec![format!("owner_salary = {owner_sal}")],
                },
                payroll_line("1120s.line_12", "Form 1120-S", "Line 12"),
                LineItem {
                    id: "1120s.line_20".into(),
                    form: "Form 1120-S".into(),
                    line_ref: "Line 20".into(),
                    label: "Operating business deductions".into(),
                    amount: opex,
                    formula: "Total ordinary & necessary S-Corp expenses".into(),
                    citation: "IRS Form 1120-S, Lines 8-20".into(),
                    inputs: input.expenses.summary_parts(cur),
                },
                LineItem {
                    id: "1120s.k1_box1".into(),
                    form: "Schedule K-1".into(),
                    line_ref: "Box 1".into(),
                    label: if profit.cents < 0 {
                        "Business loss passed through to the owners".into()
                    } else {
                        "Business income passed through to the owners".into()
                    },
                    amount: profit,
                    formula: format!(
                        "{gross} income - {owner_sal} salary - {payroll} payroll tax - {opex} expenses. Goes on the owners' own returns."
                    ),
                    citation: "IRS Schedule K-1 (Form 1120-S), Box 1".into(),
                    inputs: vec![format!("est_se_tax_saved_vs_sole_prop = {se_savings_est}")],
                },
            ];

            TaxReturnResult {
                jurisdiction: "US S-Corp 2026 (Form 1120-S Pass-Through)".into(),
                tax_year: 2026,
                currency: cur,
                gross_income: gross,
                net_business_income: profit,
                taxable_income: taxable,
                federal_tax: Money::zero(cur),
                regional_tax: Money::zero(cur),
                payroll_se_tax: Money::zero(cur),
                credits: Money::zero(cur),
                total_tax: Money::zero(cur),
                tax_withheld: paid,
                refund_or_owing: paid,
                effective_rate_bps: 0,
                marginal_rate_bps: 0,
                lines,
                notes: vec![
                    if profit.cents < 0 {
                        "The loss goes to the owners' own returns. How much they can use depends on what they've put into the company.".into()
                    } else {
                        format!("The company pays no federal income tax. The owners pay it on {profit} on their own returns, without about {se_savings_est} of self-employment tax.")
                    },
                    "Some states still charge S-Corps, such as California's 1.5% (at least $800). That isn't included.".into(),
                    "The employer's payroll tax on the owner's salary is worked out for you. Don't also enter it as an expense.".into(),
                ],
            }
        }
        BusinessEntityType::CaCorpT2 => {
            // Canada CCPC Small Business Deduction limit: $500,000
            let sbd_cap = Money::from_dollars(500_000, cur);
            let sbd_slice = taxable.min(sbd_cap);
            let general_slice = taxable.sub(sbd_slice).max_zero();

            let fed_tax = sbd_slice.mul_bps(900).add(general_slice.mul_bps(1_500));
            let allocs =
                normalize_ca_allocations(input.ca_province, &input.ca_schedule5_allocations);
            let is_sched5 = allocs.len() > 1;
            let mut prov_tax = Money::zero(cur);
            let mut weighted_sb_bps: i64 = 0;
            let mut weighted_gen_bps: i64 = 0;
            let mut prov_lines = Vec::new();

            for (prov, share_bps) in &allocs {
                let (sb_bps, gen_bps) = ca_prov_corp_rates_bps(*prov);
                let p_sbd = if *share_bps == 10_000 {
                    sbd_slice
                } else {
                    sbd_slice.mul_ratio(*share_bps, 10_000)
                };
                let p_gen = if *share_bps == 10_000 {
                    general_slice
                } else {
                    general_slice.mul_ratio(*share_bps, 10_000)
                };
                let p_tax = p_sbd.mul_bps(sb_bps).add(p_gen.mul_bps(gen_bps));
                prov_tax = prov_tax.add(p_tax);
                weighted_sb_bps += (sb_bps * *share_bps + 5_000) / 10_000;
                weighted_gen_bps += (gen_bps * *share_bps + 5_000) / 10_000;

                prov_lines.push(LineItem {
                    id: format!("t2.prov_tax.{}", prov.code().to_lowercase()),
                    form: if is_sched5 {
                        format!("T2 Sched 5 ({})", prov.code())
                    } else {
                        format!("{} Corp", prov.code())
                    },
                    line_ref: "Line 760".into(),
                    label: if is_sched5 {
                        format!(
                            "{} corporate tax ({:.1}% Sched 5 share, {:.2}% SBD)",
                            prov.name(),
                            *share_bps as f64 / 100.0,
                            sb_bps as f64 / 100.0
                        )
                    } else {
                        format!(
                            "{} corporate tax ({:.2}% SBD)",
                            prov.name(),
                            sb_bps as f64 / 100.0
                        )
                    },
                    amount: p_tax,
                    formula: format!(
                        "{:.2}% on {p_sbd} + {:.2}% on {p_gen}",
                        sb_bps as f64 / 100.0,
                        gen_bps as f64 / 100.0
                    ),
                    citation: if is_sched5 {
                        format!(
                            "CRA T2 Schedule 5 Allocation — {} Corporate Rate",
                            prov.name()
                        )
                    } else {
                        format!("2026 {} Corporate Small Business Rate", prov.name())
                    },
                    inputs: vec![
                        format!("prov_sb_bps = {sb_bps}"),
                        format!("share = {:.1}%", *share_bps as f64 / 100.0),
                    ],
                });
            }

            let total_tax = fed_tax.add(prov_tax);
            let refund = paid.sub(total_tax);
            let combined_sbd_bps = 900 + weighted_sb_bps;

            let mut lines = vec![
                LineItem {
                    id: "t2.gifi_8000".into(),
                    form: "Form T2".into(),
                    line_ref: "GIFI 8000".into(),
                    label: "Corporate gross revenue".into(),
                    amount: gross,
                    formula: "Total active business revenue".into(),
                    citation: "CRA T2 Schedule 125 (GIFI 8000)".into(),
                    inputs: vec![format!("gross = {gross}")],
                },
                LineItem {
                    id: "t2.gifi_9060".into(),
                    form: "Form T2".into(),
                    line_ref: "GIFI 9060".into(),
                    label: "Owner-manager T4 salary".into(),
                    amount: owner_sal,
                    formula: "Deductible corporate salary (flows to personal T4)".into(),
                    citation: "CRA T2 Schedule 125 (GIFI 9060)".into(),
                    inputs: vec![format!("owner_salary = {owner_sal}")],
                },
                LineItem {
                    id: "t2.opex".into(),
                    form: "Form T2".into(),
                    line_ref: "Sched 125".into(),
                    label: "Operating business expenses".into(),
                    amount: opex,
                    formula: "Hardware + Software/Cloud + Studio + Contractors + Fees".into(),
                    citation: "CRA T2 Schedule 125".into(),
                    inputs: input.expenses.summary_parts(cur),
                },
                LineItem {
                    id: "t2.line_360".into(),
                    form: "Form T2".into(),
                    line_ref: "Line 360".into(),
                    label: "Corporate taxable income".into(),
                    amount: taxable,
                    formula: format!("{gross} - {owner_sal} salary - {opex} opex"),
                    citation: "CRA T2 Corporation Income Tax Return, Line 360".into(),
                    inputs: vec![
                        format!("sbd_eligible = {sbd_slice}"),
                        format!("general_rate = {general_slice}"),
                    ],
                },
                LineItem {
                    id: "t2.fed_tax".into(),
                    form: "Form T2".into(),
                    line_ref: "Line 700".into(),
                    label: "Federal Part I corporate tax (9.0% SBD / 15.0% general)".into(),
                    amount: fed_tax,
                    formula: format!("9.00% on {sbd_slice} + 15.00% on {general_slice}"),
                    citation: "CRA T2 Small Business Deduction ($500k limit)".into(),
                    inputs: vec![format!("sbd_slice = {sbd_slice}")],
                },
            ];
            lines.extend(prov_lines);
            lines.push(LineItem {
                id: "t2.total".into(),
                form: "Form T2".into(),
                line_ref: "Line 770".into(),
                label: "Total corporate tax payable".into(),
                amount: total_tax,
                formula: format!("{fed_tax} federal + {prov_tax} provincial"),
                citation: "CRA T2 Line 770".into(),
                inputs: vec![format!(
                    "combined_sbd_rate = {:.2}%",
                    combined_sbd_bps as f64 / 100.0
                )],
            });

            let jurisdiction = if is_sched5 {
                let codes: Vec<&str> = allocs.iter().map(|(p, _)| p.code()).collect();
                format!("Canada CCPC T2 2026 ({} Sched 5)", codes.join("+"))
            } else {
                format!("Canada CCPC T2 2026 ({})", input.ca_province.name())
            };

            TaxReturnResult {
                jurisdiction,
                tax_year: 2026,
                currency: cur,
                gross_income: gross,
                net_business_income: taxable,
                taxable_income: taxable,
                federal_tax: fed_tax,
                regional_tax: prov_tax,
                payroll_se_tax: Money::zero(cur),
                credits: Money::zero(cur),
                total_tax,
                tax_withheld: paid,
                refund_or_owing: refund,
                effective_rate_bps: rate_bps(total_tax, gross),
                marginal_rate_bps: if general_slice.cents > 0 {
                    1_500 + weighted_gen_bps
                } else {
                    combined_sbd_bps
                },
                lines,
                notes: vec![format!(
                    "Canada CCPC Small Business Rate: {:.2}% combined on first $500k active income{}.",
                    combined_sbd_bps as f64 / 100.0,
                    if is_sched5 {
                        " (T2 Schedule 5 multi-province weighted)"
                    } else {
                        ""
                    }
                )],
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn us_ccorp_21_percent_exact() {
        let mut inp = BusinessReturnInput2026::default();
        inp.entity = BusinessEntityType::UsCCorp1120;
        inp.gross_revenue_cents = 200_000_00;
        inp.owner_salary_cents = 60_000_00;
        inp.expenses = CreatorExpenses::default();
        inp.expenses.software_cloud_cents = 40_000_00;
        let res = calculate_business_2026(&inp);
        // 200,000 - 60,000 - 40,000 - 4,590 employer payroll tax (7.65% of the salary)
        assert_eq!(res.taxable_income.cents, 95_410_00);
        assert_eq!(res.total_tax.cents, 20_036_10);
    }

    #[test]
    fn us_scorp_passes_profit_and_loss_to_the_owners() {
        let mut inp = BusinessReturnInput2026::default();
        inp.entity = BusinessEntityType::UsSCorp1120S;
        inp.owner_salary_cents = 200_000_00;
        inp.expenses = CreatorExpenses::default();
        inp.gross_revenue_cents = 400_000_00;
        // Employer tax: 6.2% of 184,500 + 1.45% of 200,000 = 11,439 + 2,900
        let res = calculate_business_2026(&inp);
        assert_eq!(
            res.find_line("1120s.k1_box1").unwrap().amount.cents,
            185_661_00
        );
        assert_eq!(res.total_tax.cents, 0);
        // The salary already used the whole Social Security base: 2.9% of 92.35% is left
        assert!(res.notes[0].contains("4,972.28"), "{}", res.notes[0]);
        inp.gross_revenue_cents = 150_000_00;
        let res = calculate_business_2026(&inp);
        assert_eq!(
            res.find_line("1120s.k1_box1").unwrap().amount.cents,
            -64_339_00
        );
    }

    #[test]
    fn ca_ccpc_bc_11_percent_sbd_exact() {
        let mut inp = BusinessReturnInput2026::default();
        inp.entity = BusinessEntityType::CaCorpT2;
        inp.ca_province = CaProvince::BC;
        inp.gross_revenue_cents = 200_000_00;
        inp.owner_salary_cents = 60_000_00;
        inp.expenses = CreatorExpenses::default();
        inp.expenses.software_cloud_cents = 40_000_00;
        let res = calculate_business_2026(&inp);
        // Taxable = 100k -> 9% fed ($9k) + 2% BC ($2k) = $11,000 exact!
        assert_eq!(res.total_tax.cents, 11_000_00);
    }

    #[test]
    fn ca_ccpc_schedule5_multi_province_exact() {
        let mut inp = BusinessReturnInput2026::default();
        inp.entity = BusinessEntityType::CaCorpT2;
        inp.ca_province = CaProvince::BC;
        inp.ca_schedule5_allocations = vec![CaProvinceAllocation {
            province: CaProvince::ON,
            share_bps: 5_000, // 50% ON (3.2%), 50% BC (2.0%) -> avg 2.6% prov + 9.0% fed = 11.6%
        }];
        inp.gross_revenue_cents = 200_000_00;
        inp.owner_salary_cents = 60_000_00;
        inp.expenses = CreatorExpenses::default();
        inp.expenses.software_cloud_cents = 40_000_00;
        let res = calculate_business_2026(&inp);
        // Taxable = $100k -> $9,000 fed + $1,000 BC + $1,600 ON = $11,600 exact!
        assert_eq!(res.total_tax.cents, 11_600_00);
        assert!(res.find_line("t2.prov_tax.bc").is_some());
        assert!(res.find_line("t2.prov_tax.on").is_some());
    }
}
