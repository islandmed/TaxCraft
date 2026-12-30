use tc_core::{Money, TaxReturnResult};
use tc_ingest::brokerage::BrokerageReport;
use tc_rules::ca_2026::{CaProvince, CaReturnInput2026, calculate_ca_2026};
use tc_rules::us_2026::{UsReturnInput2026, calculate_us_2026};

#[derive(Debug, Clone)]
pub struct ChatMessage {
    pub is_user: bool,
    pub text: String,
}

/// The return being asked about. Every figure in an answer is computed by tc-rules.
pub enum HelpReturn<'a> {
    Us(&'a UsReturnInput2026),
    Ca(&'a CaReturnInput2026),
    CrossBorder,
}

pub const WELCOME: &str = "Ask about your return, or tap a question above. Answers use the numbers you've entered and never leave this device.";

/// Suggested questions for the country being worked on.
pub fn quick_questions(ret: &HelpReturn) -> &'static [&'static str] {
    match ret {
        HelpReturn::Ca(_) => &[
            "How much would $5,000 in my RRSP save?",
            "How much RRSP to get $5,000 back?",
            "Why is my tax this amount?",
            "Compare provinces",
            "What can I deduct if I'm self-employed?",
        ],
        HelpReturn::Us(_) => &[
            "How much would $5,000 in a 401(k) or IRA save?",
            "Why is my tax this amount?",
            "Compare states",
            "What can I deduct if I'm self-employed?",
        ],
        HelpReturn::CrossBorder => &["How am I taxed in both countries?", "What is a wash sale?"],
    }
}

fn dollars(cents: i64) -> String {
    let whole = (cents.abs() + 50) / 100;
    let digits = whole.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    format!("{}${out}", if cents < 0 && whole > 0 { "-" } else { "" })
}

fn refund_or_owing(m: Money) -> String {
    match m.cents {
        0 => "nothing owing and no refund".into(),
        c if c > 0 => format!("a {} refund", dollars(c)),
        c => format!("{} owing", dollars(-c)),
    }
}

fn us_with_wages(base: &UsReturnInput2026, dollars: i64) -> UsReturnInput2026 {
    UsReturnInput2026 {
        wages_w2_cents: dollars * 100,
        ..base.clone()
    }
}

fn ca_with_wages(base: &CaReturnInput2026, dollars: i64) -> CaReturnInput2026 {
    CaReturnInput2026 {
        employment_t4_cents: dollars * 100,
        ..base.clone()
    }
}

fn us_saving(input: &UsReturnInput2026, extra: i64) -> (TaxReturnResult, TaxReturnResult) {
    let mut next = input.clone();
    next.retirement_contrib_cents += extra;
    (calculate_us_2026(input), calculate_us_2026(&next))
}

fn ca_saving(input: &CaReturnInput2026, extra: i64) -> (TaxReturnResult, TaxReturnResult) {
    let mut next = input.clone();
    next.rrsp_fhsa_contrib_cents += extra;
    (calculate_ca_2026(input), calculate_ca_2026(&next))
}

/// First dollar amount in a question: "$5,000", "5000" or "5k". Plan names like 401(k) are not amounts.
fn amount_in(question: &str) -> Option<i64> {
    let q = question
        .to_lowercase()
        .replace("401(k)", "")
        .replace("401k", "")
        .replace("403(b)", "")
        .replace("403b", "");
    let chars: Vec<char> = q.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let mut digits = String::new();
        while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == ',') {
            if chars[i] != ',' {
                digits.push(chars[i]);
            }
            i += 1;
        }
        if chars.get(i) == Some(&'.') {
            i += 1;
            while i < chars.len() && chars[i].is_ascii_digit() {
                i += 1;
            }
        }
        let thousands = chars.get(i) == Some(&'k');
        let Ok(n) = digits.parse::<i64>() else {
            continue;
        };
        let n = if thousands {
            n.saturating_mul(1_000)
        } else {
            n
        };
        if (100..=1_000_000).contains(&n) && !(2020..=2035).contains(&n) {
            return Some(n * 100);
        }
    }
    None
}

/// Smallest contribution, to the next $10, whose result satisfies `reached`.
fn smallest_contribution(max: i64, reached: impl Fn(i64) -> bool) -> Option<i64> {
    const STEP: i64 = 10_00;
    let (mut lo, mut hi) = (0, max / STEP);
    if !reached(hi * STEP) {
        return None;
    }
    while lo < hi {
        let mid = (lo + hi) / 2;
        if reached(mid * STEP) {
            hi = mid
        } else {
            lo = mid + 1
        }
    }
    Some(lo * STEP)
}

/// "How much should I put in my RRSP to get back $5,000?"
fn answer_target_refund(ret: &HelpReturn, target: i64) -> String {
    const EXAMPLES: [i64; 3] = [60_000, 80_000, 120_000];
    let after = |wages: Option<i64>, extra: i64| match ret {
        HelpReturn::Us(i) => us_saving(
            &wages.map_or_else(|| (*i).clone(), |w| us_with_wages(i, w)),
            extra,
        ),
        HelpReturn::Ca(i) => ca_saving(
            &wages.map_or_else(|| (*i).clone(), |w| ca_with_wages(i, w)),
            extra,
        ),
        HelpReturn::CrossBorder => unreachable!("handled by the caller"),
    };
    let is_us = matches!(ret, HelpReturn::Us(_));
    let account = if is_us {
        "a traditional 401(k) or IRA"
    } else {
        "your RRSP"
    };
    let goal = dollars(target);
    let (now, _) = after(None, 0);
    if now.gross_income.cents == 0 {
        let mut out = format!(
            "I need your income and the tax already taken off your pay to work that out. Both are on your {}.\n\nAs a rough guide, to get {goal} more back you'd put this much into {account}, on a salary of:\n",
            if is_us { "W-2" } else { "T4" }
        );
        for wages in EXAMPLES {
            let found = smallest_contribution(wages * 100, |c| {
                let (a, b) = after(Some(wages), c);
                a.total_tax.cents - b.total_tax.cents >= target
            });
            let need = found.map_or("not possible".into(), |c| format!("about {}", dollars(c)));
            out.push_str(&format!("\n• {}: {need}", dollars(wages * 100)));
        }
        out.push_str(if is_us {
            "\n\nYearly limits apply."
        } else {
            "\n\nYou can only put in up to your RRSP room, which is on your notice of assessment."
        });
        return out;
    }
    if now.refund_or_owing.cents >= target {
        return format!(
            "You're already on track for {}, so you don't need to add anything to get {goal} back.",
            refund_or_owing(now.refund_or_owing)
        );
    }
    let paid_nothing = if now.tax_withheld.cents == 0 {
        "\n\nYou haven't entered any tax already paid. Add the amount taken off your pay, because it changes this answer a lot."
    } else {
        ""
    };
    match smallest_contribution(now.gross_income.cents, |c| {
        after(None, c).1.refund_or_owing.cents >= target
    }) {
        Some(c) => {
            let room = if is_us {
                "Check your plan's yearly limit before you contribute.".to_string()
            } else {
                "Check your RRSP room on your notice of assessment before you contribute. Going over it can mean a penalty.".to_string()
            };
            format!(
                "Put about {} into {account} to get {goal} back.\n\nWithout it, you're looking at {}.{paid_nothing}\n\n{room}",
                dollars(c),
                refund_or_owing(now.refund_or_owing)
            )
        }
        None => format!(
            "Contributions alone can't get you to {goal} back on this return. Right now you're looking at {}.{paid_nothing}",
            refund_or_owing(now.refund_or_owing)
        ),
    }
}

fn answer_retirement(ret: &HelpReturn, extra: i64) -> String {
    const EXAMPLES: [i64; 3] = [50_000, 80_000, 120_000];
    let run = |wages: Option<i64>| match ret {
        HelpReturn::Us(i) => us_saving(
            &wages.map_or_else(|| (*i).clone(), |w| us_with_wages(i, w)),
            extra,
        ),
        HelpReturn::Ca(i) => ca_saving(
            &wages.map_or_else(|| (*i).clone(), |w| ca_with_wages(i, w)),
            extra,
        ),
        HelpReturn::CrossBorder => unreachable!("handled by the caller"),
    };
    let (account, limit) = match ret {
        HelpReturn::Us(_) => (
            "a traditional 401(k) or IRA",
            "Limits depend on the account and your age, and an IRA may not be deductible if you have a plan at work. Roth contributions don't lower this year's tax.",
        ),
        _ => (
            "your RRSP or FHSA",
            "Check your RRSP room on your notice of assessment first. An FHSA has its own yearly limit and is only for a first home.",
        ),
    };
    let (now, then) = run(None);
    if now.gross_income.cents == 0 {
        let mut out = format!(
            "You haven't entered any income yet, so there's no tax to save. Here's what {} in {account} would save on a salary of:\n",
            dollars(extra)
        );
        for wages in EXAMPLES {
            let (a, b) = run(Some(wages));
            out.push_str(&format!(
                "\n• {}: about {}",
                dollars(wages * 100),
                dollars(a.total_tax.cents - b.total_tax.cents)
            ));
        }
        out.push_str("\n\nAdd your income or upload a slip to see your own number.");
        return out;
    }
    let saved = now.total_tax.cents - then.total_tax.cents;
    if saved <= 0 {
        return format!(
            "Right now, {} in {account} wouldn't lower your tax, because you pay little or no income tax on your current income.",
            dollars(extra)
        );
    }
    format!(
        "Putting {} into {account} would cut your 2026 tax by about {}.\n\nYou'd go from {} to {}.\n\n{limit}",
        dollars(extra),
        dollars(saved),
        refund_or_owing(now.refund_or_owing),
        refund_or_owing(then.refund_or_owing)
    )
}

fn answer_compare(ret: &HelpReturn) -> String {
    const EXAMPLE: i64 = 80_000;
    let (rows, is_example, here): (Vec<(String, i64)>, bool, String) = match ret {
        HelpReturn::Us(i) => {
            let blank = calculate_us_2026(i).gross_income.cents == 0;
            let base = if blank {
                us_with_wages(i, EXAMPLE)
            } else {
                (*i).clone()
            };
            let mut codes = vec!["WA", "TX", "CO", "IL", "NY", "CA"];
            if !codes.contains(&i.state_code.as_str()) {
                codes.push(&i.state_code);
            }
            let rows = codes
                .into_iter()
                .map(|c| {
                    let input = UsReturnInput2026 {
                        state_code: c.into(),
                        ..base.clone()
                    };
                    (c.to_string(), calculate_us_2026(&input).total_tax.cents)
                })
                .collect();
            (rows, blank, i.state_code.clone())
        }
        HelpReturn::Ca(i) => {
            let blank = calculate_ca_2026(i).gross_income.cents == 0;
            let base = if blank {
                ca_with_wages(i, EXAMPLE)
            } else {
                (*i).clone()
            };
            let mut provinces = vec![
                CaProvince::AB,
                CaProvince::BC,
                CaProvince::ON,
                CaProvince::QC,
                CaProvince::NS,
            ];
            if !provinces.contains(&i.province) {
                provinces.push(i.province);
            }
            let rows = provinces
                .into_iter()
                .map(|p| {
                    let input = CaReturnInput2026 {
                        province: p,
                        ..base.clone()
                    };
                    (
                        p.name().to_string(),
                        calculate_ca_2026(&input).total_tax.cents,
                    )
                })
                .collect();
            (rows, blank, i.province.name().to_string())
        }
        HelpReturn::CrossBorder => unreachable!("handled by the caller"),
    };
    let mut rows = rows;
    rows.sort_by_key(|r| r.1);
    let mut out = if is_example {
        format!(
            "You haven't entered any income yet. On an {} salary, total 2026 tax would be:\n",
            dollars(EXAMPLE * 100)
        )
    } else {
        "Total 2026 tax on your income, lowest first:\n".to_string()
    };
    for (name, tax) in rows {
        let mark = if name == here { " (yours)" } else { "" };
        out.push_str(&format!("\n• {name}{mark}: {}", dollars(tax)));
    }
    out.push_str("\n\nThese are estimates. Some state and provincial credits aren't included yet.");
    out
}

fn answer_why(res: &TaxReturnResult, is_us: bool) -> String {
    if res.gross_income.cents == 0 {
        return "You haven't entered any income yet, so your tax is $0. Add your income or upload a slip and ask me again.".into();
    }
    let (region, payroll) = if is_us {
        ("State tax", "Self-employment tax")
    } else {
        ("Provincial tax", "CPP and EI")
    };
    let mut out = format!(
        "Your total 2026 tax is {} on {} of income. That's {:.1}% overall.\n\n• Federal tax: {}\n• {region}: {}",
        dollars(res.total_tax.cents),
        dollars(res.gross_income.cents),
        res.effective_rate_bps as f64 / 100.0,
        dollars(res.federal_tax.cents),
        dollars(res.regional_tax.cents)
    );
    if res.payroll_se_tax.cents > 0 {
        out.push_str(&format!(
            "\n• {payroll}: {}",
            dollars(res.payroll_se_tax.cents)
        ));
    }
    out.push_str(&format!(
        "\n\nYou've already paid {}, which leaves {}. Your next dollar of income is taxed at about {:.1}%.\n\nOpen Forms at the top to see how each line was worked out.",
        dollars(res.tax_withheld.cents),
        refund_or_owing(res.refund_or_owing),
        res.marginal_rate_bps as f64 / 100.0
    ));
    out
}

fn answer_deductions(ret: &HelpReturn) -> String {
    let form = if matches!(ret, HelpReturn::Us(_)) {
        "Schedule C"
    } else {
        "Form T2125"
    };
    let mut out = format!(
        "If you're self-employed, you can usually deduct what you spend to earn that income, on {form}:\n\n• Software and online services\n• Computers and equipment\n• The part of your home you work in\n• Contractors and platform fees\n\nOnly count the business share, and keep your receipts. Large equipment may have to be deducted over several years. Employees usually can't deduct these."
    );
    let saved = match ret {
        HelpReturn::Us(i) if i.freelance_gross_cents > 0 => {
            let mut next = (*i).clone();
            next.expenses.software_cloud_cents += 1_000_00;
            calculate_us_2026(i).total_tax.cents - calculate_us_2026(&next).total_tax.cents
        }
        HelpReturn::Ca(i) if i.freelance_gross_cents > 0 => {
            let mut next = (*i).clone();
            next.expenses.software_cloud_cents += 1_000_00;
            calculate_ca_2026(i).total_tax.cents - calculate_ca_2026(&next).total_tax.cents
        }
        _ => 0,
    };
    if saved > 0 {
        out.push_str(&format!(
            "\n\nOn your return, each $1,000 of expenses saves about {}.",
            dollars(saved)
        ));
    }
    out
}

fn answer_loss_rules(ret: &HelpReturn, brokerage: Option<&BrokerageReport>) -> String {
    let us = "In the US, if you sell at a loss and buy the same investment within 30 days before or after, that's a wash sale. You can't claim the loss now. It's added to the cost of the new shares instead.";
    let ca = "In Canada, if you sell at a loss and you or your spouse buys the same investment within 30 days before or after, and still holds it at the end of that period, that's a superficial loss. You can't claim it now. It's usually added to the cost of the new shares instead.";
    let mut out = match ret {
        HelpReturn::Us(_) => us.to_string(),
        HelpReturn::Ca(_) => ca.to_string(),
        HelpReturn::CrossBorder => format!("{us}\n\n{ca}"),
    };
    match brokerage {
        Some(r) if r.wash_sale_count > 0 => out.push_str(&format!(
            "\n\nI found {} in your trades, worth {} in losses you can't claim yet.",
            r.wash_sale_count,
            dollars(r.total_disallowed_loss.cents)
        )),
        Some(r) => out.push_str(&format!(
            "\n\nI found none in your {} trades.",
            r.trades_processed
        )),
        None => out.push_str("\n\nUpload your brokerage CSV and TaxCraft will look for these."),
    }
    out
}

/// Answers on this device from fixed rules; no question or figure is ever sent anywhere.
pub fn answer_help(
    question: &str,
    ret: &HelpReturn,
    res: &TaxReturnResult,
    brokerage: Option<&BrokerageReport>,
) -> String {
    let q = question.to_lowercase();
    let words: Vec<&str> = q.split(|c: char| !c.is_alphanumeric()).collect();
    let has = |needles: &[&str]| {
        needles
            .iter()
            .any(|n| words.iter().any(|w| w.starts_with(n)))
    };

    if has(&[
        "file", "efile", "netfile", "mail", "submit", "send", "deadline", "due",
    ]) && !has(&["status"])
    {
        let due = match ret {
            HelpReturn::Us(_) => "Your US return is due April 15, 2027.",
            HelpReturn::Ca(_) => {
                "Your Canadian return is due April 30, 2027, or June 15 if you're self-employed. Anything you owe is due April 30 either way."
            }
            HelpReturn::CrossBorder => {
                "The US return is due April 15, 2027 and the Canadian one April 30, or June 15 if you're self-employed. Anything you owe Canada is due April 30 either way."
            }
        };
        return format!(
            "E-File is coming to TaxCraft in 2027. For your 2026 return, you file it yourself, online or on paper.\n\n{due}\n\nThe Review & File step has the full instructions, with links to the official forms and mailing addresses."
        );
    }
    if has(&[
        "wash",
        "superficial",
        "1099b",
        "t5008",
        "stock",
        "crypto",
        "shares",
    ]) {
        return answer_loss_rules(ret, brokerage);
    }
    if matches!(ret, HelpReturn::CrossBorder) {
        return "If you live in Canada, you report your income from everywhere to the CRA in Canadian dollars. US citizens also file a US return, no matter where they live.\n\nForeign tax credits stop most income being taxed twice: tax paid to one country lowers the tax on the same income in the other.\n\nThese returns get complicated, so have a cross-border accountant check yours.".into();
    }
    if has(&["compare", "province", "state", "move", "moving"]) {
        return answer_compare(ret);
    }
    if has(&["rrsp", "fhsa", "401", "ira", "retire", "pension"]) {
        let amount = amount_in(question);
        let wants_target = [
            "get back",
            "refund",
            "back",
            "how much should",
            "how much do i need",
            "to save",
        ]
        .iter()
        .any(|p| q.contains(p));
        return match amount {
            Some(target) if wants_target => answer_target_refund(ret, target),
            _ => answer_retirement(ret, amount.unwrap_or(5_000_00)),
        };
    }
    if has(&[
        "deduct",
        "expense",
        "write",
        "self",
        "equipment",
        "computer",
        "software",
        "office",
        "studio",
    ]) {
        return answer_deductions(ret);
    }
    if has(&[
        "why",
        "explain",
        "breakdown",
        "total",
        "marginal",
        "refund",
        "owe",
        "owing",
        "tax",
    ]) {
        return answer_why(res, matches!(ret, HelpReturn::Us(_)));
    }
    let list: Vec<String> = quick_questions(ret)
        .iter()
        .map(|s| format!("• {s}"))
        .collect();
    format!(
        "I can't answer that one yet. I can help with:\n\n{}\n\nFor anything else, use the Get help on GitHub link above.",
        list.join("\n")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ca(wages: i64) -> CaReturnInput2026 {
        CaReturnInput2026 {
            employment_t4_cents: wages * 100,
            ..crate::blank_ca()
        }
    }

    #[test]
    fn empty_return_gives_examples_instead_of_zero_savings() {
        let input = ca(0);
        let a = answer_help(
            "How much would $5,000 in my RRSP save?",
            &HelpReturn::Ca(&input),
            &calculate_ca_2026(&input),
            None,
        );
        assert!(
            a.contains("haven't entered any income") && a.contains("$80,000: about $"),
            "{a}"
        );
        assert!(!a.contains("about $0"), "{a}");
    }

    #[test]
    fn savings_match_the_tax_engine() {
        let input = ca(65_000);
        let (now, then) = ca_saving(&input, 5_000_00);
        let saved = now.total_tax.cents - then.total_tax.cents;
        assert!(saved > 500_00);
        let a = answer_help("rrsp", &HelpReturn::Ca(&input), &now, None);
        assert!(a.contains(&format!("by about {}.", dollars(saved))), "{a}");
    }

    #[test]
    fn target_refund_finds_the_contribution_that_reaches_it() {
        let q = "how much should I put in my rrsp to get back 5000";
        let input = CaReturnInput2026 {
            tax_withheld_cents: 15_000_00,
            ..ca(80_000)
        };
        let now = calculate_ca_2026(&input);
        assert!(now.refund_or_owing.cents < 5_000_00);
        let need = smallest_contribution(80_000_00, |c| {
            ca_saving(&input, c).1.refund_or_owing.cents >= 5_000_00
        })
        .unwrap();
        assert!(ca_saving(&input, need - 10_00).1.refund_or_owing.cents < 5_000_00);
        let a = answer_help(q, &HelpReturn::Ca(&input), &now, None);
        assert!(
            a.starts_with(&format!("Put about {} into your RRSP", dollars(need))),
            "{a}"
        );

        let empty = ca(0);
        let a = answer_help(q, &HelpReturn::Ca(&empty), &calculate_ca_2026(&empty), None);
        assert!(
            a.contains("I need your income") && a.contains("$80,000: about $"),
            "{a}"
        );
        println!("{a}");
    }

    #[test]
    fn reads_amounts_from_questions() {
        assert_eq!(amount_in("put $8,000 in my rrsp"), Some(8_000_00));
        assert_eq!(amount_in("does 5k in a 401(k) help"), Some(5_000_00));
        assert_eq!(amount_in("401k for 2026?"), None);
    }

    #[test]
    fn how_to_file_points_to_the_guide() {
        let i = ca(60_000);
        let res = calculate_ca_2026(&i);
        let ret = HelpReturn::Ca(&i);
        for q in [
            "how do I file this?",
            "where do I mail it",
            "when is it due",
        ] {
            assert!(
                answer_help(q, &ret, &res, None).contains("Review & File"),
                "{q}"
            );
        }
    }

    #[test]
    fn every_suggested_question_gets_a_real_answer() {
        let (c, blank) = (ca(65_000), ca(0));
        let us = crate::blank_us();
        for ret in [
            HelpReturn::Ca(&c),
            HelpReturn::Ca(&blank),
            HelpReturn::Us(&us),
            HelpReturn::CrossBorder,
        ] {
            for q in quick_questions(&ret) {
                let a = answer_help(q, &ret, &calculate_ca_2026(&c), None);
                assert!(!a.contains("can't answer that one"), "{q}: {a}");
            }
        }
    }

    #[test]
    fn formats_whole_dollars() {
        assert_eq!(
            (dollars(0), dollars(1_234_567_49), dollars(-900_50)),
            ("$0".into(), "$1,234,567".into(), "-$901".into())
        );
    }
}
