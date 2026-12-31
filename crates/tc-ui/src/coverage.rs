//! Says what TaxCraft leaves out of *this* return, so people whose return is covered see no warning.

use tc_core::TaxReturnResult;
use tc_rules::ca_2026::{CaProvince, CaReturnInput2026, CaSupport};
use tc_rules::us_2026::{UsFilingStatus, UsReturnInput2026};
pub use tc_rules::us_states_2026::NO_WAGE_TAX_STATES;
use tc_rules::us_states_2026::{UNCONFIRMED_STATES, local_tax_hint, state_name_for_code};

/// Answers to the quick questions on the Profile step.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Situation {
    pub none_apply: bool,
    pub benefits: bool,
    pub marketplace: bool,
    pub spouse_or_dependant: bool,
    pub disability: bool,
    pub student: bool,
    pub tips_overtime_car: bool,
    pub local_tax: bool,
}

impl Situation {
    pub fn answered(&self) -> bool {
        *self != Self::default()
    }

    /// Ticks the questions that match the amounts in a saved return.
    pub fn from_us(i: &UsReturnInput2026) -> Self {
        Self {
            benefits: i.social_security_cents + i.pension_cents + i.other_income_cents > 0,
            tips_overtime_car: i.tips_cents + i.overtime_premium_cents + i.car_loan_interest_cents
                > 0,
            student: i.college_first_four_years_cents + i.college_other_cents > 0,
            spouse_or_dependant: i.other_dependents > 0,
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Gap {
    pub title: &'static str,
    pub detail: String,
}

fn gap(title: &'static str, detail: impl Into<String>) -> Gap {
    Gap {
        title,
        detail: detail.into(),
    }
}

fn unanswered() -> Gap {
    gap(
        "Quick questions not answered",
        "Answer \"Does any of this apply to you?\" on the Profile step so TaxCraft can check what it might be missing.",
    )
}

/// What TaxCraft leaves out of one state's tax for this return.
fn state_gap(code: &str, i: &UsReturnInput2026, agi: i64) -> Gap {
    let name = state_name_for_code(code);
    let unconfirmed = UNCONFIRMED_STATES.contains(&code) || code == "AR" && agi > 95_000_00;
    let mut say = Vec::new();
    if unconfirmed {
        say.push(format!(
            "Not every 2026 figure for {name} could be confirmed, so treat its tax as an estimate."
        ));
    }
    say.push(format!("{name}'s own credits, such as ones for children, renters or lower incomes, aren't included. Your tax may be lower."));
    if let Some(local) = local_tax_hint(code) {
        say.push(format!("Local tax isn't included: {local}."));
    }
    // These states' rules for retirement income are already in the figure
    let pension_done = ["IL", "MS", "PA"].contains(&code) || code == "IA" && i.age_65;
    if i.pension_cents > 0 && !pension_done {
        say.push(format!(
            "{name} may treat pensions and retirement withdrawals differently from the figure here."
        ));
    }
    if i.social_security_cents > 0 && ["MN", "MT", "NM", "RI", "UT", "VT"].contains(&code) {
        say.push(format!(
            "{name} may tax less of your Social Security than shown."
        ));
    }
    if i.long_term_cap_gains_cents > 0 && ["AZ", "HI", "ID", "MD", "NM", "VT"].contains(&code) {
        say.push(format!(
            "{name} has its own rule for long-term gains that isn't included."
        ));
    }
    if i.tips_cents + i.overtime_premium_cents > 0 {
        say.push(format!(
            "Check whether {name} has its own break for tips or overtime."
        ));
    }
    let itemized = i.mortgage_interest_cents + i.charity_donations_cents + i.medical_expenses_cents;
    if itemized.max(i.itemized_deductions_cents) > 5_000_00 {
        say.push(format!(
            "If you itemize for {name}, property tax and the state's own limits aren't counted."
        ));
    }
    if i.filing_status == UsFilingStatus::MarriedFilingJointly
        && ["AR", "DE", "KY", "MO", "OH", "VA"].contains(&code)
    {
        say.push(format!(
            "If you both earn money, {name} can charge a couple less than shown."
        ));
    }
    if agi > 250_000_00 && ["CA", "CO", "ME", "MD"].contains(&code) {
        say.push(format!(
            "{name} also shrinks deductions or credits at your income. You may owe more."
        ));
    }
    gap(
        if unconfirmed {
            "State tax not fully checked"
        } else {
            "State credits and local tax"
        },
        say.join(" "),
    )
}

pub fn us_gaps(i: &UsReturnInput2026, res: &TaxReturnResult, s: &Situation) -> Vec<Gap> {
    let mut g = Vec::new();
    let gross = res.gross_income.cents;
    if gross == 0 {
        return g;
    }
    if !us_answered(i, s) {
        g.push(unanswered());
    }
    let joint = i.filing_status == UsFilingStatus::MarriedFilingJointly;
    let separate = i.filing_status == UsFilingStatus::MarriedFilingSeparately;
    let agi = res.find_line("1040.line_11").map_or(0, |l| l.amount.cents);
    let single_top = |joint_amount: i64, other: i64| if joint { joint_amount } else { other };
    if separate {
        g.push(gap("Filing separately", "TaxCraft assumes you lived with your spouse in 2026 and that they aren't itemizing. If your spouse itemizes, you must too."));
    }
    if joint && i.childcare_expenses_cents > 0 {
        g.push(gap("Childcare credit", "TaxCraft assumes you and your spouse each earned at least as much as you paid for care. If not, the credit is smaller."));
    }
    if joint
        && i.freelance_gross_cents > 0
        && i.wages_w2_cents + i.freelance_gross_cents > 184_500_00
    {
        g.push(gap("Social Security limit", "TaxCraft counts both spouses' pay toward one $184,500 limit. Each of you has your own, so you may owe more self-employment tax."));
    }
    let taxable_before_qbi =
        res.taxable_income.cents + res.find_line("8995.line_15").map_or(0, |l| l.amount.cents);
    if res.net_business_income.cents > 0 && taxable_before_qbi > single_top(403_500_00, 201_750_00)
    {
        g.push(gap("Business income deduction", "At your income this depends on your kind of work, employees and equipment. TaxCraft assumes no employees and a business that isn't a personal service like health, law or consulting."));
    }
    if i.itemized_deductions_cents > 0 && agi > 500_000_00 {
        g.push(gap("Alternative Minimum Tax", "Enter your deductions one by one instead of as a total, so TaxCraft can check for this tax."));
    }
    let saves = i.retirement_contrib_cents > 0 || !i.retirement_accounts.is_empty();
    let savers_limit = match i.filing_status {
        UsFilingStatus::MarriedFilingJointly => 80_500_00,
        UsFilingStatus::HeadOfHousehold => 60_375_00,
        _ => 40_250_00,
    };
    if saves && !i.claimed_as_dependent && agi <= savers_limit {
        g.push(gap("Saver's Credit", "You may get a credit for your retirement savings (Form 8880). It isn't included, so your tax may be lower."));
    }
    let students = i.college_first_four_years_cents > 0;
    if students && i.under_25 && i.qualifying_children == 0 && i.other_dependents == 0 {
        g.push(gap("College credit", "If you're under 24 and claiming your own tuition, the part paid out as a refund may not apply to you."));
    }
    if i.pension_cents > 0 && !i.age_65 {
        g.push(gap("Early withdrawals", "Taking retirement money out before age 59 and a half usually adds a 10% tax. It isn't included."));
    }
    if i.foreign_tax_paid_cents > single_top(600_00, 300_00) {
        g.push(gap("Foreign Tax Credit", "Form 1116 may limit this credit to the tax on your foreign income. TaxCraft doesn't apply that limit."));
    }
    if s.marketplace {
        g.push(gap("Marketplace health insurance", "You must file Form 8962 with your return. It isn't included, and it can change your refund a lot."));
    }
    if s.local_tax {
        g.push(gap(
            "City or local income tax",
            "Taxes like New York City's aren't included. You may owe more.",
        ));
    }
    if s.disability {
        g.push(gap(
            "Disability",
            "The Credit for the Elderly or the Disabled isn't included. Your tax may be lower.",
        ));
    }
    let mut states: Vec<&str> = std::iter::once(&i.state_code)
        .chain(i.additional_states.iter().map(|a| &a.state_code))
        .map(String::as_str)
        .filter(|c| state_name_for_code(c) != "Federal Only" && !NO_WAGE_TAX_STATES.contains(c))
        .collect();
    states.sort_unstable();
    states.dedup();
    g.extend(states.iter().map(|c| state_gap(c, i, agi)));
    if !i.additional_states.is_empty() {
        g.push(gap(
            "More than one state",
            "TaxCraft splits each state's tax by your share of income there. Some neighbouring states have agreements that change this.",
        ));
    }
    g
}

/// Some US answers live in the return itself because they change the tax.
pub fn us_answered(i: &UsReturnInput2026, s: &Situation) -> bool {
    s.answered()
        || i.under_25
        || i.age_65
        || i.spouse_65
        || i.blind
        || i.spouse_blind
        || i.claimed_as_dependent
}

/// In Canada, age and family answers live in the return itself because they change the tax.
pub fn ca_answered(i: &CaReturnInput2026, s: &Situation) -> bool {
    s.answered() || i.age_65 || i.supports != CaSupport::Nobody
}

pub fn ca_gaps(i: &CaReturnInput2026, res: &TaxReturnResult, s: &Situation) -> Vec<Gap> {
    let mut g = Vec::new();
    let gross = res.gross_income.cents;
    if gross == 0 {
        return g;
    }
    if !ca_answered(i, s) {
        g.push(unanswered());
    }
    let worked = i.employment_t4_cents + i.freelance_gross_cents;
    if worked >= 3_000_00 && gross < 55_000_00 {
        g.push(gap(
            "Canada Workers Benefit",
            "You may qualify for this benefit. It isn't included, so your refund may be larger.",
        ));
    }
    let supports = i.supports != CaSupport::Nobody;
    if i.age_65 && worked > 0 {
        g.push(gap(
            "Working after 65",
            "TaxCraft assumes you still pay CPP. If you've stopped, your tax will be different.",
        ));
    }
    if i.province == CaProvince::QC && (i.age_65 || supports) {
        g.push(gap("Quebec age and family credits", "Quebec's own credits for age, retirement income and family aren't included. Your Quebec tax may be lower."));
    }
    let mb_limit = if i.age_65 || supports {
        70_000_00
    } else {
        23_000_00
    };
    if i.province == CaProvince::MB && gross < mb_limit {
        g.push(gap(
            "Manitoba Family Tax Benefit",
            "This benefit isn't included. Your tax may be lower.",
        ));
    }
    if s.disability {
        g.push(gap(
            "Disability tax credit",
            "This credit isn't included. Your tax may be lower.",
        ));
    }
    let atlantic = matches!(
        i.province,
        CaProvince::NB | CaProvince::NS | CaProvince::PE | CaProvince::NL
    );
    if atlantic && gross < 55_000_00 {
        g.push(gap(
            "Low-income tax reduction",
            format!(
                "{}'s reduction isn't included. Your tax may be lower.",
                i.province.name()
            ),
        ));
    }
    if i.province == CaProvince::QC {
        g.push(gap("Quebec return", "You also file a separate Quebec return. The drug insurance premium and Health Services Fund contribution aren't included, so you may owe more."));
    }
    if !i.multi_prov_allocations.is_empty() {
        g.push(gap(
            "More than one province",
            "How tax is split between provinces hasn't been checked against the CRA's form.",
        ));
    }
    g
}

/// Business and cross-border returns haven't been checked against official figures at all.
pub fn unchecked(what: &str) -> Vec<Gap> {
    vec![gap(
        "Not checked yet",
        format!(
            "{what} haven't been checked against official figures. Have an accountant review this before you use it."
        ),
    )]
}

/// One line for the exported PDF, which has room for about 110 characters.
pub fn summary(gaps: &[Gap]) -> Option<String> {
    let first = gaps.first()?;
    let mut out = format!("Not included or not checked: {}", first.title);
    for (n, g) in gaps.iter().enumerate().skip(1) {
        if out.len() + g.title.len() > 92 {
            out.push_str(&format!("; and {} more", gaps.len() - n));
            break;
        }
        out.push_str("; ");
        out.push_str(g.title);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tc_rules::ca_2026::calculate_ca_2026;
    use tc_rules::us_2026::calculate_us_2026;

    const NONE: Situation = Situation {
        none_apply: true,
        benefits: false,
        marketplace: false,
        spouse_or_dependant: false,
        disability: false,
        student: false,
        tips_overtime_car: false,
        local_tax: false,
    };

    fn ca(f: impl FnOnce(&mut CaReturnInput2026), s: Situation) -> Vec<&'static str> {
        let mut i = crate::blank_ca();
        f(&mut i);
        ca_gaps(&i, &calculate_ca_2026(&i), &s)
            .iter()
            .map(|g| g.title)
            .collect()
    }

    fn us(f: impl FnOnce(&mut UsReturnInput2026), s: Situation) -> Vec<&'static str> {
        let mut i = crate::blank_us();
        f(&mut i);
        us_gaps(&i, &calculate_us_2026(&i), &s)
            .iter()
            .map(|g| g.title)
            .collect()
    }

    #[test]
    fn simple_returns_have_no_warnings() {
        assert!(ca(|i| i.employment_t4_cents = 65_000_00, NONE).is_empty());
        assert!(
            us(
                |i| (i.wages_w2_cents, i.state_code) = (65_000_00, "TX".into()),
                NONE
            )
            .is_empty()
        );
        assert!(
            ca(|_| {}, Situation::default()).is_empty(),
            "nothing entered yet"
        );
    }

    #[test]
    fn pdf_note_fits_and_counts_the_rest() {
        assert_eq!(summary(&[]), None);
        let many = vec![gap("Net Investment Income Tax", ""); 8];
        let note = summary(&many).unwrap();
        assert!(note.len() <= 110 && note.ends_with("more"), "{note}");
    }

    #[test]
    fn unanswered_questions_are_never_read_as_all_clear() {
        assert_eq!(
            ca(|i| i.employment_t4_cents = 65_000_00, Situation::default()),
            ["Quick questions not answered"]
        );
        assert!(
            us(|i| i.wages_w2_cents = 65_000_00, Situation::default())
                .contains(&"Quick questions not answered")
        );
    }

    #[test]
    fn affected_returns_are_warned() {
        assert!(
            ca(
                |i| (i.employment_t4_cents, i.eligible_dividends_cents) = (65_000_00, 500_00),
                NONE
            )
            .is_empty()
        );
        assert!(
            ca(
                |i| (i.pension_income_cents, i.age_65) = (65_000_00, true),
                Situation::default()
            )
            .is_empty()
        );
        assert_eq!(
            ca(
                |i| (i.employment_t4_cents, i.age_65) = (65_000_00, true),
                Situation::default()
            ),
            ["Working after 65"]
        );
        assert_eq!(
            ca(
                |i| (i.pension_income_cents, i.province, i.supports) =
                    (60_000_00, CaProvince::MB, CaSupport::Spouse),
                Situation::default()
            ),
            ["Manitoba Family Tax Benefit"]
        );
        assert_eq!(
            ca(
                |i| (i.employment_t4_cents, i.province) = (65_000_00, CaProvince::QC),
                NONE
            ),
            ["Quebec return"]
        );
        assert_eq!(
            ca(
                |i| (i.employment_t4_cents, i.province) = (30_000_00, CaProvince::NS),
                NONE
            ),
            ["Canada Workers Benefit", "Low-income tax reduction"]
        );
        assert_eq!(
            us(
                |i| (i.wages_w2_cents, i.state_code) = (65_000_00, "CA".into()),
                NONE
            ),
            ["State credits and local tax"]
        );
        assert_eq!(
            us(
                |i| (i.wages_w2_cents, i.long_term_cap_gains_cents, i.state_code) =
                    (300_000_00, 10_000_00, "TX".into()),
                NONE
            ),
            [] as [&str; 0]
        );
        assert_eq!(
            us(
                |i| (i.wages_w2_cents, i.state_code) = (65_000_00, "MD".into()),
                NONE
            ),
            ["State tax not fully checked"]
        );
    }
}
