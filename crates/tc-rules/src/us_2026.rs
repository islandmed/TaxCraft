use crate::CreatorExpenses;
use crate::retirement_2026::{UsAgeBand, UsRetirementAccount, summarize_us_retirement};
use crate::us_states_2026::{AdditionalStateFiling, StateInput, calculate_us_multistate_2026};
use serde::{Deserialize, Serialize};
use tc_core::{Bracket, Currency, LineItem, Money, TaxReturnResult, eval_brackets, rate_bps};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum UsFilingStatus {
    #[default]
    Single,
    MarriedFilingJointly,
    HeadOfHousehold,
    MarriedFilingSeparately,
    QualifyingSurvivingSpouse,
}

impl UsFilingStatus {
    pub fn label(self) -> &'static str {
        match self {
            UsFilingStatus::Single => "Single",
            UsFilingStatus::MarriedFilingJointly => "Married Filing Jointly",
            UsFilingStatus::HeadOfHousehold => "Head of Household",
            UsFilingStatus::MarriedFilingSeparately => "Married Filing Separately",
            UsFilingStatus::QualifyingSurvivingSpouse => "Qualifying Surviving Spouse",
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
    pub qualified_dividends_cents: i64,
    pub capital_loss_cents: i64,
    pub pension_cents: i64,
    pub social_security_cents: i64,
    pub other_income_cents: i64,
    pub tips_cents: i64,
    pub overtime_premium_cents: i64,
    pub car_loan_interest_cents: i64,
    pub se_health_insurance_cents: i64,
    pub college_first_four_years_cents: i64,
    pub college_other_cents: i64,
    pub medicare_withheld_cents: i64,
    pub other_dependents: u8,
    pub age_65: bool,
    pub spouse_65: bool,
    pub blind: bool,
    pub spouse_blind: bool,
    pub claimed_as_dependent: bool,
    pub under_25: bool,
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
            qualified_dividends_cents: 0,
            capital_loss_cents: 0,
            pension_cents: 0,
            social_security_cents: 0,
            other_income_cents: 0,
            tips_cents: 0,
            overtime_premium_cents: 0,
            car_loan_interest_cents: 0,
            se_health_insurance_cents: 0,
            college_first_four_years_cents: 0,
            college_other_cents: 0,
            medicare_withheld_cents: 0,
            other_dependents: 0,
            age_65: false,
            spouse_65: false,
            blind: false,
            spouse_blind: false,
            claimed_as_dependent: false,
            under_25: false,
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

const US_2026_MFS: &[Bracket] = &[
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
        up_to_dollars: Some(384_350),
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
pub(crate) const US_2026_SS_WAGE_BASE_DOLLARS: i64 = 184_500;

/// 2026 Child Tax Credit per qualifying child (Rev. Proc. 2025-32 sec. 4.05).
const US_2026_CTC_DOLLARS: i64 = 2_200;

/// 2026 state and local tax cap, IRC sec. 164(b)(6)-(7): $40,400, reduced by 30% of
/// modified AGI over $505,000, never below $10,000. Half of each when filing separately.
pub(crate) fn salt_cap_2026_cents(agi_cents: i64, separate: bool) -> i64 {
    let half = if separate { 2 } else { 1 };
    let over = (agi_cents - 505_000_00 / half).max(0);
    (40_400_00 / half - over / 10 * 3 - over % 10 * 3 / 10).max(10_000_00 / half)
}

fn brackets_for(status: UsFilingStatus) -> &'static [Bracket] {
    match status {
        UsFilingStatus::Single => US_2026_SINGLE,
        UsFilingStatus::MarriedFilingJointly | UsFilingStatus::QualifyingSurvivingSpouse => {
            US_2026_MFJ
        }
        UsFilingStatus::HeadOfHousehold => US_2026_HOH,
        UsFilingStatus::MarriedFilingSeparately => US_2026_MFS,
    }
}

fn eval_ltcg_stacked(
    ordinary_taxable: Money,
    ltcg: Money,
    (zero_cap_d, fifteen_cap_d): (i64, i64),
) -> (Money, String) {
    let ltcg = ltcg.max_zero();
    if ltcg.cents == 0 {
        return (
            Money::zero(Currency::USD),
            "No long-term capital gains".into(),
        );
    }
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

/// Federal amounts that change with filing status, all in dollars.
struct Limits {
    std_ded: i64,
    aged_blind_each: i64,
    ltcg: (i64, i64),
    child_phaseout: i64,
    tips_overtime_phaseout: i64,
    car_phaseout: i64,
    student_loan: Option<(i64, i64)>,
    ira_covered: (i64, i64),
    qbi: (i64, i64),
    niit: i64,
    medicare: i64,
    itemized_limit: i64,
    amt_exemption: i64,
    amt_phaseout: i64,
    amt_28: i64,
    education: Option<(i64, i64)>,
}

/// Rev. Proc. 2025-32, Notice 2025-67 and the 2026 forms named on each output line.
fn limits(status: UsFilingStatus) -> Limits {
    use UsFilingStatus::*;
    let single = Limits {
        std_ded: 16_100,
        aged_blind_each: 2_050,
        ltcg: (49_450, 545_500),
        child_phaseout: 200_000,
        tips_overtime_phaseout: 150_000,
        car_phaseout: 100_000,
        student_loan: Some((85_000, 100_000)),
        ira_covered: (81_000, 91_000),
        qbi: (201_750, 276_750),
        niit: 200_000,
        medicare: 200_000,
        itemized_limit: 640_600,
        amt_exemption: 90_100,
        amt_phaseout: 500_000,
        amt_28: 244_500,
        education: Some((80_000, 90_000)),
    };
    match status {
        Single => single,
        HeadOfHousehold => Limits {
            std_ded: 24_150,
            ltcg: (66_200, 579_600),
            ..single
        },
        MarriedFilingJointly => Limits {
            std_ded: 32_200,
            aged_blind_each: 1_650,
            ltcg: (98_900, 613_700),
            child_phaseout: 400_000,
            tips_overtime_phaseout: 300_000,
            car_phaseout: 200_000,
            student_loan: Some((175_000, 205_000)),
            ira_covered: (129_000, 149_000),
            qbi: (403_500, 553_500),
            niit: 250_000,
            medicare: 250_000,
            itemized_limit: 768_700,
            amt_exemption: 140_200,
            amt_phaseout: 1_000_000,
            education: Some((160_000, 180_000)),
            ..single
        },
        QualifyingSurvivingSpouse => Limits {
            std_ded: 32_200,
            aged_blind_each: 1_650,
            ltcg: (98_900, 613_700),
            ira_covered: (129_000, 149_000),
            niit: 250_000,
            itemized_limit: 768_700,
            amt_exemption: 140_200,
            amt_phaseout: 1_000_000,
            ..single
        },
        MarriedFilingSeparately => Limits {
            aged_blind_each: 1_650,
            ltcg: (49_450, 306_850),
            student_loan: None,
            ira_covered: (0, 10_000),
            qbi: (201_775, 276_775),
            niit: 125_000,
            medicare: 125_000,
            itemized_limit: 384_350,
            amt_exemption: 70_100,
            amt_28: 122_250,
            education: None,
            ..single
        },
    }
}

/// Rate for the childcare credit: 2026 Form 2441 instructions, line 8 table.
fn childcare_rate_bps(agi_cents: i64, joint: bool) -> i64 {
    let steps = |over: i64, width: i64| (over.max(0) + width - 1) / width;
    let rate = (50 - steps(agi_cents - 15_000_00, 2_000_00)).max(35);
    let (from, width) = if joint {
        (150_000_00, 4_000_00)
    } else {
        (75_000_00, 2_000_00)
    };
    (rate - steps(agi_cents - from, width)).max(20) * 100
}

/// Earned Income Credit, Rev. Proc. 2025-32 sec. 4.06. The IRS table gives one amount per
/// $50 of income, figured at the middle of each step and rounded to the dollar.
fn earned_income_credit_cents(children: u8, joint: bool, earned: i64, agi: i64) -> i64 {
    // (earned income amount, maximum credit, phaseout start, joint phaseout start, phaseout rate)
    let (full_at, max, start, joint_start, out_bps) = match children {
        0 => (8_680_00, 664_00, 10_860_00, 18_140_00, 765),
        1 => (13_020_00, 4_427_00, 23_890_00, 31_160_00, 1_598),
        2 => (18_290_00, 7_316_00, 23_890_00, 31_160_00, 2_106),
        _ => (18_290_00, 8_231_00, 23_890_00, 31_160_00, 2_106),
    };
    let start = if joint { joint_start } else { start };
    let lookup = |income: i64| -> i64 {
        if income <= 0 {
            return 0;
        }
        let mid = income / 50_00 * 50_00 + 25_00;
        let up = if mid >= full_at {
            max
        } else {
            max * mid / full_at
        };
        let down = (mid - start).max(0) * out_bps / 10_000;
        ((up.min(max - down)).max(0) + 50) / 100 * 100
    };
    let by_earned = lookup(earned);
    if agi >= start {
        by_earned.min(lookup(agi))
    } else {
        by_earned
    }
}

/// Taxable Social Security: worksheet for Form 1040 lines 6a and 6b.
fn taxable_social_security(benefits: i64, other_income: i64, status: UsFilingStatus) -> i64 {
    let combined = (benefits / 2 + other_income).max(0);
    let most = benefits * 85 / 100;
    if status == UsFilingStatus::MarriedFilingSeparately {
        return (combined * 85 / 100).min(most);
    }
    let (base, band) = if status == UsFilingStatus::MarriedFilingJointly {
        (32_000_00, 12_000_00)
    } else {
        (25_000_00, 9_000_00)
    };
    let over = (combined - base).max(0);
    let half = (over.min(band) / 2).min(benefits / 2);
    (half + (over - band).max(0) * 85 / 100).min(most)
}

/// A deduction that shrinks to nothing between two incomes.
fn phased(amount: i64, income: i64, (from, to): (i64, i64)) -> i64 {
    let left = (to * 100 - income).clamp(0, (to - from) * 100);
    Money::from_cents(amount, Currency::USD)
        .mul_ratio(left, (to - from) * 100)
        .cents
}

pub fn calculate_us_2026(input: &UsReturnInput2026) -> TaxReturnResult {
    use UsFilingStatus::*;
    let usd = |c: i64| Money::from_cents(c, Currency::USD);
    let pos = |c: i64| usd(c).max_zero();
    let status = input.filing_status;
    let lim = limits(status);
    let joint = status == MarriedFilingJointly;
    let separate = status == MarriedFilingSeparately;
    let dependent = input.claimed_as_dependent;

    // Income
    let wages = pos(input.wages_w2_cents);
    let biz_gross = pos(input.freelance_gross_cents);
    let biz_exp = input.expenses.total(Currency::USD).max_zero();
    let biz_net = biz_gross.sub(biz_exp);
    let biz_net_pos = biz_net.max_zero();
    let interest_div = pos(input.interest_dividends_cents);
    let qualified_div = pos(input.qualified_dividends_cents).min(interest_div);
    let ltcg = pos(input.long_term_cap_gains_cents);
    let loss_limit = if separate { 1_500_00 } else { 3_000_00 };
    let capital_loss = pos(input.capital_loss_cents)
        .min(usd(loss_limit))
        .min(if ltcg.cents > 0 {
            usd(0)
        } else {
            usd(i64::MAX)
        });
    let pension = pos(input.pension_cents);
    let other_income = pos(input.other_income_cents);
    let social_security = pos(input.social_security_cents);
    let withheld = pos(input.federal_withheld_cents);
    let foreign_tax_paid = pos(input.foreign_tax_paid_cents);
    let ret = summarize_us_retirement(
        &input.retirement_accounts,
        input.retirement_contrib_cents,
        input.age_band,
        joint,
    );

    // Schedule SE. Workplace 401(k) money is left out of W-2 box 1 but still counts for
    // Social Security and Medicare (boxes 3 and 5).
    let medicare_wages = wages.add(ret.workplace_401k_total);
    let se_earnings = {
        let e = biz_net_pos.mul_bps(9_235);
        if e.cents >= 400_00 { e } else { usd(0) }
    };
    let ss_taxable = se_earnings.min(
        usd(US_2026_SS_WAGE_BASE_DOLLARS * 100)
            .sub(medicare_wages)
            .max_zero(),
    );
    let ss_tax = ss_taxable.mul_bps(1_240);
    let medicare_tax = se_earnings.mul_bps(290);
    let se_tax = ss_tax.add(medicare_tax);
    let se_deduction = se_tax.mul_ratio(1, 2);

    // Self-employed retirement and health insurance can't be more than the business earned
    let biz_left = biz_net_pos.sub(se_deduction).max_zero();
    let solo_limit = if input.retirement_accounts.is_empty() {
        usd(i64::MAX)
    } else {
        let deferral = ret
            .workplace_401k_limit
            .sub(ret.workplace_401k_total)
            .max_zero();
        let catch_up = usd(input.age_band.limit_401k_cents() - 24_500_00);
        biz_left
            .mul_bps(2_000)
            .add(deferral)
            .min(usd(72_000_00).add(catch_up))
            .min(biz_left)
    };
    let solo_ret = ret.solo_401k_deductible.min(solo_limit);
    let se_health = pos(input.se_health_insurance_cents).min(biz_left.sub(solo_ret).max_zero());

    // Adjustments. The IRA and Social Security amounts depend on each other, so follow the
    // IRS order: taxable benefits without the IRA, then the IRA limit, then benefits again.
    let before_ss = wages
        .add(biz_net)
        .add(interest_div)
        .add(ltcg)
        .add(pension)
        .add(other_income)
        .sub(capital_loss);
    let fixed_adjustments = se_deduction
        .add(solo_ret)
        .add(se_health)
        .add(ret.hsa_deductible);
    let ss_for = |ira: Money| {
        usd(taxable_social_security(
            social_security.cents,
            before_ss.sub(fixed_adjustments).sub(ira).cents,
            status,
        ))
    };
    let ira_magi = before_ss.add(ss_for(usd(0))).sub(fixed_adjustments);
    let ira_ded = if ret.workplace_401k_total.cents > 0 {
        let limit = phased(ret.ira_limit.cents, ira_magi.cents, lim.ira_covered);
        // Rounded up to the next $10, and never under $200 until it reaches zero
        let limit = if limit > 0 {
            ((limit + 9_99) / 10_00 * 10_00).max(200_00)
        } else {
            0
        };
        ret.trad_ira_deductible.min(usd(limit))
    } else {
        ret.trad_ira_deductible
    };
    let taxable_ss = ss_for(ira_ded);
    let gross_income = wages
        .add(biz_gross)
        .add(interest_div)
        .add(ltcg)
        .add(pension)
        .add(other_income)
        .add(social_security);
    let total_income = before_ss.add(taxable_ss);
    let before_loan = total_income.sub(fixed_adjustments).sub(ira_ded);
    let student_loan_ded = match lim.student_loan {
        Some(range) if !dependent => usd(phased(
            pos(input.student_loan_interest_cents)
                .min(usd(2_500_00))
                .cents,
            before_loan.cents,
            range,
        )),
        _ => usd(0),
    };
    let adjustments = fixed_adjustments.add(ira_ded).add(student_loan_ded);
    let agi_signed = total_income.sub(adjustments);
    let agi = agi_signed.max_zero();
    let earned = wages.add(biz_net).sub(se_deduction).max_zero();

    // Schedule A
    let salt =
        pos(input.state_local_tax_paid_cents).min(usd(salt_cap_2026_cents(agi.cents, separate)));
    let medical_ded = pos(input.medical_expenses_cents)
        .sub(agi.mul_bps(750))
        .max_zero();
    let charity = pos(input.charity_donations_cents);
    let charity_floor = agi.mul_bps(50);
    let charity_ded = charity
        .min(agi.mul_bps(6_000))
        .sub(charity_floor)
        .max_zero();
    let computed_itemized = charity_ded
        .add(pos(input.mortgage_interest_cents))
        .add(salt)
        .add(medical_ded);
    let entered_itemized = pos(input.itemized_deductions_cents);
    let (itemized, itemized_salt) = if entered_itemized.cents > computed_itemized.cents {
        (entered_itemized, usd(0))
    } else {
        (computed_itemized, salt)
    };

    // Standard deduction, with the extra for age and blindness
    let extras = [
        input.age_65,
        input.blind,
        joint && input.spouse_65,
        joint && input.spouse_blind,
    ]
    .iter()
    .filter(|b| **b)
    .count() as i64;
    let basic = usd(lim.std_ded * 100);
    let basic = if dependent {
        earned.add(usd(450_00)).cents.max(1_350_00).min(basic.cents)
    } else {
        basic.cents
    };
    let std_ded = usd(basic + extras * lim.aged_blind_each * 100);
    let charity_no_itemize = charity.min(usd(if joint { 2_000_00 } else { 1_000_00 }));

    // Schedule 1-A: tips, overtime, car loan interest and the senior deduction
    let thousands_over = |limit: i64, round_up: bool| {
        let over = (agi.cents - limit * 100).max(0);
        if round_up {
            (over + 999_99) / 1_000_00
        } else {
            over / 1_000_00
        }
    };
    let shrink = thousands_over(lim.tips_overtime_phaseout, false) * 100_00;
    let tips = if separate {
        usd(0)
    } else {
        pos(input.tips_cents.min(25_000_00) - shrink)
    };
    let overtime_cap = if joint { 25_000_00 } else { 12_500_00 };
    let overtime = if separate {
        usd(0)
    } else {
        pos(input.overtime_premium_cents.min(overtime_cap) - shrink)
    };
    let car_loan = pos(input.car_loan_interest_cents.min(10_000_00)
        - thousands_over(lim.car_phaseout, true) * 200_00);
    let senior_each = pos(6_000_00
        - pos(agi.cents - if joint { 150_000_00 } else { 75_000_00 })
            .mul_bps(600)
            .cents);
    let senior = if separate {
        usd(0)
    } else {
        usd(senior_each.cents * (input.age_65 as i64 + (joint && input.spouse_65) as i64))
    };
    let schedule_1a = tips.add(overtime).add(car_loan).add(senior);

    // Pick the better of itemizing and the standard deduction. The business deduction is
    // figured before the high-income limit on itemized deductions.
    let std_total = std_ded.add(charity_no_itemize);
    let preferential = ltcg.add(qualified_div);
    let qbi_income = biz_net_pos
        .sub(se_deduction)
        .sub(solo_ret)
        .sub(se_health)
        .max_zero();
    let qbi_for = |deduction: Money| -> Money {
        let before = agi.sub(deduction).sub(schedule_1a).max_zero();
        let by_income = qbi_income.mul_bps(2_000);
        // Above the threshold the deduction is tied to wages paid to employees; with none it
        // shrinks to zero across the phase-in range.
        let by_income = usd(phased(by_income.cents, before.cents, lim.qbi));
        let cap = before.sub(preferential).max_zero().mul_bps(2_000);
        let least = if qbi_income.cents >= 1_000_00 {
            usd(400_00)
        } else {
            usd(0)
        };
        usd(by_income.min(cap).cents.max(least.cents)).min(before)
    };
    let itemized_qbi = qbi_for(itemized);
    let over_limit = agi
        .sub(schedule_1a)
        .sub(itemized_qbi)
        .sub(usd(lim.itemized_limit * 100))
        .max_zero();
    let itemized_after_limit = itemized.sub(itemized.min(over_limit).mul_bps(540));
    let itemizing = itemized_after_limit.cents > std_total.cents;
    let (used_deduction, qbi_deduction) = if itemizing {
        (itemized_after_limit, itemized_qbi)
    } else {
        (std_total, qbi_for(std_total))
    };
    let taxable_income = agi
        .sub(used_deduction)
        .sub(schedule_1a)
        .sub(qbi_deduction)
        .max_zero();

    // Regular tax
    let ordinary_taxable = taxable_income.sub(preferential).max_zero();
    let gains_taxable = taxable_income.sub(ordinary_taxable);
    let ord_eval = eval_brackets(ordinary_taxable, brackets_for(status));
    let (gains_tax, gains_breakdown) = eval_ltcg_stacked(ordinary_taxable, gains_taxable, lim.ltcg);
    let regular_tax = ord_eval.tax.add(gains_tax);

    // Form 6251: alternative minimum tax
    let ftc = foreign_tax_paid.min(regular_tax);
    let amt_income = agi_signed
        .sub(used_deduction)
        .sub(schedule_1a.sub(senior))
        .sub(qbi_deduction)
        .add(if itemizing { itemized_salt } else { std_ded });
    let amt_exemption =
        pos(lim.amt_exemption * 100 - pos(amt_income.cents - lim.amt_phaseout * 100).cents / 2);
    let amt_base = amt_income.sub(amt_exemption).max_zero();
    let amt_rate = |m: Money| {
        let edge = lim.amt_28 * 100;
        usd(m.cents.min(edge))
            .mul_bps(2_600)
            .add(pos(m.cents - edge).mul_bps(2_800))
    };
    let amt_gains = gains_taxable.min(amt_base);
    let amt_before_credit = {
        let zero_left = pos(lim.ltcg.0 * 100 - ordinary_taxable.cents);
        let at_zero = zero_left.min(amt_gains);
        let rest = amt_gains.sub(at_zero);
        let fifteen_left =
            pos(lim.ltcg.1 * 100 - zero_left.cents - ordinary_taxable.cents).min(rest);
        amt_rate(amt_base.sub(amt_gains))
            .add(fifteen_left.mul_bps(1_500))
            .add(rest.sub(fifteen_left).mul_bps(2_000))
            .min(amt_rate(amt_base))
    };
    let amt = amt_before_credit.sub(regular_tax).max_zero();
    let tax_before_credits = regular_tax.add(amt);

    // Nonrefundable credits, in the order the credit limit worksheets use them
    let children = if dependent {
        0
    } else {
        input.qualifying_children as i64
    };
    let mut room = tax_before_credits.sub(ftc);
    let mut take = |credit: Money| {
        let used = credit.min(room);
        room = room.sub(used);
        used
    };
    let care_people = children
        + if dependent {
            0
        } else {
            input.other_dependents as i64
        };
    let childcare_cap = usd(match care_people {
        0 => 0,
        1 => 3_000_00,
        _ => 6_000_00,
    });
    let childcare_rate = childcare_rate_bps(agi.cents, joint);
    let childcare_base = pos(input.childcare_expenses_cents)
        .min(childcare_cap)
        .min(earned);
    let childcare_credit = if separate {
        usd(0)
    } else {
        take(childcare_base.mul_bps(childcare_rate))
    };
    let education = |amount: i64| match lim.education {
        Some(range) if !dependent => usd(phased(amount, agi.cents, range)),
        _ => usd(0),
    };
    let first = pos(input.college_first_four_years_cents).cents;
    let aotc = education(first.min(2_000_00) + (first - 2_000_00).clamp(0, 2_000_00) / 4);
    let aotc_refundable = aotc.mul_bps(4_000);
    let llc = education(pos(input.college_other_cents).cents.min(10_000_00) / 5);
    let education_credit = take(aotc.sub(aotc_refundable).add(llc));

    // Schedule 8812
    let family_credit_full = usd(children * US_2026_CTC_DOLLARS * 100
        + if dependent {
            0
        } else {
            input.other_dependents as i64 * 500_00
        });
    let ctc_reduction = usd(thousands_over(lim.child_phaseout, true) * 50_00);
    let family_credit = family_credit_full.sub(ctc_reduction).max_zero();
    let family_credit_used = take(family_credit);

    // Refundable credits
    let nii = interest_div.add(ltcg).sub(capital_loss).max_zero();
    let eitc_allowed = !separate
        && !dependent
        && input.interest_dividends_cents.max(0) + ltcg.cents <= 12_200_00
        && (children > 0
            || !(input.under_25 || input.age_65 && !joint || input.age_65 && input.spouse_65));
    let eitc = if eitc_allowed {
        usd(earned_income_credit_cents(
            children.min(3) as u8,
            joint,
            earned.cents,
            agi.cents,
        ))
    } else {
        usd(0)
    };

    // Forms 8959 and 8960
    let medicare_line = usd(lim.medicare * 100);
    let extra_medicare_wages = medicare_wages.sub(medicare_line).max_zero();
    let extra_medicare = extra_medicare_wages
        .add(
            se_earnings
                .sub(medicare_line.sub(medicare_wages).max_zero())
                .max_zero(),
        )
        .mul_bps(90);
    let extra_medicare_withheld = if input.medicare_withheld_cents > 0 {
        pos(input.medicare_withheld_cents - medicare_wages.mul_bps(145).cents)
    } else {
        usd(0)
    };
    let niit_base = nii.min(pos(agi.cents - lim.niit * 100));
    let niit = niit_base.mul_bps(380);

    let actc = {
        let unused = family_credit.sub(family_credit_used);
        let most = unused.min(usd(children * 1_700_00));
        let by_earned = earned.sub(usd(2_500_00)).max_zero().mul_bps(1_500);
        let by_payroll = if children >= 3 {
            medicare_wages
                .min(usd(US_2026_SS_WAGE_BASE_DOLLARS * 100))
                .mul_bps(620)
                .add(medicare_wages.mul_bps(145))
                .add(se_deduction)
                .sub(eitc)
                .max_zero()
        } else {
            usd(0)
        };
        most.min(usd(by_earned.cents.max(by_payroll.cents)))
    };

    let nonrefundable = ftc
        .add(childcare_credit)
        .add(education_credit)
        .add(family_credit_used);
    let refundable = eitc.add(actc).add(aotc_refundable);
    let income_tax_after_credits = tax_before_credits.sub(nonrefundable).max_zero();
    let other_taxes = extra_medicare.add(niit);
    let federal_total = income_tax_after_credits.add(se_tax).add(other_taxes);
    let federal_payments = withheld.add(extra_medicare_withheld);
    let federal_balance = federal_payments.add(refundable).sub(federal_total);

    let state_out = calculate_us_multistate_2026(
        &input.state_code,
        input.home_state_withheld_cents,
        &input.additional_states,
        &StateInput {
            status,
            agi: agi.cents,
            federal_taxable: taxable_income.cents,
            total_income: before_ss.cents,
            taxable_social_security: taxable_ss.cents,
            pension: pension.cents,
            wages: wages.cents,
            business_profit: biz_net_pos.cents,
            long_term_gains: ltcg.sub(capital_loss).max_zero().cents,
            federal_income_tax: income_tax_after_credits.sub(refundable).cents,
            federal_deduction: used_deduction.cents,
            overtime_deduction: overtime.cents,
            tips_deduction: tips.cents,
            schedule_1a: schedule_1a.cents,
            itemized_without_salt: itemized.sub(itemized_salt).cents,
            itemized_on_federal: itemizing,
            children,
            other_dependents: care_people - children,
            age_65: input.age_65,
            spouse_65: input.spouse_65,
            blind: input.blind,
            spouse_blind: input.spouse_blind,
            claimed_as_dependent: dependent,
        },
    );
    let total_withheld = federal_payments.add(state_out.total_state_withheld);
    let federal_tax = income_tax_after_credits.add(other_taxes).sub(refundable);
    let total_tax = federal_tax.add(se_tax).add(state_out.total_state_tax);
    let refund_or_owing = total_withheld.sub(total_tax);

    let mut lines: Vec<LineItem> = Vec::new();
    let mut add = |id: &str,
                   form: &str,
                   line: &str,
                   label: String,
                   amount: Money,
                   formula: String,
                   citation: &str,
                   inputs: Vec<String>| {
        lines.push(LineItem {
            id: id.into(),
            form: form.into(),
            line_ref: line.into(),
            label,
            amount,
            formula,
            citation: citation.into(),
            inputs,
        });
    };
    if wages.cents > 0 || (biz_gross.cents == 0 && biz_exp.cents == 0) {
        add(
            "1040.line_1a",
            "Form 1040",
            "Line 1a",
            "W-2 Wages, salaries, tips".into(),
            wages,
            "Form W-2 box 1".into(),
            "Form 1040 instructions, line 1a",
            vec![format!("wages_w2 = {wages}")],
        );
    }
    if interest_div.cents > 0 {
        add(
            "1040.line_2b_3b",
            "Form 1040",
            "Lines 2b, 3b",
            "Interest and ordinary dividends".into(),
            interest_div,
            format!(
                "Of this, {qualified_div} is qualified dividends taxed at the lower rates (line 3a)"
            ),
            "Form 1040, lines 2b, 3a and 3b",
            vec![format!("qualified_dividends = {qualified_div}")],
        );
    }
    if pension.cents > 0 {
        add(
            "1040.line_4b_5b",
            "Form 1040",
            "Lines 4b, 5b",
            "Taxable pensions and IRA withdrawals".into(),
            pension,
            "Form 1099-R box 2a".into(),
            "Form 1040, lines 4b and 5b",
            vec![],
        );
    }
    if social_security.cents > 0 {
        add(
            "1040.line_6b",
            "Form 1040",
            "Line 6b",
            "Taxable Social Security".into(),
            taxable_ss,
            format!("Taxable part of {social_security} in benefits (line 6a)"),
            "Form 1040 instructions, Social Security Benefits Worksheet",
            vec![format!("benefits = {social_security}")],
        );
    }
    if ltcg.cents > 0 || capital_loss.cents > 0 {
        add(
            "1040.line_7a",
            "Form 1040",
            "Line 7a",
            "Capital gain or loss".into(),
            ltcg.sub(capital_loss),
            if capital_loss.cents > 0 {
                format!("Losses you can use this year, up to {}", usd(loss_limit))
            } else {
                "Net long-term gain from Schedule D".into()
            },
            "Schedule D (Form 1040)",
            vec![],
        );
    }
    if other_income.cents > 0 {
        add(
            "1040.line_8",
            "Form 1040",
            "Line 8",
            "Unemployment and other income".into(),
            other_income,
            "Schedule 1, Part I".into(),
            "Schedule 1 (Form 1040), line 10",
            vec![],
        );
    }
    if biz_gross.cents > 0 || biz_exp.cents > 0 {
        let mut parts = vec![format!("gross_receipts = {biz_gross}")];
        parts.extend(input.expenses.summary_parts(Currency::USD));
        add(
            "sched_c.line_31",
            "Schedule C",
            "Line 31",
            "Net profit (self-employed / sole proprietor)".into(),
            biz_net,
            format!("{biz_gross} gross receipts - {biz_exp} business expenses"),
            "Schedule C (Form 1040), line 31",
            parts,
        );
        add(
            "sched_se.line_12",
            "Schedule SE",
            "Line 12",
            "Self-employment tax (Social Security + Medicare)".into(),
            se_tax,
            format!(
                "92.35% of profit = {se_earnings}; 12.4% Social Security on {ss_taxable} = {ss_tax} + 2.9% Medicare = {medicare_tax}"
            ),
            "Schedule SE (Social Security limit $184,500)",
            vec![
                format!("sched_c.line_31 = {biz_net_pos}"),
                format!("wages = {medicare_wages}"),
            ],
        );
    }
    if student_loan_ded.cents > 0 {
        add(
            "sched1.line_21",
            "Schedule 1",
            "Line 21",
            "Student loan interest deduction".into(),
            student_loan_ded,
            "Interest paid, up to $2,500, less at higher incomes".into(),
            "Schedule 1 (Form 1040), line 21; Rev. Proc. 2025-32 sec. 4.29",
            vec![format!("paid = {}", usd(input.student_loan_interest_cents))],
        );
    }
    add(
        "1040.line_11",
        "Form 1040",
        "Line 11a",
        "Adjusted Gross Income (AGI)".into(),
        agi,
        format!("Total income {total_income} - adjustments {adjustments}"),
        "Form 1040, line 11a and Schedule 1 Part II",
        vec![
            format!("total_income = {total_income}"),
            format!(
                "retirement = {}",
                solo_ret.add(ira_ded).add(ret.hsa_deductible)
            ),
            format!("health_insurance = {se_health}"),
            format!("se_deduction = {se_deduction}"),
        ],
    );
    add(
        "1040.line_12",
        "Form 1040",
        "Line 12e",
        format!(
            "{} deduction ({})",
            if itemizing { "Itemized" } else { "Standard" },
            status.label()
        ),
        if itemizing { used_deduction } else { std_ded },
        format!("Better of standard {std_total} and itemized {itemized_after_limit}"),
        "Rev. Proc. 2025-32 sec. 4.14 / Schedule A",
        vec![
            format!("standard = {std_ded}"),
            format!("itemized = {itemized_after_limit}"),
        ],
    );
    if !itemizing && charity_no_itemize.cents > 0 {
        add(
            "1040.line_12f",
            "Form 1040",
            "Line 12f",
            "Cash donations without itemizing".into(),
            charity_no_itemize,
            format!(
                "Cash donations, up to {}",
                usd(if joint { 2_000_00 } else { 1_000_00 })
            ),
            "Form 1040 instructions, line 12f",
            vec![],
        );
    }
    if schedule_1a.cents > 0 {
        add(
            "sched1a.line_44",
            "Schedule 1-A",
            "Line 44",
            "Tips, overtime, car loan and senior deductions".into(),
            schedule_1a,
            format!(
                "Tips {tips} + overtime {overtime} + car loan interest {car_loan} + 65 or older {senior}"
            ),
            "Schedule 1-A (Form 1040), line 44",
            vec![],
        );
    }
    if qbi_deduction.cents > 0 {
        add(
            "8995.line_15",
            "Form 8995",
            "Line 17",
            "Qualified Business Income (QBI) deduction".into(),
            qbi_deduction,
            format!("20% of {qbi_income}, limited by taxable income; at least $400"),
            "Form 8995 and IRC sec. 199A",
            vec![format!("qbi_net = {qbi_income}")],
        );
    }
    add(
        "1040.line_15",
        "Form 1040",
        "Line 15",
        "Taxable income".into(),
        taxable_income,
        format!(
            "AGI {agi} - deductions {used_deduction} - Schedule 1-A {schedule_1a} - QBI {qbi_deduction}"
        ),
        "Form 1040, line 15",
        vec![
            format!("ordinary_taxable = {ordinary_taxable}"),
            format!("gains_and_qualified_dividends = {gains_taxable}"),
        ],
    );
    add(
        "1040.line_16",
        "Form 1040",
        "Line 16",
        "Federal income tax".into(),
        regular_tax,
        format!(
            "Ordinary [{}] + gains [{}]",
            ord_eval.breakdown, gains_breakdown
        ),
        "Rev. Proc. 2025-32 tables 1-4 and sec. 4.03",
        vec![
            format!("ordinary_tax = {}", ord_eval.tax),
            format!("gains_tax = {gains_tax}"),
        ],
    );
    if amt.cents > 0 {
        add(
            "6251.line_11",
            "Form 6251",
            "Line 11",
            "Alternative Minimum Tax".into(),
            amt,
            format!("Minimum tax {amt_before_credit} - regular tax {regular_tax}"),
            "Form 6251",
            vec![
                format!("amt_income = {amt_income}"),
                format!("exemption = {amt_exemption}"),
            ],
        );
    }
    if ftc.cents > 0 {
        add(
            "1116.line_35",
            "Form 1116",
            "Line 35",
            "Foreign Tax Credit".into(),
            ftc,
            format!("Smaller of foreign tax {foreign_tax_paid} and US tax {regular_tax}"),
            "Form 1116",
            vec![format!("foreign_tax_paid = {foreign_tax_paid}")],
        );
    }
    if childcare_credit.cents > 0 {
        add(
            "2441.credit",
            "Form 2441",
            "Line 11",
            "Child & Dependent Care Credit".into(),
            childcare_credit,
            format!(
                "{}% of {childcare_base}, up to the tax you owe",
                childcare_rate / 100
            ),
            "Form 2441 and its 2026 line 8 table",
            vec![format!(
                "childcare_paid = {}",
                usd(input.childcare_expenses_cents)
            )],
        );
    }
    if education_credit.cents > 0 {
        add(
            "8863.line_19",
            "Form 8863",
            "Line 19",
            "Education credits".into(),
            education_credit,
            format!(
                "American Opportunity {aotc} (40% of it is paid out separately) + Lifetime Learning {llc}, up to the tax you owe"
            ),
            "Form 8863",
            vec![],
        );
    }
    if family_credit_used.cents > 0 {
        add(
            "8812.ctc",
            "Schedule 8812",
            "Line 14",
            format!(
                "Child and dependent credit ({children} children, {} others)",
                input.other_dependents
            ),
            family_credit_used,
            format!(
                "$2,200 per child + $500 per other dependent - phaseout {ctc_reduction}, up to the tax you owe"
            ),
            "Schedule 8812 (Form 1040)",
            vec![format!("children = {children}")],
        );
    }
    if extra_medicare.cents > 0 {
        add(
            "8959.line_18",
            "Form 8959",
            "Lines 7, 13",
            "Additional Medicare Tax".into(),
            extra_medicare,
            format!("0.9% of earnings over {medicare_line}"),
            "Form 8959",
            vec![format!("medicare_wages = {medicare_wages}")],
        );
    }
    if niit.cents > 0 {
        add(
            "8960.line_17",
            "Form 8960",
            "Line 17",
            "Net Investment Income Tax".into(),
            niit,
            format!("3.8% of {niit_base}"),
            "Form 8960",
            vec![format!("investment_income = {nii}")],
        );
    }
    add(
        "1040.line_24",
        "Form 1040",
        "Line 24a",
        "Total federal tax".into(),
        federal_total,
        format!(
            "{tax_before_credits} - {nonrefundable} credits + {se_tax} self-employment + {other_taxes} other taxes"
        ),
        "Form 1040, line 24a",
        vec![],
    );
    add(
        "1040.line_25d",
        "Form 1040",
        "Lines 25d, 26",
        "Federal tax already paid".into(),
        federal_payments,
        format!(
            "Withheld and estimated payments {withheld} + extra Medicare withheld {extra_medicare_withheld}"
        ),
        "Form 1040, lines 25d and 26",
        vec![],
    );
    if eitc.cents > 0 {
        add(
            "1040.line_27a",
            "Form 1040",
            "Line 27a",
            "Earned Income Credit".into(),
            eitc,
            format!("From earned income {earned} and AGI {agi}"),
            "Rev. Proc. 2025-32 sec. 4.06 and Schedule EIC",
            vec![],
        );
    }
    if actc.cents > 0 {
        add(
            "1040.line_28",
            "Form 1040",
            "Line 28",
            "Additional Child Tax Credit".into(),
            actc,
            "Child credit left over, paid out up to $1,700 per child".into(),
            "Schedule 8812, line 27",
            vec![],
        );
    }
    if aotc_refundable.cents > 0 {
        add(
            "1040.line_29",
            "Form 1040",
            "Line 29",
            "Refundable American Opportunity Credit".into(),
            aotc_refundable,
            format!("40% of {aotc}"),
            "Form 8863, line 8",
            vec![],
        );
    }
    let refund_line = if federal_balance.cents >= 0 {
        ("Line 34", "Federal refund")
    } else {
        ("Line 37", "Federal amount you owe")
    };
    add(
        "1040.line_34_37",
        "Form 1040",
        refund_line.0,
        refund_line.1.into(),
        federal_balance,
        format!(
            "Paid {federal_payments} + refundable credits {refundable} - total tax {federal_total}"
        ),
        "Form 1040, lines 33-37",
        vec![],
    );
    lines.extend(state_out.lines);
    if state_out.total_state_tax.cents > 0 || state_out.total_state_withheld.cents > 0 {
        let balance = state_out
            .total_state_withheld
            .sub(state_out.total_state_tax);
        for (id, form, label, amount, formula) in [
            (
                "state.balance",
                "State return",
                if balance.cents >= 0 {
                    "State refund"
                } else {
                    "State amount you owe"
                },
                balance,
                format!(
                    "Withheld {} - state tax {}",
                    state_out.total_state_withheld, state_out.total_state_tax
                ),
            ),
            (
                "total.combined",
                "Summary",
                if refund_or_owing.cents >= 0 {
                    "Total refund, federal and state"
                } else {
                    "Total you owe, federal and state"
                },
                refund_or_owing,
                format!("Federal {federal_balance} + state {balance}"),
            ),
        ] {
            lines.push(LineItem {
                id: id.into(),
                form: form.into(),
                line_ref: "Result".into(),
                label: label.into(),
                amount,
                formula,
                citation: "Not a line on Form 1040".into(),
                inputs: vec![],
            });
        }
    }

    let mut notes = state_out.notes;
    notes.extend(ret.warnings);
    if solo_ret.cents < ret.solo_401k_deductible.cents {
        notes.push(format!(
            "Self-employed retirement: only {solo_ret} of {} is deductible with this profit.",
            ret.solo_401k_deductible
        ));
    }
    if ira_ded.cents < ret.trad_ira_deductible.cents {
        notes.push(format!(
            "Traditional IRA: only {ira_ded} of {} is deductible at this income, because you have a workplace plan.",
            ret.trad_ira_deductible
        ));
    }

    let jurisdiction = if state_out.total_state_tax.cents > 0 || !input.additional_states.is_empty()
    {
        format!(
            "US Federal + {} 2026 ({})",
            state_out.jurisdiction_label,
            status.label()
        )
    } else {
        format!("US Federal 2026 ({})", status.label())
    };

    TaxReturnResult {
        jurisdiction,
        tax_year: 2026,
        currency: Currency::USD,
        gross_income,
        net_business_income: biz_net,
        taxable_income,
        federal_tax,
        regional_tax: state_out.total_state_tax,
        payroll_se_tax: se_tax,
        credits: nonrefundable
            .add(refundable)
            .add(state_out.total_ostc_credit),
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
        assert_eq!(salt_cap_2026_cents(100_000_00, false), 40_400_00);
        assert_eq!(salt_cap_2026_cents(505_000_00, false), 40_400_00);
        assert_eq!(salt_cap_2026_cents(525_000_00, false), 34_400_00);
        assert_eq!(salt_cap_2026_cents(700_000_00, false), 10_000_00);
        assert_eq!(salt_cap_2026_cents(i64::MAX, false), 10_000_00);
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

    /// A return with nothing in it, in a state without income tax.
    fn us(f: impl FnOnce(&mut UsReturnInput2026)) -> TaxReturnResult {
        let mut i = UsReturnInput2026 {
            wages_w2_cents: 0,
            freelance_gross_cents: 0,
            expenses: CreatorExpenses::default(),
            interest_dividends_cents: 0,
            long_term_cap_gains_cents: 0,
            retirement_contrib_cents: 0,
            federal_withheld_cents: 0,
            ..Default::default()
        };
        f(&mut i);
        calculate_us_2026(&i)
    }

    fn line(r: &TaxReturnResult, id: &str) -> i64 {
        r.find_line(id).map_or(0, |l| l.amount.cents)
    }

    // The expected figures below were worked out by hand from Rev. Proc. 2025-32 and the 2026 forms.

    #[test]
    fn low_income_parent_gets_both_refundable_credits() {
        let r = us(|i| {
            i.wages_w2_cents = 25_000_00;
            i.filing_status = UsFilingStatus::HeadOfHousehold;
            i.qualifying_children = 2;
        });
        assert_eq!(line(&r, "1040.line_16"), 85_00);
        assert_eq!(line(&r, "1040.line_24"), 0);
        assert_eq!(line(&r, "1040.line_27a"), 7_077_00);
        assert_eq!(line(&r, "1040.line_28"), 3_375_00);
        assert_eq!(r.refund_or_owing.cents, 10_452_00);
    }

    #[test]
    fn retiree_social_security_and_senior_deductions() {
        let r = us(|i| {
            i.social_security_cents = 24_000_00;
            i.pension_cents = 30_000_00;
            i.age_65 = true;
        });
        assert_eq!(line(&r, "1040.line_6b"), 11_300_00);
        assert_eq!(line(&r, "1040.line_12"), 18_150_00);
        assert_eq!(r.taxable_income.cents, 17_150_00);
        assert_eq!(r.total_tax.cents, 1_810_00);
    }

    #[test]
    fn high_earner_medicare_and_investment_taxes() {
        let r = us(|i| {
            i.wages_w2_cents = 300_000_00;
            i.interest_dividends_cents = 20_000_00;
        });
        assert_eq!(line(&r, "1040.line_16"), 75_134_25);
        assert_eq!(line(&r, "8959.line_18"), 900_00);
        assert_eq!(line(&r, "8960.line_17"), 760_00);
        assert_eq!(r.total_tax.cents, 76_794_25);
    }

    #[test]
    fn tips_overtime_and_donations_without_itemizing() {
        let r = us(|i| {
            i.wages_w2_cents = 60_000_00;
            i.tips_cents = 10_000_00;
            i.overtime_premium_cents = 4_000_00;
            i.charity_donations_cents = 500_00;
        });
        assert_eq!(r.taxable_income.cents, 29_400_00);
        assert_eq!(r.total_tax.cents, 3_280_00);
    }

    #[test]
    fn childcare_credit_uses_the_2026_table() {
        for (agi, joint, pct) in [
            (15_000_00, false, 50),
            (15_000_01, false, 49),
            (43_000_00, true, 36),
            (75_000_00, false, 35),
            (75_000_01, false, 34),
            (150_000_00, true, 35),
            (150_000_01, true, 34),
            (103_000_00, false, 21),
            (206_000_01, true, 20),
        ] {
            assert_eq!(childcare_rate_bps(agi, joint), pct * 100, "{agi} {joint}");
        }
        let r = us(|i| {
            i.wages_w2_cents = 100_000_00;
            i.filing_status = UsFilingStatus::MarriedFilingJointly;
            i.qualifying_children = 1;
            i.childcare_expenses_cents = 5_000_00;
        });
        assert_eq!(line(&r, "2441.credit"), 1_050_00);
        assert_eq!(r.total_tax.cents, 4_390_00);
    }

    #[test]
    fn top_bracket_itemizer_is_limited() {
        let r = us(|i| {
            i.wages_w2_cents = 1_000_000_00;
            i.mortgage_interest_cents = 20_000_00;
            i.state_local_tax_paid_cents = 40_000_00;
            i.charity_donations_cents = 50_000_00;
        });
        assert_eq!(line(&r, "1040.line_12"), 70_950_00);
        assert_eq!(r.total_tax.cents, 306_905_75);
    }

    #[test]
    fn large_gain_triggers_minimum_tax() {
        let r = us(|i| {
            i.wages_w2_cents = 100_000_00;
            i.long_term_cap_gains_cents = 900_000_00;
            // Washington would add its own tax on the gain
            i.state_code = "TX".into();
        });
        assert_eq!(line(&r, "1040.line_16"), 170_090_00);
        assert_eq!(line(&r, "6251.line_11"), 12_830_00);
        assert_eq!(line(&r, "8960.line_17"), 30_400_00);
        assert_eq!(r.total_tax.cents, 213_320_00);
    }

    #[test]
    fn earned_income_credit_ends_match_the_irs_table() {
        for (kids, joint, max, gone) in [
            (0, false, 664, 19_540),
            (0, true, 664, 26_820),
            (1, false, 4_427, 51_593),
            (1, true, 4_427, 58_863),
            (2, false, 7_316, 58_629),
            (2, true, 7_316, 65_899),
            (3, false, 8_231, 62_974),
            (3, true, 8_231, 70_244),
        ] {
            let at = |d: i64| earned_income_credit_cents(kids, joint, d * 100, d * 100);
            assert!((1..=70_000).any(|d| at(d) == max * 100));
            assert!((1..=70_000).all(|d| at(d) <= max * 100));
            assert_eq!(at(gone + 50), 0, "{kids} {joint}");
            assert!(at(gone - 100) > 0, "{kids} {joint}");
        }
        assert_eq!(
            line(&us(|i| i.wages_w2_cents = 9_000_00), "1040.line_27a"),
            664_00
        );
        for f in [
            (|i| i.under_25 = true) as fn(&mut UsReturnInput2026),
            |i| i.age_65 = true,
            |i| i.claimed_as_dependent = true,
            |i| i.filing_status = UsFilingStatus::MarriedFilingSeparately,
            |i| i.interest_dividends_cents = 12_201_00,
        ] {
            let r = us(|i| {
                i.wages_w2_cents = 5_000_00;
                f(i);
            });
            assert_eq!(line(&r, "1040.line_27a"), 0);
        }
    }

    #[test]
    fn dependents_get_a_smaller_standard_deduction() {
        let ded = |wages| {
            line(
                &us(|i| {
                    i.wages_w2_cents = wages;
                    i.claimed_as_dependent = true;
                }),
                "1040.line_12",
            )
        };
        assert_eq!(ded(500_00), 1_350_00);
        assert_eq!(ded(8_000_00), 8_450_00);
        assert_eq!(ded(30_000_00), 16_100_00);
    }

    #[test]
    fn income_limits_shrink_deductions() {
        // Halfway through each range
        let loan = us(|i| {
            i.wages_w2_cents = 92_500_00;
            i.student_loan_interest_cents = 3_000_00;
        });
        assert_eq!(line(&loan, "sched1.line_21"), 1_250_00);
        let ira = us(|i| {
            i.wages_w2_cents = 86_000_00;
            i.retirement_accounts = vec![
                UsRetirementAccount {
                    kind: crate::retirement_2026::UsPlanKind::Workplace401kBox12,
                    amount_cents: 1_000_00,
                    institution: String::new(),
                },
                UsRetirementAccount {
                    kind: crate::retirement_2026::UsPlanKind::TraditionalIra,
                    amount_cents: 7_500_00,
                    institution: String::new(),
                },
            ];
        });
        assert_eq!(line(&ira, "1040.line_11"), 86_000_00 - 3_750_00);
    }

    #[test]
    fn small_and_large_business_deductions() {
        // Taxable income is all used by the standard deduction, but the $400 minimum needs income left
        let small = us(|i| {
            i.wages_w2_cents = 40_000_00;
            i.freelance_gross_cents = 1_200_00;
        });
        assert_eq!(line(&small, "8995.line_15"), 400_00);
        let large = us(|i| i.freelance_gross_cents = 500_000_00);
        assert_eq!(line(&large, "8995.line_15"), 400_00);
    }

    #[test]
    fn college_credit_is_split_between_tax_and_refund() {
        let r = us(|i| {
            i.wages_w2_cents = 60_000_00;
            i.college_first_four_years_cents = 5_000_00;
        });
        assert_eq!(line(&r, "8863.line_19"), 1_500_00);
        assert_eq!(line(&r, "1040.line_29"), 1_000_00);
    }

    #[test]
    fn no_combination_of_inputs_panics() {
        for st in [
            UsFilingStatus::Single,
            UsFilingStatus::MarriedFilingJointly,
            UsFilingStatus::HeadOfHousehold,
            UsFilingStatus::MarriedFilingSeparately,
            UsFilingStatus::QualifyingSurvivingSpouse,
        ] {
            for w in [0, 1_00, 20_000_00, 90_000_00, 700_000_00, 5_000_000_00] {
                for x in [0, 3_00, 40_000_00, 5_000_000_00] {
                    let r = us(|i| {
                        i.filing_status = st;
                        i.wages_w2_cents = w;
                        i.freelance_gross_cents = x;
                        i.interest_dividends_cents = x;
                        i.qualified_dividends_cents = x;
                        i.social_security_cents = x;
                        i.capital_loss_cents = x;
                        i.college_other_cents = x;
                        i.itemized_deductions_cents = x;
                        i.qualifying_children = 3;
                    });
                    assert!(line(&r, "1040.line_24") >= 0);
                }
            }
        }
    }
}
