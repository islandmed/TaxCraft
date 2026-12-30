use crate::CreatorExpenses;
use crate::retirement_2026::{UsAgeBand, UsRetirementAccount, summarize_us_retirement};
use crate::us_states_2026::{AdditionalStateFiling, calculate_us_multistate_2026};
use serde::{Deserialize, Serialize};
use tc_core::{Bracket, Currency, LineItem, Money, TaxReturnResult, eval_brackets, rate_bps};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum UsFilingStatus {
    #[default]
    Single,
    MarriedFilingJointly,
    HeadOfHousehold,
}

impl UsFilingStatus {
    pub fn label(self) -> &'static str {
        match self {
            UsFilingStatus::Single => "Single",
            UsFilingStatus::MarriedFilingJointly => "Married Filing Jointly",
            UsFilingStatus::HeadOfHousehold => "Head of Household",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct UsReturnInput2026 {
    pub taxpayer_name: String,
    pub filing_status: UsFilingStatus,
    pub state_code: String,
    pub home_state_withheld_cents: i64,
    pub additional_states: Vec<AdditionalStateFiling>,
    pub wages_w2_cents: i64,
    pub freelance_gross_cents: i64,
    pub expenses: CreatorExpenses,
    pub interest_dividends_cents: i64,
    pub long_term_cap_gains_cents: i64,
    pub retirement_contrib_cents: i64,
    pub age_band: UsAgeBand,
    pub retirement_accounts: Vec<UsRetirementAccount>,
    pub itemized_deductions_cents: i64,
    pub qualifying_children: u8,
    pub childcare_expenses_cents: i64,
    pub student_loan_interest_cents: i64,
    pub charity_donations_cents: i64,
    pub mortgage_interest_cents: i64,
    pub state_local_tax_paid_cents: i64,
    pub medical_expenses_cents: i64,
    pub foreign_tax_paid_cents: i64,
    pub federal_withheld_cents: i64,
}

impl Default for UsReturnInput2026 {
    fn default() -> Self {
        Self {
            taxpayer_name: "Alex Mercer".to_string(),
            filing_status: UsFilingStatus::Single,
            state_code: "WA".to_string(),
            home_state_withheld_cents: 0,
            additional_states: Vec::new(),
            wages_w2_cents: 45_000_00,
            freelance_gross_cents: 92_000_00,
            expenses: CreatorExpenses {
                hardware_equipment_cents: 4_200_00,
                software_cloud_cents: 2_850_00,
                home_studio_cents: 3_600_00,
                contractors_cents: 6_500_00,
                platform_fees_cents: 3_150_00,
                other_cents: 1_200_00,
            },
            interest_dividends_cents: 1_450_00,
            long_term_cap_gains_cents: 8_500_00,
            retirement_contrib_cents: 12_000_00,
            age_band: UsAgeBand::Under50,
            retirement_accounts: Vec::new(),
            itemized_deductions_cents: 0,
            qualifying_children: 0,
            childcare_expenses_cents: 0,
            student_loan_interest_cents: 0,
            charity_donations_cents: 0,
            mortgage_interest_cents: 0,
            state_local_tax_paid_cents: 0,
            medical_expenses_cents: 0,
            foreign_tax_paid_cents: 0,
            federal_withheld_cents: 22_000_00,
        }
    }
}

/// 2026 IRS Federal Ordinary Income Tax Brackets.
const US_2026_SINGLE: &[Bracket] = &[
    Bracket {
        up_to_dollars: Some(12_400),
        rate_bps: 1_000,
    },
    Bracket {
        up_to_dollars: Some(50_400),
        rate_bps: 1_200,
    },
    Bracket {
        up_to_dollars: Some(105_700),
        rate_bps: 2_200,
    },
    Bracket {
        up_to_dollars: Some(201_775),
        rate_bps: 2_400,
    },
    Bracket {
        up_to_dollars: Some(256_225),
        rate_bps: 3_200,
    },
    Bracket {
        up_to_dollars: Some(640_600),
        rate_bps: 3_500,
    },
    Bracket {
        up_to_dollars: None,
        rate_bps: 3_700,
    },
];

const US_2026_MFJ: &[Bracket] = &[
    Bracket {
        up_to_dollars: Some(24_800),
        rate_bps: 1_000,
    },
    Bracket {
        up_to_dollars: Some(100_800),
        rate_bps: 1_200,
    },
    Bracket {
        up_to_dollars: Some(211_400),
        rate_bps: 2_200,
    },
    Bracket {
        up_to_dollars: Some(403_550),
        rate_bps: 2_400,
    },
    Bracket {
        up_to_dollars: Some(512_450),
        rate_bps: 3_200,
    },
    Bracket {
        up_to_dollars: Some(768_700),
        rate_bps: 3_500,
    },
    Bracket {
        up_to_dollars: None,
        rate_bps: 3_700,
    },
];

const US_2026_HOH: &[Bracket] = &[
    Bracket {
        up_to_dollars: Some(17_700),
        rate_bps: 1_000,
    },
    Bracket {
        up_to_dollars: Some(67_450),
        rate_bps: 1_200,
    },
    Bracket {
        up_to_dollars: Some(105_700),
        rate_bps: 2_200,
    },
    Bracket {
        up_to_dollars: Some(201_750),
        rate_bps: 2_400,
    },
    Bracket {
        up_to_dollars: Some(256_200),
        rate_bps: 3_200,
    },
    Bracket {
        up_to_dollars: Some(640_600),
        rate_bps: 3_500,
    },
    Bracket {
        up_to_dollars: None,
        rate_bps: 3_700,
    },
];

/// 2026 IRS Social Security Wage Base: $184,500.
const US_2026_SS_WAGE_BASE_DOLLARS: i64 = 184_500;

/// 2026 Child Tax Credit per qualifying child (Rev. Proc. 2025-32 sec. 4.05).
const US_2026_CTC_DOLLARS: i64 = 2_200;

/// 2026 state and local tax cap, IRC sec. 164(b)(6)-(7): $40,400, reduced by 30% of
/// modified AGI over $505,000, never below $10,000. Same for single, joint and HoH.
pub(crate) fn salt_cap_2026_cents(agi_cents: i64) -> i64 {
    let over = (agi_cents - 505_000_00).max(0);
    (40_400_00 - over / 10 * 3 - over % 10 * 3 / 10).max(10_000_00)
}

fn standard_deduction_2026(status: UsFilingStatus) -> Money {
    let dollars = match status {
        UsFilingStatus::Single => 16_100,
        UsFilingStatus::MarriedFilingJointly => 32_200,
        UsFilingStatus::HeadOfHousehold => 24_150,
    };
    Money::from_dollars(dollars, Currency::USD)
}

fn ltcg_thresholds_2026(status: UsFilingStatus) -> (i64, i64) {
    match status {
        UsFilingStatus::Single => (49_450, 545_500),
        UsFilingStatus::MarriedFilingJointly => (98_900, 613_700),
        UsFilingStatus::HeadOfHousehold => (66_200, 579_600),
    }
}

fn eval_ltcg_stacked(
    ordinary_taxable: Money,
    ltcg: Money,
    status: UsFilingStatus,
) -> (Money, String) {
    let ltcg = ltcg.max_zero();
    if ltcg.cents == 0 {
        return (
            Money::zero(Currency::USD),
            "No long-term capital gains".into(),
        );
    }
    let (zero_cap_d, fifteen_cap_d) = ltcg_thresholds_2026(status);
    let zero_cap = zero_cap_d * 100;
    let fifteen_cap = fifteen_cap_d * 100;

    let start = ordinary_taxable.cents.max(0);
    let end = start + ltcg.cents;

    let slice_0 = (end.min(zero_cap) - start.min(zero_cap)).max(0);
    let slice_15 = (end.min(fifteen_cap) - start.max(zero_cap).min(fifteen_cap)).max(0);
    let slice_20 = (end - start.max(fifteen_cap)).max(0);

    let tax_15 = Money::from_cents(slice_15, Currency::USD).mul_bps(1_500);
    let tax_20 = Money::from_cents(slice_20, Currency::USD).mul_bps(2_000);
    let total = tax_15.add(tax_20);

    let mut parts = Vec::new();
    if slice_0 > 0 {
        parts.push(format!(
            "0% on {}",
            Money::from_cents(slice_0, Currency::USD)
        ));
    }
    if slice_15 > 0 {
        parts.push(format!(
            "15% on {} = {}",
            Money::from_cents(slice_15, Currency::USD),
            tax_15
        ));
    }
    if slice_20 > 0 {
        parts.push(format!(
            "20% on {} = {}",
            Money::from_cents(slice_20, Currency::USD),
            tax_20
        ));
    }
    (total, parts.join(" + "))
}

pub fn calculate_us_2026(input: &UsReturnInput2026) -> TaxReturnResult {
    let usd = |c: i64| Money::from_cents(c, Currency::USD);
    let wages = usd(input.wages_w2_cents).max_zero();
    let biz_gross = usd(input.freelance_gross_cents).max_zero();
    let biz_exp = input.expenses.total(Currency::USD).max_zero();
    let biz_net = biz_gross.sub(biz_exp);
    let biz_net_pos = biz_net.max_zero();
    let interest_div = usd(input.interest_dividends_cents).max_zero();
    let ltcg = usd(input.long_term_cap_gains_cents).max_zero();
    let ret_summary = summarize_us_retirement(
        &input.retirement_accounts,
        input.retirement_contrib_cents,
        input.age_band,
    );
    let retirement = ret_summary.total_schedule1_deduction;
    let itemized = usd(input.itemized_deductions_cents).max_zero();
    let foreign_tax_paid = usd(input.foreign_tax_paid_cents).max_zero();
    let withheld = usd(input.federal_withheld_cents).max_zero();

    // Schedule SE (2026): 92.35% of net profit; 12.4% SS up to $184,500 combined with W-2; 2.9% Medicare uncapped.
    let se_earnings = if biz_net_pos.cents >= 400_00 {
        biz_net_pos.mul_bps(9_235)
    } else {
        Money::zero(Currency::USD)
    };
    let ss_cap_remaining = Money::from_dollars(US_2026_SS_WAGE_BASE_DOLLARS, Currency::USD)
        .sub(wages)
        .max_zero();
    let ss_taxable = se_earnings.min(ss_cap_remaining);
    let ss_tax = ss_taxable.mul_bps(1_240);
    let medicare_tax = se_earnings.mul_bps(290);
    let se_tax = ss_tax.add(medicare_tax);
    let se_deduction = se_tax.mul_ratio(1, 2);

    // Form 1040 Total Income & AGI (including Student Loan Interest up to $2,500)
    let gross_income = wages.add(biz_gross).add(interest_div).add(ltcg);
    let total_income = wages.add(biz_net).add(interest_div).add(ltcg);
    let student_loan_ded = usd(input.student_loan_interest_cents)
        .max_zero()
        .min(Money::from_dollars(2_500, Currency::USD));
    let adjustments = se_deduction.add(retirement).add(student_loan_ded);
    let agi = total_income.sub(adjustments).max_zero();

    // Schedule A Itemized Deductions (Charity + Mortgage + SALT capped at $40,400 with phase-down + Medical > 7.5% AGI)
    let salt_capped = usd(input.state_local_tax_paid_cents)
        .max_zero()
        .min(usd(salt_cap_2026_cents(agi.cents)));
    let medical_floor = agi.mul_bps(750);
    let medical_ded = usd(input.medical_expenses_cents)
        .max_zero()
        .sub(medical_floor)
        .max_zero();
    let computed_itemized = usd(input.charity_donations_cents)
        .max_zero()
        .add(usd(input.mortgage_interest_cents).max_zero())
        .add(salt_capped)
        .add(medical_ded);
    let total_itemized = if itemized.cents > computed_itemized.cents {
        itemized
    } else {
        computed_itemized
    };

    // Standard vs Itemized Deduction (auto-picks whichever saves more!)
    let std_ded = standard_deduction_2026(input.filing_status);
    let used_deduction = if total_itemized.cents > std_ded.cents {
        total_itemized
    } else {
        std_ded
    };
    let used_ded_label = if total_itemized.cents > std_ded.cents {
        "Schedule A Itemized deduction (beats 2026 standard deduction)"
    } else {
        "2026 Standard deduction"
    };

    // Form 8995 Qualified Business Income (QBI) Deduction: 20% of min(QBI net, taxable income before QBI & LTCG)
    let qbi_income = biz_net_pos.sub(se_deduction).max_zero();
    let taxable_before_qbi = agi.sub(used_deduction).max_zero();
    let ordinary_cap_for_qbi = taxable_before_qbi.sub(ltcg).max_zero();
    let qbi_deduction = qbi_income.min(ordinary_cap_for_qbi).mul_bps(2_000);

    let taxable_income = taxable_before_qbi.sub(qbi_deduction).max_zero();
    let ordinary_taxable = taxable_income.sub(ltcg).max_zero();
    let ltcg_in_taxable = taxable_income.sub(ordinary_taxable).max_zero();

    let brackets = match input.filing_status {
        UsFilingStatus::Single => US_2026_SINGLE,
        UsFilingStatus::MarriedFilingJointly => US_2026_MFJ,
        UsFilingStatus::HeadOfHousehold => US_2026_HOH,
    };
    let ord_eval = eval_brackets(ordinary_taxable, brackets);
    let (ltcg_tax, ltcg_breakdown) =
        eval_ltcg_stacked(ordinary_taxable, ltcg_in_taxable, input.filing_status);
    let gross_income_tax = ord_eval.tax.add(ltcg_tax);

    // Non-refundable credits: Child Tax Credit ($2,200/child, phaseout $200k/$400k) + Childcare (Form 2441) + Form 1116 FTC
    let ctc_phaseout = Money::from_dollars(
        if input.filing_status == UsFilingStatus::MarriedFilingJointly {
            400_000
        } else {
            200_000
        },
        Currency::USD,
    );
    let raw_ctc = Money::from_dollars(
        (input.qualifying_children as i64) * US_2026_CTC_DOLLARS,
        Currency::USD,
    );
    let ctc_reduction = if agi.cents > ctc_phaseout.cents {
        let over_thousands = ((agi.cents - ctc_phaseout.cents) + 99_999) / 100_000;
        Money::from_dollars(over_thousands * 50, Currency::USD)
    } else {
        Money::zero(Currency::USD)
    };
    let ctc = raw_ctc.sub(ctc_reduction).max_zero();

    let childcare_cap = Money::from_dollars(
        if input.qualifying_children >= 2 {
            6_000
        } else if input.qualifying_children == 1 {
            3_000
        } else {
            0
        },
        Currency::USD,
    );
    let childcare_credit = usd(input.childcare_expenses_cents)
        .max_zero()
        .min(childcare_cap)
        .mul_bps(2_000);

    let total_credits_raw = ctc.add(childcare_credit).add(foreign_tax_paid);
    let applied_credits = total_credits_raw.min(gross_income_tax);
    let ftc = foreign_tax_paid.min(gross_income_tax);
    let net_federal_income_tax = gross_income_tax.sub(applied_credits);

    // All 50 US states + DC + Multi-State (Part-Year / Non-Resident + automatic OSTC)
    let state_out = calculate_us_multistate_2026(
        &input.state_code,
        input.home_state_withheld_cents,
        &input.additional_states,
        input.filing_status,
        agi,
        taxable_income,
    );
    let total_withheld = withheld.add(state_out.total_state_withheld);
    let total_tax = net_federal_income_tax
        .add(se_tax)
        .add(state_out.total_state_tax);
    let refund_or_owing = total_withheld.sub(total_tax);

    let mut lines = Vec::new();
    if wages.cents > 0 || (biz_gross.cents == 0 && biz_exp.cents == 0) {
        lines.push(LineItem {
            id: "1040.line_1a".into(),
            form: "Form 1040".into(),
            line_ref: "Line 1a".into(),
            label: "W-2 Wages, salaries, tips".into(),
            amount: wages,
            formula: "Direct input from Form W-2 Box 1".into(),
            citation: "IRS Form 1040 Instructions, Line 1a".into(),
            inputs: vec![format!("wages_w2 = {wages}")],
        });
    }
    if biz_gross.cents > 0 || biz_exp.cents > 0 {
        lines.push(LineItem {
            id: "sched_c.line_31".into(),
            form: "Schedule C".into(),
            line_ref: "Line 31".into(),
            label: "Net profit (self-employed / sole proprietor)".into(),
            amount: biz_net,
            formula: format!("{biz_gross} gross receipts - {biz_exp} business expenses"),
            citation: "IRS Schedule C (Form 1040), Line 31".into(),
            inputs: {
                let mut v = vec![format!("gross_receipts = {biz_gross}")];
                v.extend(input.expenses.summary_parts(Currency::USD));
                v
            },
        });
        lines.push(LineItem {
            id: "sched_se.line_12".into(),
            form: "Schedule SE".into(),
            line_ref: "Line 12".into(),
            label: "Self-employment tax (Social Security + Medicare)".into(),
            amount: se_tax,
            formula: format!(
                "SE base 92.35% = {se_earnings}; 12.4% SS on {ss_taxable} (2026 cap $184,500 less W-2) = {ss_tax} + 2.9% Medicare = {medicare_tax}"
            ),
            citation: "IRS Schedule SE (2026 SS wage base $184,500)".into(),
            inputs: vec![format!("sched_c.line_31 = {biz_net_pos}"), format!("wages_w2 = {wages}")],
        });
    }
    if student_loan_ded.cents > 0 {
        lines.push(LineItem {
            id: "sched1.line_21".into(),
            form: "Schedule 1".into(),
            line_ref: "Line 21".into(),
            label: "Student loan interest deduction".into(),
            amount: student_loan_ded,
            formula: format!("min(student loan interest, $2,500 cap) = {student_loan_ded}"),
            citation: "IRS Schedule 1 (Form 1040), Line 21".into(),
            inputs: vec![format!("paid = {}", usd(input.student_loan_interest_cents))],
        });
    }
    lines.push(LineItem {
        id: "1040.line_11".into(),
        form: "Form 1040".into(),
        line_ref: "Line 11".into(),
        label: "Adjusted Gross Income (AGI)".into(),
        amount: agi,
        formula: format!("Total income {total_income} - adjustments {adjustments}"),
        citation: "IRS Form 1040, Line 11 & Schedule 1 Part II".into(),
        inputs: vec![
            format!("total_income = {total_income}"),
            format!("retirement = {retirement}"),
            format!("se_deduction = {se_deduction}"),
        ],
    });
    lines.push(LineItem {
        id: "1040.line_12".into(),
        form: "Form 1040".into(),
        line_ref: "Line 12".into(),
        label: format!("Deduction ({})", input.filing_status.label()),
        amount: used_deduction,
        formula: format!("{used_ded_label}: max(std {std_ded}, itemized {total_itemized})"),
        citation: "IRS Rev. Proc. 2026 Standard Deduction / Schedule A".into(),
        inputs: vec![
            format!("std_2026 = {std_ded}"),
            format!("itemized = {total_itemized}"),
        ],
    });
    if qbi_deduction.cents > 0 {
        lines.push(LineItem {
            id: "8995.line_15".into(),
            form: "Form 8995".into(),
            line_ref: "Line 15".into(),
            label: "Qualified Business Income (QBI) 20% deduction".into(),
            amount: qbi_deduction,
            formula: format!(
                "20% * min(QBI {qbi_income}, ordinary taxable before QBI {ordinary_cap_for_qbi})"
            ),
            citation: "IRC Sec. 199A / IRS Form 8995".into(),
            inputs: vec![
                format!("qbi_net = {qbi_income}"),
                format!("taxable_cap = {ordinary_cap_for_qbi}"),
            ],
        });
    }
    lines.push(LineItem {
        id: "1040.line_15".into(),
        form: "Form 1040".into(),
        line_ref: "Line 15".into(),
        label: "Taxable income".into(),
        amount: taxable_income,
        formula: format!("AGI {agi} - deduction {used_deduction} - QBI {qbi_deduction}"),
        citation: "IRS Form 1040, Line 15".into(),
        inputs: vec![
            format!("ordinary_taxable = {ordinary_taxable}"),
            format!("ltcg_taxable = {ltcg_in_taxable}"),
        ],
    });
    lines.push(LineItem {
        id: "1040.line_16".into(),
        form: "Form 1040".into(),
        line_ref: "Line 16".into(),
        label: "Federal income tax (ordinary + preferential LTCG)".into(),
        amount: gross_income_tax,
        formula: format!(
            "Ordinary [{}] + LTCG [{}]",
            ord_eval.breakdown, ltcg_breakdown
        ),
        citation: "IRS 2026 Tax Rate Schedules & Qualified Dividends/Cap Gain Worksheet".into(),
        inputs: vec![
            format!("ordinary_tax = {}", ord_eval.tax),
            format!("ltcg_tax = {ltcg_tax}"),
        ],
    });

    if ctc.cents > 0 {
        lines.push(LineItem {
            id: "8812.ctc".into(),
            form: "Schedule 8812".into(),
            line_ref: "Line 19".into(),
            label: format!(
                "Child Tax Credit ({} qualifying child(ren))",
                input.qualifying_children
            ),
            amount: ctc,
            formula: format!(
                "$2,200 * {} - phaseout {ctc_reduction}",
                input.qualifying_children
            ),
            citation: "IRC Sec. 24 / Schedule 8812".into(),
            inputs: vec![format!("children = {}", input.qualifying_children)],
        });
    }
    if childcare_credit.cents > 0 {
        lines.push(LineItem {
            id: "2441.credit".into(),
            form: "Form 2441".into(),
            line_ref: "Line 11".into(),
            label: "Child & Dependent Care Credit".into(),
            amount: childcare_credit,
            formula: format!("20% * min(childcare paid, cap {childcare_cap})"),
            citation: "IRS Form 2441".into(),
            inputs: vec![format!(
                "childcare_paid = {}",
                usd(input.childcare_expenses_cents)
            )],
        });
    }
    if ftc.cents > 0 {
        lines.push(LineItem {
            id: "1116.line_35".into(),
            form: "Form 1116".into(),
            line_ref: "Line 35".into(),
            label: "Foreign Tax Credit".into(),
            amount: ftc,
            formula: format!(
                "min(foreign tax paid {foreign_tax_paid}, US federal income tax {gross_income_tax})"
            ),
            citation: "IRS Form 1116 Foreign Tax Credit".into(),
            inputs: vec![format!("foreign_tax_paid = {foreign_tax_paid}")],
        });
    }

    lines.extend(state_out.lines);

    lines.push(LineItem {
        id: "1040.line_24".into(),
        form: "Form 1040".into(),
        line_ref: "Line 24".into(),
        label: if state_out.total_state_tax.cents > 0 {
            format!(
                "Total tax (Federal + {} State + SE)",
                state_out.jurisdiction_label
            )
        } else {
            "Total federal tax (income tax - credits + SE tax)".into()
        },
        amount: total_tax,
        formula: format!(
            "{gross_income_tax} - {applied_credits} credits + {se_tax} SE tax + {} state tax",
            state_out.total_state_tax
        ),
        citation: "IRS Form 1040, Line 24 + State Return(s)".into(),
        inputs: vec![
            format!("net_federal = {net_federal_income_tax}"),
            format!("state_tax = {}", state_out.total_state_tax),
            format!("se_tax = {se_tax}"),
        ],
    });
    lines.push(LineItem {
        id: "1040.line_34_37".into(),
        form: "Form 1040".into(),
        line_ref: if refund_or_owing.cents >= 0 {
            "Line 34"
        } else {
            "Line 37"
        }
        .into(),
        label: if refund_or_owing.cents >= 0 {
            "Estimated Combined Refund"
        } else {
            "Estimated Combined Amount You Owe"
        }
        .into(),
        amount: refund_or_owing,
        formula: format!(
            "Total withheld {total_withheld} (fed {withheld} + state {}) - total tax {total_tax}",
            state_out.total_state_withheld
        ),
        citation: "IRS Form 1040, Lines 33-37 + State Withholding".into(),
        inputs: vec![
            format!("total_withheld = {total_withheld}"),
            format!("total_tax = {total_tax}"),
        ],
    });

    let mut notes = state_out.notes;
    notes.extend(ret_summary.warnings);
    if biz_net_pos.cents > 0 {
        notes.push("Schedule C + SE + Form 8995 (20% QBI) included for $0 — no 'Self-Employed' tier upsell.".into());
    }

    let jurisdiction = if state_out.total_state_tax.cents > 0 || !input.additional_states.is_empty()
    {
        format!(
            "US Federal + {} 2026 ({})",
            state_out.jurisdiction_label,
            input.filing_status.label()
        )
    } else {
        format!("US Federal 2026 ({})", input.filing_status.label())
    };

    TaxReturnResult {
        jurisdiction,
        tax_year: 2026,
        currency: Currency::USD,
        gross_income,
        net_business_income: biz_net,
        taxable_income,
        federal_tax: net_federal_income_tax,
        regional_tax: state_out.total_state_tax,
        payroll_se_tax: se_tax,
        credits: applied_credits.add(state_out.total_ostc_credit),
        total_tax,
        tax_withheld: total_withheld,
        refund_or_owing,
        effective_rate_bps: rate_bps(total_tax, total_income),
        marginal_rate_bps: ord_eval.marginal_rate_bps + state_out.combined_marginal_bps,
        lines,
        notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn us_2026_single_w2_only_exact_brackets() {
        // $66,500 W-2 Single -> $16,100 std ded -> $50,400 taxable
        // 10% on $12,400 = $1,240.00 + 12% on $38,000 = $4,560.00 -> $5,800.00 exact!
        let input = UsReturnInput2026 {
            wages_w2_cents: 66_500_00,
            freelance_gross_cents: 0,
            expenses: CreatorExpenses::default(),
            interest_dividends_cents: 0,
            long_term_cap_gains_cents: 0,
            retirement_contrib_cents: 0,
            itemized_deductions_cents: 0,
            foreign_tax_paid_cents: 0,
            federal_withheld_cents: 6_000_00,
            ..Default::default()
        };
        let res = calculate_us_2026(&input);
        assert_eq!(res.taxable_income.cents, 50_400_00);
        assert_eq!(res.total_tax.cents, 5_800_00);
        assert_eq!(res.refund_or_owing.cents, 200_00);
        assert_eq!(res.marginal_rate_bps, 1_200);
    }

    #[test]
    fn us_2026_salt_cap_and_phase_down() {
        assert_eq!(salt_cap_2026_cents(100_000_00), 40_400_00);
        assert_eq!(salt_cap_2026_cents(505_000_00), 40_400_00);
        assert_eq!(salt_cap_2026_cents(525_000_00), 34_400_00);
        assert_eq!(salt_cap_2026_cents(700_000_00), 10_000_00);
        assert_eq!(salt_cap_2026_cents(i64::MAX), 10_000_00);
    }

    #[test]
    fn us_2026_child_tax_credit_is_2200_per_child() {
        let base = UsReturnInput2026 {
            wages_w2_cents: 150_000_00,
            freelance_gross_cents: 0,
            expenses: CreatorExpenses::default(),
            ..Default::default()
        };
        let with_kids = UsReturnInput2026 {
            qualifying_children: 2,
            ..base.clone()
        };
        let res = calculate_us_2026(&with_kids);
        assert_eq!(res.find_line("8812.ctc").unwrap().amount.cents, 4_400_00);
        assert_eq!(
            calculate_us_2026(&base).total_tax.cents - res.total_tax.cents,
            4_400_00
        );
    }

    #[test]
    fn us_2026_creator_se_tax_and_qbi() {
        let res = calculate_us_2026(&UsReturnInput2026::default());
        assert_eq!(res.net_business_income.cents, 70_500_00);
        assert!(res.payroll_se_tax.cents > 0);
        assert!(res.find_line("8995.line_15").unwrap().amount.cents > 0);
    }
}
