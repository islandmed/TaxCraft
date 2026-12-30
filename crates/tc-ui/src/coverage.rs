//! Says what TaxCraft leaves out of *this* return, so people whose return is covered see no warning.

use tc_core::TaxReturnResult;
use tc_rules::ca_2026::{CaProvince, CaReturnInput2026, CaSupport};
use tc_rules::retirement_2026::UsAgeBand;
use tc_rules::us_2026::{UsFilingStatus, UsReturnInput2026};

/// Answers to the quick questions on the Profile step.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Situation {
    pub none_apply: bool,
    pub age_65: bool,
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

pub const NO_WAGE_TAX_STATES: [&str; 9] = ["AK", "FL", "NV", "NH", "SD", "TN", "TX", "WA", "WY"];

pub fn us_gaps(i: &UsReturnInput2026, res: &TaxReturnResult, s: &Situation) -> Vec<Gap> {
    let mut g = Vec::new();
    let gross = res.gross_income.cents;
    if gross == 0 {
        return g;
    }
    if !s.answered() {
        g.push(unanswered());
    }
    let joint = i.filing_status == UsFilingStatus::MarriedFilingJointly;
    let high = if joint { 250_000_00 } else { 200_000_00 };
    let investments = i.interest_dividends_cents + i.long_term_cap_gains_cents;
    if gross > high && investments > 0 {
        g.push(gap(
            "Net Investment Income Tax",
            "The extra 3.8% tax on investment income isn't included. You may owe more.",
        ));
    }
    if i.wages_w2_cents + i.freelance_gross_cents > high {
        g.push(gap(
            "Additional Medicare Tax",
            "The extra 0.9% tax on high earnings isn't included. You may owe more.",
        ));
    }
    if gross > 500_000_00 {
        g.push(gap(
            "Alternative Minimum Tax",
            "TaxCraft doesn't check for AMT. You may owe more.",
        ));
    }
    let worked = i.wages_w2_cents + i.freelance_gross_cents > 0;
    let eitc_limit = match (i.qualifying_children, joint) {
        (0, false) => 21_000_00,
        (0, true) => 29_000_00,
        _ => 72_000_00,
    };
    if worked && gross < eitc_limit {
        g.push(gap(
            "Earned Income Tax Credit",
            "You may qualify for this credit. It isn't included, so your refund may be larger.",
        ));
    }
    if i.qualifying_children > 0 && res.federal_tax.cents <= 0 {
        g.push(gap(
            "Refundable Child Tax Credit",
            "The part paid out when you owe no tax isn't included. Your refund may be larger.",
        ));
    }
    if i.childcare_expenses_cents > 0 {
        g.push(gap(
            "Childcare credit",
            "The larger 2026 credit isn't included. Your tax may be lower.",
        ));
    }
    if s.student {
        g.push(gap("Education credits", "The American Opportunity and Lifetime Learning credits aren't included. Your tax may be lower."));
    }
    if s.age_65 || i.age_band == UsAgeBand::Age64Plus {
        g.push(gap("65 or older", "If you're 65 or older, the extra deductions for your age aren't included. Social Security isn't handled either."));
    }
    if s.tips_overtime_car {
        g.push(gap(
            "Tips, overtime and car loans",
            "The deductions for these aren't included. Your tax may be lower.",
        ));
    }
    if s.local_tax {
        g.push(gap(
            "City or local income tax",
            "Taxes like New York City's aren't included. You may owe more.",
        ));
    }
    if s.spouse_or_dependant {
        g.push(gap("Other dependents", "The credit for dependents who aren't qualifying children isn't included. Your tax may be lower."));
    }
    if s.disability {
        g.push(gap("Disability", "Disability and blindness deductions and credits aren't included. Your tax may be lower."));
    }
    let mut states = vec![i.state_code.as_str()];
    states.extend(i.additional_states.iter().map(|a| a.state_code.as_str()));
    states.retain(|c| !NO_WAGE_TAX_STATES.contains(c));
    states.dedup();
    if !states.is_empty() {
        g.push(gap("State tax not checked", format!("The {} tax here is an estimate. Its 2026 rates haven't been checked against the state's own.", states.join(" and "))));
    } else if i.state_code == "WA" && i.long_term_cap_gains_cents > 250_000_00 {
        g.push(gap(
            "Washington capital gains tax",
            "TaxCraft's figure for this tax hasn't been checked.",
        ));
    }
    g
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
        age_65: false,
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
            ["State tax not checked"]
        );
        assert_eq!(
            us(
                |i| (i.wages_w2_cents, i.long_term_cap_gains_cents, i.state_code) =
                    (300_000_00, 10_000_00, "TX".into()),
                NONE
            ),
            ["Net Investment Income Tax", "Additional Medicare Tax"]
        );
    }
}
