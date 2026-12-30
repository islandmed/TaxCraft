use crate::CreatorExpenses;
use crate::ca_provinces_2026::{self, ProvinceInput};
use crate::retirement_2026::{CaRetirementAccount, summarize_ca_retirement};
use serde::{Deserialize, Serialize};
use tc_core::{Bracket, Currency, LineItem, Money, TaxReturnResult, eval_brackets, rate_bps};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CaProvince {
    #[default]
    BC,
    AB,
    SK,
    MB,
    ON,
    QC,
    NB,
    NS,
    PE,
    NL,
    YT,
    NT,
    NU,
}

impl CaProvince {
    pub const ALL: [CaProvince; 13] = [
        CaProvince::BC,
        CaProvince::AB,
        CaProvince::SK,
        CaProvince::MB,
        CaProvince::ON,
        CaProvince::QC,
        CaProvince::NB,
        CaProvince::NS,
        CaProvince::PE,
        CaProvince::NL,
        CaProvince::YT,
        CaProvince::NT,
        CaProvince::NU,
    ];

    pub fn name(self) -> &'static str {
        match self {
            CaProvince::BC => "British Columbia",
            CaProvince::AB => "Alberta",
            CaProvince::SK => "Saskatchewan",
            CaProvince::MB => "Manitoba",
            CaProvince::ON => "Ontario",
            CaProvince::QC => "Quebec",
            CaProvince::NB => "New Brunswick",
            CaProvince::NS => "Nova Scotia",
            CaProvince::PE => "Prince Edward Island",
            CaProvince::NL => "Newfoundland & Labrador",
            CaProvince::YT => "Yukon",
            CaProvince::NT => "Northwest Territories",
            CaProvince::NU => "Nunavut",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            CaProvince::BC => "BC",
            CaProvince::AB => "AB",
            CaProvince::SK => "SK",
            CaProvince::MB => "MB",
            CaProvince::ON => "ON",
            CaProvince::QC => "QC",
            CaProvince::NB => "NB",
            CaProvince::NS => "NS",
            CaProvince::PE => "PE",
            CaProvince::NL => "NL",
            CaProvince::YT => "YT",
            CaProvince::NT => "NT",
            CaProvince::NU => "NU",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CaProvinceAllocation {
    pub province: CaProvince,
    /// Allocation percentage in basis points (e.g., 4000 = 40.00%, max 10000 = 100%)
    pub share_bps: i64,
}

impl Default for CaProvinceAllocation {
    fn default() -> Self {
        Self {
            province: CaProvince::ON,
            share_bps: 2_500,
        }
    }
}

/// Normalizes multi-province allocation shares with the primary province receiving any remaining share up to 100%.
pub fn normalize_ca_allocations(
    primary: CaProvince,
    extras: &[CaProvinceAllocation],
) -> Vec<(CaProvince, i64)> {
    let mut map: Vec<(CaProvince, i64)> = Vec::new();
    for a in extras {
        let bps = a.share_bps.clamp(0, 10_000);
        if bps == 0 {
            continue;
        }
        if let Some(existing) = map.iter_mut().find(|(p, _)| *p == a.province) {
            existing.1 += bps;
        } else {
            map.push((a.province, bps));
        }
    }
    if map.is_empty() {
        return vec![(primary, 10_000)];
    }
    let sum_extras: i64 = map.iter().map(|(_, b)| *b).sum();
    if sum_extras < 10_000 {
        let rem = 10_000 - sum_extras;
        if let Some(existing) = map.iter_mut().find(|(p, _)| *p == primary) {
            existing.1 += rem;
        } else {
            map.insert(0, (primary, rem));
        }
    } else if sum_extras > 10_000 {
        // Normalize proportionally to sum to 10_000 bps
        let mut running = 0i64;
        let len = map.len();
        for (i, (_, b)) in map.iter_mut().enumerate() {
            if i + 1 == len {
                *b = (10_000 - running).max(0);
            } else {
                *b = ((*b as i128 * 10_000) / sum_extras as i128) as i64;
                running += *b;
            }
        }
    }
    map
}

/// Who the spouse or eligible dependant amount is claimed for (lines 30300 and 30400; only one can be claimed).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CaSupport {
    #[default]
    Nobody,
    Spouse,
    EligibleDependant,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct CaReturnInput2026 {
    pub taxpayer_name: String,
    pub province: CaProvince,
    /// CRA Line 43800: Tax transfer from Quebec RL-1 (e.g. live outside QC on Dec 31, worked in QC)
    pub quebec_tax_transfer_cents: i64,
    /// Form T2203: Multi-province business / permanent establishment allocation shares
    pub multi_prov_allocations: Vec<CaProvinceAllocation>,
    pub employment_t4_cents: i64,
    pub freelance_gross_cents: i64,
    pub expenses: CreatorExpenses,
    /// Interest and foreign dividends. Canadian dividends have their own fields.
    pub interest_dividends_cents: i64,
    /// Eligible Canadian dividends actually received (T5 box 24)
    pub eligible_dividends_cents: i64,
    /// Other Canadian dividends actually received (T5 box 10)
    pub other_dividends_cents: i64,
    pub capital_gains_cents: i64,
    /// 65 or older on December 31, 2026
    pub age_65: bool,
    /// Pension, annuity or RRIF income that qualifies for the pension income amount
    pub pension_income_cents: i64,
    /// CPP or QPP benefits (T4A(P) box 20)
    pub cpp_benefits_cents: i64,
    /// Old Age Security pension (T4A(OAS) box 18)
    pub oas_cents: i64,
    pub supports: CaSupport,
    /// Net income (line 23600) of the person supported
    pub supported_net_income_cents: i64,
    pub rrsp_fhsa_contrib_cents: i64,
    pub noa_rrsp_limit_cents: i64,
    pub retirement_accounts: Vec<CaRetirementAccount>,
    pub childcare_expenses_cents: i64,
    pub charity_donations_cents: i64,
    pub medical_expenses_cents: i64,
    pub tuition_fees_cents: i64,
    pub student_loan_interest_cents: i64,
    pub foreign_tax_paid_cents: i64,
    pub tax_withheld_cents: i64,
}

impl Default for CaReturnInput2026 {
    fn default() -> Self {
        Self {
            taxpayer_name: "Jordan Chen".to_string(),
            province: CaProvince::BC,
            quebec_tax_transfer_cents: 0,
            multi_prov_allocations: Vec::new(),
            employment_t4_cents: 52_000_00,
            freelance_gross_cents: 78_000_00,
            expenses: CreatorExpenses {
                hardware_equipment_cents: 3_800_00,
                software_cloud_cents: 2_400_00,
                home_studio_cents: 3_200_00,
                contractors_cents: 4_500_00,
                platform_fees_cents: 2_600_00,
                other_cents: 900_00,
            },
            interest_dividends_cents: 1_200_00,
            eligible_dividends_cents: 0,
            other_dividends_cents: 0,
            age_65: false,
            pension_income_cents: 0,
            cpp_benefits_cents: 0,
            oas_cents: 0,
            supports: CaSupport::Nobody,
            supported_net_income_cents: 0,
            capital_gains_cents: 6_000_00,
            rrsp_fhsa_contrib_cents: 14_000_00,
            noa_rrsp_limit_cents: 33_810_00,
            retirement_accounts: Vec::new(),
            childcare_expenses_cents: 0,
            charity_donations_cents: 0,
            medical_expenses_cents: 0,
            tuition_fees_cents: 0,
            student_loan_interest_cents: 0,
            foreign_tax_paid_cents: 0,
            tax_withheld_cents: 26_000_00,
        }
    }
}

/// 2026 CRA Federal Tax Brackets (lowest rate reduced to 14.0%).
const CA_2026_FED: &[Bracket] = &[
    Bracket {
        up_to_dollars: Some(58_523),
        rate_bps: 1_400,
    },
    Bracket {
        up_to_dollars: Some(117_045),
        rate_bps: 2_050,
    },
    Bracket {
        up_to_dollars: Some(181_440),
        rate_bps: 2_600,
    },
    Bracket {
        up_to_dollars: Some(258_482),
        rate_bps: 2_900,
    },
    Bracket {
        up_to_dollars: None,
        rate_bps: 3_300,
    },
];

// 2026 CPP / CPP2 constants
const CPP_EXEMPTION_DOLLARS: i64 = 3_500;
const CPP_YMPE_DOLLARS: i64 = 74_600;
const CPP2_YAMPE_DOLLARS: i64 = 85_000;

/// Federal BPA 2026: $16,452 up to $181,440 net income, phasing down linearly to $14,829 at $258,482+.
fn federal_bpa_2026(net_income: Money) -> Money {
    let max_bpa = Money::from_dollars(16_452, Currency::CAD);
    let min_bpa = Money::from_dollars(14_829, Currency::CAD);
    let start = Money::from_dollars(181_440, Currency::CAD);
    let end = Money::from_dollars(258_482, Currency::CAD);

    if net_income.cents <= start.cents {
        max_bpa
    } else if net_income.cents >= end.cents {
        min_bpa
    } else {
        let excess = net_income.cents - start.cents;
        let span = end.cents - start.cents;
        let reduction = ((max_bpa.cents - min_bpa.cents) as i128 * excess as i128
            + span as i128 / 2)
            / span as i128;
        Money::from_cents(max_bpa.cents - reduction as i64, Currency::CAD)
    }
}

/// Full amount up to `threshold`, then reduced by 15% of net income above it.
pub(crate) fn age_amount(max: Money, threshold_dollars: i64, net_income: Money) -> Money {
    let over = net_income
        .sub(Money::from_dollars(threshold_dollars, Currency::CAD))
        .max_zero();
    max.sub(over.mul_bps(1_500)).max_zero()
}

pub fn calculate_ca_2026(input: &CaReturnInput2026) -> TaxReturnResult {
    let mut res = calculate(input);
    // The age amount and OAS repayment shrink with income, so the bracket rate alone is too low. Measure it.
    if input.age_65 {
        let mut more = input.clone();
        more.interest_dividends_cents = more.interest_dividends_cents.max(0) + 100_00;
        res.marginal_rate_bps = calculate(&more).total_tax.sub(res.total_tax).cents;
    }
    res
}

fn calculate(input: &CaReturnInput2026) -> TaxReturnResult {
    let cad = |c: i64| Money::from_cents(c, Currency::CAD);
    let emp = cad(input.employment_t4_cents).max_zero();
    let biz_gross = cad(input.freelance_gross_cents).max_zero();
    let biz_exp = input.expenses.total(Currency::CAD).max_zero();
    let biz_net = biz_gross.sub(biz_exp);
    let biz_net_pos = biz_net.max_zero();
    let interest = cad(input.interest_dividends_cents).max_zero();
    let eligible_div = cad(input.eligible_dividends_cents).max_zero();
    let other_div = cad(input.other_dividends_cents).max_zero();
    let taxable_eligible_div = eligible_div.mul_bps(13_800);
    let taxable_other_div = other_div.mul_bps(11_500);
    let taxable_div = taxable_eligible_div.add(taxable_other_div);
    let pension = cad(input.pension_income_cents).max_zero();
    let cpp_benefits = cad(input.cpp_benefits_cents).max_zero();
    let oas = cad(input.oas_cents).max_zero();
    let retirement_income = pension.add(cpp_benefits).add(oas);
    let cap_gains_gross = cad(input.capital_gains_cents).max_zero();
    let cap_gains_taxable = cap_gains_gross.mul_bps(5_000); // 50% inclusion
    let ret_summary = summarize_ca_retirement(
        &input.retirement_accounts,
        input.rrsp_fhsa_contrib_cents,
        input.noa_rrsp_limit_cents,
        emp.cents + biz_net_pos.cents,
    );
    let rrsp = ret_summary.total_deduction_today;
    let foreign_tax_paid = cad(input.foreign_tax_paid_cents).max_zero();
    let qc_transfer = cad(input.quebec_tax_transfer_cents).max_zero();
    let withheld = cad(input.tax_withheld_cents).max_zero().add(qc_transfer);

    // 2026 CPP & CPP2 self-employed contribution math (accounting for T4 pensionable earnings already used)
    let ympe = Money::from_dollars(CPP_YMPE_DOLLARS, Currency::CAD);
    let yampe = Money::from_dollars(CPP2_YAMPE_DOLLARS, Currency::CAD);
    let exemption = Money::from_dollars(CPP_EXEMPTION_DOLLARS, Currency::CAD);

    let total_pensionable_t1 = emp.add(biz_net_pos).min(ympe).sub(exemption).max_zero();
    let emp_pensionable_t1 = emp.min(ympe).sub(exemption).max_zero();
    let se_pensionable_t1 = total_pensionable_t1.sub(emp_pensionable_t1).max_zero();

    // Tier 1: 4.95% base (QPP in Quebec: 5.30%) + 1.00% enhanced per side; the self-employed pay both sides
    let in_quebec = input.province == CaProvince::QC;
    let cpp_base_bps = if in_quebec { 530 } else { 495 };
    let se_cpp1_base_emp_side = se_pensionable_t1.mul_bps(cpp_base_bps);
    let se_cpp1_enhanced_emp_side = se_pensionable_t1.mul_bps(100);
    let se_cpp1_employer_side = se_pensionable_t1.mul_bps(cpp_base_bps + 100);
    let se_cpp1_total = se_cpp1_base_emp_side
        .add(se_cpp1_enhanced_emp_side)
        .add(se_cpp1_employer_side);

    // Tier 2 CPP2: 4.00% per side (8.00% self-employed) between $74,600 and $85,000
    let total_pensionable_t2 = emp.add(biz_net_pos).min(yampe).sub(ympe).max_zero();
    let emp_pensionable_t2 = emp.min(yampe).sub(ympe).max_zero();
    let se_pensionable_t2 = total_pensionable_t2.sub(emp_pensionable_t2).max_zero();
    let se_cpp2_total = se_pensionable_t2.mul_bps(800);

    // Employee T4 enhanced CPP (1.00% of T1 + 4.00% of T2) is also deductible on Line 22215
    let emp_cpp_base = emp_pensionable_t1.mul_bps(cpp_base_bps);
    let emp_cpp_enhanced = emp_pensionable_t1
        .mul_bps(100)
        .add(emp_pensionable_t2.mul_bps(400));

    // EI premiums on T4 earnings (1.63%, or 1.30% plus 0.43% QPIP in Quebec), credited on lines 31200/31205
    let insurable = emp.min(Money::from_dollars(68_900, Currency::CAD));
    let ei_premium = if in_quebec {
        insurable.mul_bps(130).add(
            emp.min(Money::from_dollars(103_000, Currency::CAD))
                .mul_bps(43),
        )
    } else {
        insurable.mul_bps(163)
    };

    let se_cpp_payable = se_cpp1_total.add(se_cpp2_total);
    // Deductible CPP (Line 22200 + 22215): SE employer half + SE enhanced + SE CPP2 + T4 enhanced
    let cpp_deduction = se_cpp1_employer_side
        .add(se_cpp1_enhanced_emp_side)
        .add(se_cpp2_total)
        .add(emp_cpp_enhanced);

    let childcare = cad(input.childcare_expenses_cents).max_zero();
    let charity = cad(input.charity_donations_cents).max_zero();
    let medical = cad(input.medical_expenses_cents).max_zero();
    let tuition = cad(input.tuition_fees_cents).max_zero();
    let student_loan_int = cad(input.student_loan_interest_cents).max_zero();

    let gross_income = emp
        .add(biz_gross)
        .add(interest)
        .add(eligible_div)
        .add(other_div)
        .add(retirement_income)
        .add(cap_gains_gross);
    let total_income = emp
        .add(biz_net)
        .add(interest)
        .add(taxable_div)
        .add(retirement_income)
        .add(cap_gains_taxable);
    let net_before_repayment = total_income
        .sub(cpp_deduction)
        .sub(rrsp)
        .sub(childcare)
        .max_zero();
    // OAS repayment (lines 23500 and 42200): 15% of net income above $95,323, up to the OAS received
    let oas_repayment = net_before_repayment
        .sub(Money::from_dollars(95_323, Currency::CAD))
        .max_zero()
        .mul_bps(1_500)
        .min(oas);
    let net_income = net_before_repayment.sub(oas_repayment);
    let taxable_income = net_income;

    // Federal Tax (2026) + Personal Credits (Medical > min(3% net, $2,890), Charity 14%/29%, Tuition 14%, Student Loan 14%)
    let fed_eval = eval_brackets(taxable_income, CA_2026_FED);
    let fed_bpa = federal_bpa_2026(net_income);
    let cea = if emp.cents > 0 {
        emp.min(Money::from_dollars(1_501, Currency::CAD))
    } else {
        Money::zero(Currency::CAD)
    };
    let med_floor = net_income
        .mul_bps(300)
        .min(Money::from_dollars(2_890, Currency::CAD));
    let med_eligible = medical.sub(med_floor).max_zero();

    // Donations count up to 75% of net income
    let charity = charity.min(net_income.mul_bps(7_500));
    let charity_t1 = charity.min(Money::from_dollars(200, Currency::CAD));
    let charity_t2 = charity.sub(charity_t1).max_zero();
    let charity_33 = charity_t2.min(
        taxable_income
            .sub(Money::from_dollars(258_482, Currency::CAD))
            .max_zero(),
    );
    let fed_charity_credit = charity_t1
        .mul_bps(1_400)
        .add(charity_33.mul_bps(3_300))
        .add(charity_t2.sub(charity_33).mul_bps(2_900));

    let cpp_credit_base = emp_cpp_base.add(se_cpp1_base_emp_side);
    let supported_income = (input.supports != CaSupport::Nobody)
        .then(|| cad(input.supported_net_income_cents).max_zero());
    // The maximum shrinks at high incomes exactly as the basic amount does
    let fed_support = supported_income.map_or(cad(0), |income| fed_bpa.sub(income).max_zero());
    let fed_age = if input.age_65 {
        age_amount(
            Money::from_dollars(9_208, Currency::CAD),
            46_432,
            net_income,
        )
    } else {
        cad(0)
    };
    let pension_for_credit = if input.age_65 { pension } else { cad(0) };
    let fed_pension = pension_for_credit.min(Money::from_dollars(2_000, Currency::CAD));
    let fed_non_ref_base = fed_bpa
        .add(fed_support)
        .add(fed_age)
        .add(fed_pension)
        .add(cpp_credit_base)
        .add(ei_premium)
        .add(cea)
        .add(med_eligible)
        .add(tuition)
        .add(student_loan_int);
    let fed_non_ref_credit = fed_non_ref_base.mul_bps(1_400).add(fed_charity_credit);
    let fed_dividend_credit = taxable_eligible_div
        .mul_ratio(150_198, 1_000_000)
        .add(taxable_other_div.mul_ratio(90_301, 1_000_000));
    let fed_before_ftc = fed_eval
        .tax
        .sub(fed_non_ref_credit)
        .sub(fed_dividend_credit)
        .max_zero();
    let ftc = foreign_tax_paid.min(fed_before_ftc);
    let fed_after_ftc = fed_before_ftc.sub(ftc);

    // Multi-province Form T2203 allocations (defaults to 100% Dec 31 province when empty)
    let allocations = normalize_ca_allocations(input.province, &input.multi_prov_allocations);
    let is_multi_prov = allocations.len() > 1;
    let qc_share_bps: i64 = allocations
        .iter()
        .find(|(p, _)| *p == CaProvince::QC)
        .map(|(_, b)| *b)
        .unwrap_or(0);
    // Quebec 16.5% Federal Quebec Abatement (Line 44000), prorated by QC share under T2203
    let qc_abatement = if qc_share_bps > 0 {
        fed_after_ftc.mul_bps(1_650).mul_ratio(qc_share_bps, 10_000)
    } else {
        Money::zero(Currency::CAD)
    };
    let fed_net_tax = fed_after_ftc.sub(qc_abatement).max_zero();

    // Provincial Tax (2026) — single Dec 31 province OR Form T2203 multi-jurisdiction split
    let mut prov_net_tax = Money::zero(Currency::CAD);
    let mut prov_non_ref_credit_total = Money::zero(Currency::CAD);
    let mut weighted_prov_marginal_bps: i64 = 0;
    let mut prov_lines: Vec<LineItem> = Vec::new();

    for (prov, share_bps) in &allocations {
        let resident = *prov == input.province;
        let p = ca_provinces_2026::calculate(
            *prov,
            &ProvinceInput {
                taxable: taxable_income,
                net_income,
                work_income: emp.add(biz_net_pos),
                federal_bpa: fed_bpa,
                cpp_ei: cpp_credit_base.add(ei_premium),
                canada_employment: cea,
                medical,
                tuition,
                student_loan_interest: student_loan_int,
                donations: charity,
                age_65: input.age_65,
                pension: pension_for_credit,
                supported_income,
                eligible_dividends: taxable_eligible_div,
                other_dividends: taxable_other_div,
                resident,
            },
        );
        let share = |m: Money| {
            if *share_bps == 10_000 {
                m
            } else {
                m.mul_ratio(*share_bps, 10_000)
            }
        };
        let (full_prov_tax, prov_credit, prov_bpa) = (p.tax, p.credits, p.basic_amount);
        let alloc_tax = share(full_prov_tax);
        prov_net_tax = prov_net_tax.add(alloc_tax).add(p.health_premium);
        prov_non_ref_credit_total =
            prov_non_ref_credit_total.add(share(prov_credit.add(p.dividend_credit)));
        weighted_prov_marginal_bps += (p.marginal_bps * *share_bps + 5_000) / 10_000;
        let extras = {
            let mut t = String::new();
            if p.surtax.cents > 0 {
                t.push_str(&format!(" + surtax {}", p.surtax));
            }
            if p.dividend_credit.cents > 0 {
                t.push_str(&format!(" - dividend credit {}", p.dividend_credit));
            }
            if p.reduction.cents > 0 {
                t.push_str(&format!(" - tax reduction {}", p.reduction));
            }
            t
        };

        prov_lines.push(LineItem {
            id: format!("prov.{}.line_42800", prov.code().to_lowercase()),
            form: if is_multi_prov {
                format!("Form T2203 ({})", prov.code())
            } else {
                format!("Form {}428", prov.code())
            },
            line_ref: "Line 42800".into(),
            label: if is_multi_prov {
                format!("{} provincial tax ({:.1}% T2203 share)", prov.name(), *share_bps as f64 / 100.0)
            } else {
                format!("Net {} provincial tax", prov.name())
            },
            amount: alloc_tax,
            formula: if is_multi_prov {
                format!(
                    "{:.1}% share * full {} tax {full_prov_tax} (Gross [{}] - credits {prov_credit}{extras})",
                    *share_bps as f64 / 100.0,
                    prov.code(),
                    p.breakdown
                )
            } else {
                format!(
                    "Gross [{}] - credits {prov_credit} (basic amount {prov_bpa}){extras}",
                    p.breakdown
                )
            },
            citation: if is_multi_prov {
                format!("CRA Form T2203 Multi-Jurisdiction Provincial Tax ({})", prov.code())
            } else {
                format!("CRA 2026 {}428 Provincial Tax Table", prov.code())
            },
            inputs: vec![
                format!("prov_gross = {}", p.gross),
                format!("prov_credits = {prov_credit}"),
                format!("share = {:.1}%", *share_bps as f64 / 100.0),
            ],
        });
        if p.health_premium.cents > 0 {
            prov_lines.push(LineItem {
                id: "prov.on.health_premium".into(),
                form: "Form ON428".into(),
                line_ref: "Health Premium".into(),
                label: "Ontario Health Premium".into(),
                amount: p.health_premium,
                formula: format!("By taxable income of {taxable_income}, up to $900"),
                citation: "CRA Form ON428, Ontario Health Premium".into(),
                inputs: vec![format!("taxable_income = {taxable_income}")],
            });
        }
    }

    let total_credits = fed_non_ref_credit
        .add(fed_dividend_credit)
        .add(prov_non_ref_credit_total)
        .add(ftc);
    let total_tax = fed_net_tax
        .add(prov_net_tax)
        .add(se_cpp_payable)
        .add(oas_repayment);
    let refund_or_owing = withheld.sub(total_tax);
    let combined_marginal_bps = fed_eval.marginal_rate_bps + weighted_prov_marginal_bps;

    let mut lines = Vec::new();
    if emp.cents > 0 || (biz_gross.cents == 0 && biz_exp.cents == 0) {
        lines.push(LineItem {
            id: "t1.line_10100".into(),
            form: "T1 General".into(),
            line_ref: "Line 10100".into(),
            label: "Employment income (T4 Box 14)".into(),
            amount: emp,
            formula: "Direct input from T4 slips".into(),
            citation: "CRA T1 General, Line 10100".into(),
            inputs: vec![format!("t4_employment = {emp}")],
        });
    }
    if biz_gross.cents > 0 || biz_exp.cents > 0 {
        lines.push(LineItem {
            id: "t2125.line_13500".into(),
            form: "Form T2125".into(),
            line_ref: "Line 13500".into(),
            label: "Net self-employment / business income".into(),
            amount: biz_net,
            formula: format!("{biz_gross} gross revenue - {biz_exp} business expenses"),
            citation: "CRA Form T2125 / T1 Line 13500".into(),
            inputs: {
                let mut v = vec![format!("gross_revenue = {biz_gross}")];
                v.extend(input.expenses.summary_parts(Currency::CAD));
                v
            },
        });
    }
    let mut income_line =
        |id: &str, line_ref: &str, label: &str, amount: Money, formula: String| {
            if amount.cents > 0 {
                lines.push(LineItem {
                    id: id.into(),
                    form: "T1 General".into(),
                    line_ref: line_ref.into(),
                    label: label.into(),
                    amount,
                    formula,
                    citation: format!("CRA T1 General, {line_ref}"),
                    inputs: vec![],
                });
            }
        };
    income_line(
        "t1.line_11300",
        "Line 11300",
        "Old Age Security pension",
        oas,
        "T4A(OAS) box 18".into(),
    );
    income_line(
        "t1.line_11400",
        "Line 11400",
        "CPP or QPP benefits",
        cpp_benefits,
        "T4A(P) box 20".into(),
    );
    income_line(
        "t1.line_11500",
        "Line 11500",
        "Pension or RRIF income",
        pension,
        "T4A or T4RIF slips".into(),
    );
    income_line(
        "t1.line_12000",
        "Line 12000",
        "Taxable Canadian dividends",
        taxable_div,
        format!("138% * {eligible_div} eligible + 115% * {other_div} other"),
    );
    income_line(
        "t1.line_12100",
        "Line 12100",
        "Interest and other investment income",
        interest,
        "Direct input".into(),
    );
    if cap_gains_taxable.cents > 0 {
        lines.push(LineItem {
            id: "sched3.line_12700".into(),
            form: "Schedule 3".into(),
            line_ref: "Line 12700".into(),
            label: "Taxable capital gains (50% inclusion)".into(),
            amount: cap_gains_taxable,
            formula: format!("50% * {cap_gains_gross} realized capital gains"),
            citation: "CRA Schedule 3 / T1 Line 12700".into(),
            inputs: vec![format!("capital_gains_gross = {cap_gains_gross}")],
        });
    }
    if rrsp.cents > 0 {
        lines.push(LineItem {
            id: "t1.line_20800".into(),
            form: "T1 General".into(),
            line_ref: "20700/20800".into(),
            label: "RRSP / FHSA / RPP Pension deductions".into(),
            amount: rrsp,
            formula: format!(
                "RRSP {} (cap {}) + FHSA {} + RPP {} (DPSP PA {} not double-counted; 2027 new RRSP room ~{})",
                ret_summary.rrsp_deductible,
                ret_summary.rrsp_limit,
                ret_summary.fhsa_deductible,
                ret_summary.rpp_deductible,
                ret_summary.dpsp_pa_total,
                ret_summary.projected_2027_rrsp_new_room
            ),
            citation: "CRA Schedule 7 (Line 20800), Schedule 15 (20805), Line 20700 & T4 Box 52".into(),
            inputs: vec![
                format!("rrsp = {}", ret_summary.rrsp_deductible),
                format!("fhsa = {}", ret_summary.fhsa_deductible),
                format!("rpp = {}", ret_summary.rpp_deductible),
                format!("dpsp_pa = {}", ret_summary.dpsp_pa_total),
            ],
        });
    }
    if childcare.cents > 0 {
        lines.push(LineItem {
            id: "t778.line_21400".into(),
            form: "Form T778".into(),
            line_ref: "Line 21400".into(),
            label: "Child care expenses deduction".into(),
            amount: childcare,
            formula: "Deductible childcare expenses (Form T778)".into(),
            citation: "CRA T1 Line 21400 / Form T778".into(),
            inputs: vec![format!("childcare = {childcare}")],
        });
    }
    if se_cpp_payable.cents > 0 {
        lines.push(LineItem {
            id: "sched8.line_42100".into(),
            form: "Schedule 8".into(),
            line_ref: "Line 42100".into(),
            label: "Self-employed CPP & CPP2 payable".into(),
            amount: se_cpp_payable,
            formula: format!(
                "{} on {se_pensionable_t1} (2026 YMPE $74,600) = {se_cpp1_total} + CPP2 8.00% on {se_pensionable_t2} (YAMPE $85,000) = {se_cpp2_total}",
                if in_quebec { "QPP 12.60%" } else { "CPP 11.90%" }
            ),
            citation: "CRA Schedule 8 (2026 YMPE $74,600 / YAMPE $85,000)".into(),
            inputs: vec![
                format!("cpp_deduction_22200 = {cpp_deduction}"),
                format!("cpp_credit_base_31000 = {cpp_credit_base}"),
            ],
        });
    }
    if oas_repayment.cents > 0 {
        lines.push(LineItem {
            id: "t1.line_42200".into(),
            form: "T1 General".into(),
            line_ref: "Line 23500".into(),
            label: "OAS pension you repay".into(),
            amount: oas_repayment,
            formula: format!("15% * (net income {net_before_repayment} - $95,323), up to the OAS received. Deducted from income and added to tax."),
            citation: "CRA T1 General, Lines 23500 & 42200".into(),
            inputs: vec![format!("oas = {oas}")],
        });
    }
    lines.push(LineItem {
        id: "t1.line_26000".into(),
        form: "T1 General".into(),
        line_ref: "Line 26000".into(),
        label: "Taxable income".into(),
        amount: taxable_income,
        formula: format!("Total income {total_income} - CPP ded {cpp_deduction} - RRSP {rrsp} - childcare {childcare} - OAS repayment {oas_repayment}"),
        citation: "CRA T1 General, Line 26000".into(),
        inputs: vec![
            format!("total_income = {total_income}"),
            format!("rrsp_fhsa = {rrsp}"),
            format!("childcare = {childcare}"),
        ],
    });
    if fed_charity_credit.cents > 0
        || med_eligible.cents > 0
        || tuition.cents > 0
        || student_loan_int.cents > 0
    {
        lines.push(LineItem {
            id: "t1.personal_credits".into(),
            form: "T1 Credits".into(),
            line_ref: "Sched 9/11".into(),
            label: "Personal tax credits (Charity, Medical, Tuition, Student Loans)".into(),
            amount: fed_charity_credit.add(med_eligible.add(tuition).add(student_loan_int).mul_bps(1_400)),
            formula: format!(
                "Charity credit {fed_charity_credit} (14%/$200 + 29% over) + 14% * (medical {med_eligible} + tuition {tuition} + student loan int {student_loan_int})"
            ),
            citation: "CRA Schedule 9, Schedule 11, Lines 31900 & 33099".into(),
            inputs: vec![
                format!("charity = {charity}"),
                format!("med_eligible = {med_eligible}"),
                format!("tuition = {tuition}"),
            ],
        });
    }
    let mut credit_line =
        |id: &str, line_ref: &str, label: &str, amount: Money, formula: String| {
            if amount.cents > 0 {
                lines.push(LineItem {
                    id: id.into(),
                    form: "T1 Credits".into(),
                    line_ref: line_ref.into(),
                    label: label.into(),
                    amount,
                    formula,
                    citation: format!("CRA T1 General, {line_ref} (2026 amounts)"),
                    inputs: vec![],
                });
            }
        };
    let (support_line, support_label) = match input.supports {
        CaSupport::EligibleDependant => ("Line 30400", "Federal eligible dependant credit"),
        _ => ("Line 30300", "Federal spouse or partner credit"),
    };
    credit_line(
        "t1.line_30300",
        support_line,
        support_label,
        fed_support.mul_bps(1_400),
        format!("14% * {fed_support} ({fed_bpa} less their net income)"),
    );
    credit_line(
        "t1.line_30100",
        "Line 30100",
        "Federal age credit",
        fed_age.mul_bps(1_400),
        format!("14% * {fed_age} ($9,208 less 15% of net income over $46,432)"),
    );
    credit_line(
        "t1.line_31400",
        "Line 31400",
        "Federal pension income credit",
        fed_pension.mul_bps(1_400),
        format!("14% * {fed_pension} (up to $2,000)"),
    );
    credit_line(
        "t1.line_40425",
        "Line 40425",
        "Federal dividend tax credit",
        fed_dividend_credit,
        format!("15.0198% * {taxable_eligible_div} + 9.0301% * {taxable_other_div}"),
    );
    lines.push(LineItem {
        id: "t1.line_42000".into(),
        form: "T1 Federal".into(),
        line_ref: "Line 42000".into(),
        label: "Net federal tax (2026 14%-33% brackets)".into(),
        amount: fed_net_tax,
        formula: format!(
            "Gross [{}] - federal credits {fed_non_ref_credit} - dividend credit {fed_dividend_credit} - FTC {ftc}",
            fed_eval.breakdown
        ),
        citation: "CRA 2026 Federal Tax Table (lowest rate 14.0%, BPA $16,452)".into(),
        inputs: vec![format!("fed_gross = {}", fed_eval.tax), format!("fed_credits = {fed_non_ref_credit}")],
    });
    lines.extend(prov_lines);
    if qc_transfer.cents > 0 {
        lines.push(LineItem {
            id: "t1.line_43800".into(),
            form: "T1 General".into(),
            line_ref: "Line 43800".into(),
            label: "Tax transfer for residents of / working in Quebec (RL-1)".into(),
            amount: qc_transfer,
            formula: format!(
                "Cross-province RL-1 / CRA tax transfer applied to payments: {qc_transfer}"
            ),
            citation: "CRA T1 General, Line 43800 (Quebec / Rest-of-Canada Tax Transfer)".into(),
            inputs: vec![format!("qc_transfer = {qc_transfer}")],
        });
    }
    if ftc.cents > 0 {
        lines.push(LineItem {
            id: "t2209.line_40500".into(),
            form: "Form T2209".into(),
            line_ref: "Line 40500".into(),
            label: "Federal Foreign Tax Credit".into(),
            amount: ftc,
            formula: format!(
                "min(foreign tax paid {foreign_tax_paid}, federal tax {fed_before_ftc})"
            ),
            citation: "CRA Form T2209 Federal Foreign Tax Credit".into(),
            inputs: vec![format!("foreign_tax_paid = {foreign_tax_paid}")],
        });
    }
    lines.push(LineItem {
        id: "t1.line_43500".into(),
        form: "T1 General".into(),
        line_ref: "Line 43500".into(),
        label: if se_cpp_payable.cents > 0 {
            "Total payable (Federal + Provincial + SE CPP)".into()
        } else {
            "Total payable (Federal + Provincial)".into()
        },
        amount: total_tax,
        formula: format!("{fed_net_tax} federal + {prov_net_tax} {} + {se_cpp_payable} SE CPP + {oas_repayment} OAS repayment", input.province.code()),
        citation: "CRA T1 General, Line 43500".into(),
        inputs: vec![
            format!("federal = {fed_net_tax}"),
            format!("provincial = {prov_net_tax}"),
            format!("se_cpp = {se_cpp_payable}"),
        ],
    });
    lines.push(LineItem {
        id: "t1.line_48400_48500".into(),
        form: "T1 General".into(),
        line_ref: if refund_or_owing.cents >= 0 {
            "Line 48400"
        } else {
            "Line 48500"
        }
        .into(),
        label: if refund_or_owing.cents >= 0 {
            "Estimated CRA Refund"
        } else {
            "Estimated CRA Balance Owing"
        }
        .into(),
        amount: refund_or_owing,
        formula: format!("Tax deducted/instalments {withheld} - total payable {total_tax}"),
        citation: "CRA T1 General, Lines 48400 / 48500".into(),
        inputs: vec![
            format!("withheld = {withheld}"),
            format!("total_tax = {total_tax}"),
        ],
    });

    let mut notes = vec![if is_multi_prov {
        let parts: Vec<String> = allocations
            .iter()
            .map(|(p, b)| format!("{} {:.0}%", p.code(), *b as f64 / 100.0))
            .collect();
        format!(
            "Form T2203 Multi-Province allocation active: {} (2026 CRA Federal 14.0% base).",
            parts.join(" / ")
        )
    } else {
        format!(
            "2026 CRA Federal (14.0% base rate) + {} ({}) provincial pack active.",
            input.province.name(),
            input.province.code()
        )
    }];
    if qc_transfer.cents > 0 {
        notes.push(format!(
            "Line 43800 Quebec/RoC cross-province tax transfer of {qc_transfer} applied."
        ));
    }
    notes.extend(ret_summary.warnings);
    match input.province {
        CaProvince::NB | CaProvince::NS | CaProvince::PE | CaProvince::NL => notes.push(format!(
            "{}'s low-income tax reduction isn't included, so tax may be overstated at lower incomes.",
            input.province.name()
        )),
        CaProvince::QC => notes.push(
            "Quebec's drug insurance premium and Health Services Fund contribution aren't included.".into(),
        ),
        _ => {}
    }

    let jurisdiction = if is_multi_prov {
        let codes: Vec<&str> = allocations.iter().map(|(p, _)| p.code()).collect();
        format!("Canada 2026 ({} T2203)", codes.join("+"))
    } else {
        format!("Canada 2026 ({})", input.province.name())
    };

    TaxReturnResult {
        jurisdiction,
        tax_year: 2026,
        currency: Currency::CAD,
        gross_income,
        net_business_income: biz_net,
        taxable_income,
        federal_tax: fed_net_tax,
        regional_tax: prov_net_tax,
        payroll_se_tax: se_cpp_payable,
        credits: total_credits,
        total_tax,
        tax_withheld: withheld,
        refund_or_owing,
        effective_rate_bps: rate_bps(total_tax, total_income),
        marginal_rate_bps: combined_marginal_bps,
        lines,
        notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ca_2026_bc_t4_basic_exact() {
        let input = CaReturnInput2026 {
            province: CaProvince::BC,
            employment_t4_cents: 50_000_00,
            freelance_gross_cents: 0,
            expenses: CreatorExpenses::default(),
            interest_dividends_cents: 0,
            capital_gains_cents: 0,
            rrsp_fhsa_contrib_cents: 0,
            foreign_tax_paid_cents: 0,
            tax_withheld_cents: 8_000_00,
            ..Default::default()
        };
        let res = calculate_ca_2026(&input);
        assert!(res.federal_tax.cents > 0);
        assert!(res.regional_tax.cents > 0);
        // Combined marginal rate at $50k in BC: 14.00% fed + 5.60% BC (BC Budget 2026) = 19.60% (1960 bps)
        assert_eq!(res.marginal_rate_bps, 1_960);
    }

    #[test]
    fn ca_2026_rrsp_reduces_tax() {
        let base_in = CaReturnInput2026::default();
        let mut high_rrsp = base_in.clone();
        high_rrsp.rrsp_fhsa_contrib_cents += 10_000_00;
        let base = calculate_ca_2026(&base_in);
        let next = calculate_ca_2026(&high_rrsp);
        assert!(next.total_tax.cents < base.total_tax.cents);
    }

    #[test]
    fn ca_2026_t2203_multi_province_and_line_43800() {
        let mut inp = CaReturnInput2026 {
            province: CaProvince::ON,
            employment_t4_cents: 40_000_00,
            freelance_gross_cents: 60_000_00,
            expenses: CreatorExpenses::default(),
            interest_dividends_cents: 0,
            capital_gains_cents: 0,
            rrsp_fhsa_contrib_cents: 0,
            quebec_tax_transfer_cents: 2_500_00,
            multi_prov_allocations: vec![CaProvinceAllocation {
                province: CaProvince::AB,
                share_bps: 4_000, // 40% AB, remaining 60% ON
            }],
            tax_withheld_cents: 15_000_00,
            ..Default::default()
        };
        let multi = calculate_ca_2026(&inp);
        assert!(multi.find_line("t1.line_43800").is_some());
        assert!(multi.find_line("prov.on.line_42800").is_some());
        assert!(multi.find_line("prov.ab.line_42800").is_some());
        assert_eq!(multi.tax_withheld.cents, 17_500_00);
        // Compare against 100% ON: adding 40% AB changes provincial tax cleanly
        inp.multi_prov_allocations.clear();
        let on_only = calculate_ca_2026(&inp);
        assert_ne!(multi.regional_tax.cents, on_only.regional_tax.cents);
    }
}
