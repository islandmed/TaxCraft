//! Step-by-step instructions for filing a return yourself, since TaxCraft can't send it.
//!
//! Mailing addresses are linked, not copied, because the CRA and IRS change them from year to year.
//! Checked against canada.ca, irs.gov and revenuquebec.ca on December 30, 2026.

use crate::coverage::NO_WAGE_TAX_STATES;
use tc_rules::business_2026::BusinessEntityType;

pub type Link = (&'static str, &'static str);

#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub text: String,
    pub link: Option<Link>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Guide {
    pub title: &'static str,
    pub deadline: &'static str,
    /// Each way to file: its name and its steps.
    pub ways: Vec<(&'static str, Vec<Step>)>,
}

fn step(text: impl Into<String>) -> Step {
    Step {
        text: text.into(),
        link: None,
    }
}

fn linked(text: impl Into<String>, label: &'static str, url: &'static str) -> Step {
    Step {
        text: text.into(),
        link: Some((label, url)),
    }
}

pub fn canada(province_name: &str, quebec: bool, self_employed: bool) -> Guide {
    let mut online = vec![
        linked(
            "Pick a certified tax program. Several are free.",
            "See the CRA's list",
            "https://www.canada.ca/en/services/taxes/income-tax/personal-income-tax/how-file/tax-software/find-software.html",
        ),
        step(
            "Enter your slips and deductions there, using your TaxCraft PDF as a guide. If its result differs from TaxCraft's, find out why before you send it.",
        ),
        step(
            "Send it to the CRA with NETFILE from inside the program, and keep the confirmation number.",
        ),
    ];
    let mut paper = vec![
        linked(
            format!(
                "Get the 2026 income tax package for {province_name}, or wherever you lived on December 31, 2026. Don't use the 2025 forms."
            ),
            "Get the package",
            "https://www.canada.ca/en/revenue-agency/services/forms-publications/tax-packages-years/general-income-tax-benefit-package.html",
        ),
        step(if quebec {
            "Fill in the federal return and the schedules that apply to you. The line numbers in your TaxCraft PDF show where each amount goes."
        } else {
            "Fill in the federal return, Form 428 for your province or territory, and the schedules that apply to you. The line numbers in your TaxCraft PDF show where each amount goes."
        }),
        step(
            "Sign and date it. Add your schedules and anything the package tells you to include. Keep copies of everything for six years.",
        ),
        linked(
            "Mail it to the tax centre for where you live. The CRA only takes paper returns by mail, and they usually take up to 12 weeks.",
            "Find your mailing address",
            "https://www.canada.ca/en/revenue-agency/corporate/contact-information/where-mail-your-paper-t1-return.html",
        ),
    ];
    if quebec {
        online.push(step(
            "File your Quebec return (TP-1) too. Use a program that Revenu Québec has authorized.",
        ));
        paper.push(linked(
            "Mail your Quebec return (TP-1) separately, to Revenu Québec. Don't include your RL slips or receipts.",
            "Revenu Québec's instructions",
            "https://www.revenuquebec.ca/en/citizens/income-tax-return/filing-your-income-tax-return/filing-your-income-tax-return-by-mail/",
        ));
    }
    let pay = linked(
        "If you owe money, pay by April 30, 2027, even if you file later.",
        "Ways to pay the CRA",
        "https://www.canada.ca/en/revenue-agency/services/payments/payments-cra/individual-payments/make-payment.html",
    );
    online.push(pay.clone());
    paper.push(pay);
    Guide {
        title: "File in Canada",
        deadline: if self_employed {
            "Due June 15, 2027 because you're self-employed. Anything you owe is still due April 30, 2027."
        } else {
            "Due April 30, 2027."
        },
        ways: vec![("Online (fastest)", online), ("On paper", paper)],
    }
}

/// `states` holds each state's code and name.
pub fn united_states(states: &[(String, String)]) -> Guide {
    let mut online = vec![
        linked(
            "Start at IRS Free File, which opens in January. Guided software is free up to an income limit, and the fillable forms are free at any income.",
            "IRS Free File",
            "https://www.irs.gov/freefile",
        ),
        step(
            "Enter your slips and deductions there, using your TaxCraft PDF as a guide. If the result differs from TaxCraft's, find out why before you send it.",
        ),
        step("Send it, then wait for the email saying the IRS accepted it."),
    ];
    let mut paper = vec![
        linked(
            "Get the 2026 Form 1040 and the schedules that apply to you. Don't use the 2025 forms.",
            "IRS forms",
            "https://www.irs.gov/forms-instructions",
        ),
        step(
            "Copy your numbers in. The line numbers in your TaxCraft PDF show where each amount goes.",
        ),
        step(
            "Sign and date it. On a joint return, your spouse signs too. An unsigned return isn't valid.",
        ),
        step(
            "Attach your W-2s, and any 1099-R that shows tax withheld. Put the schedules behind Form 1040 in order of the \"Attachment Sequence No.\" in their top corner.",
        ),
        linked(
            "Mail it to the address for your state. The address is different if you enclose a payment. It counts as on time if it's postmarked by the due date.",
            "Find your mailing address",
            "https://www.irs.gov/filing/where-to-file-addresses-for-taxpayers-and-tax-professionals-filing-form-1040",
        ),
    ];
    let taxed: Vec<&str> = states
        .iter()
        .filter(|(code, _)| !NO_WAGE_TAX_STATES.contains(&code.as_str()))
        .map(|(_, name)| name.as_str())
        .collect();
    if !taxed.is_empty() {
        let state = linked(
            format!(
                "File your state return separately, with {}. States have their own forms, addresses and due dates.",
                taxed.join(" and ")
            ),
            "Find your state's tax office",
            "https://www.usa.gov/state-taxes",
        );
        online.push(state.clone());
        paper.push(state);
    }
    let money = linked(
        "If you owe money, pay by April 15, 2027, even if you get more time to file. If you're due a refund, add your bank details: the IRS has mostly stopped mailing checks.",
        "Pay the IRS",
        "https://www.irs.gov/payments",
    );
    online.push(money.clone());
    paper.push(money);
    Guide {
        title: "File in the United States",
        deadline: "Due April 15, 2027.",
        ways: vec![("Online (fastest)", online), ("On paper", paper)],
    }
}

pub fn corporation(entity: BusinessEntityType) -> Guide {
    match entity {
        BusinessEntityType::CaCorpT2 => Guide {
            title: "File your corporation's T2",
            deadline: "Due six months after your corporation's year end. Any tax is due sooner.",
            ways: vec![(
                "Online only",
                vec![
                    linked(
                        "Most corporations have to file the T2 electronically. The CRA charges $1,000 for filing on paper when you shouldn't.",
                        "The CRA's T2 rules",
                        "https://www.canada.ca/en/revenue-agency/services/tax/businesses/topics/corporations/corporation-income-tax-return.html",
                    ),
                    step(
                        "Use certified T2 software or an accountant. Bring your TaxCraft PDF as a starting point.",
                    ),
                ],
            )],
        },
        us => {
            let s_corp = us == BusinessEntityType::UsSCorp1120S;
            Guide {
                title: if s_corp {
                    "File your S corporation's 1120-S"
                } else {
                    "File your corporation's 1120"
                },
                deadline: if s_corp {
                    "Due March 15, 2027 for a calendar year."
                } else {
                    "Due April 15, 2027 for a calendar year."
                },
                ways: vec![(
                    "How to file",
                    vec![
                        linked(
                            "Use business tax software or an accountant that files electronically. Bring your TaxCraft PDF as a starting point.",
                            "Business e-file",
                            "https://www.irs.gov/e-file-providers/e-file-for-business-and-self-employed-taxpayers",
                        ),
                        step(if s_corp {
                            "Give every owner their Schedule K-1 by the same date. They need it for their own return."
                        } else {
                            "Check whether your state wants its own corporate return."
                        }),
                    ],
                )],
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(g: &Guide) -> String {
        g.ways
            .iter()
            .flat_map(|(_, s)| s)
            .map(|s| s.text.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn quebec_gets_two_returns_and_no_form_428() {
        let qc = text(&canada("Quebec", true, false));
        assert!(qc.contains("TP-1") && !qc.contains("Form 428"));
        let bc = text(&canada("British Columbia", false, false));
        assert!(bc.contains("Form 428") && !bc.contains("TP-1"));
    }

    #[test]
    fn self_employed_canadians_still_pay_in_april() {
        let g = canada("Ontario", false, true);
        assert!(g.deadline.contains("June 15") && g.deadline.contains("April 30"));
    }

    #[test]
    fn state_return_only_where_wages_are_taxed() {
        let s = |c: &str, n: &str| (c.to_string(), n.to_string());
        assert!(!text(&united_states(&[s("WA", "Washington")])).contains("state return"));
        let two = text(&united_states(&[s("TX", "Texas"), s("CA", "California")]));
        assert!(two.contains("with California.") && !two.contains("Texas"));
    }

    #[test]
    fn links_are_official() {
        let mut guides = vec![
            canada("Quebec", true, false),
            united_states(&[("CA".into(), "California".into())]),
        ];
        for e in [
            BusinessEntityType::CaCorpT2,
            BusinessEntityType::UsCCorp1120,
            BusinessEntityType::UsSCorp1120S,
        ] {
            guides.push(corporation(e));
        }
        for (_, url) in guides
            .iter()
            .flat_map(|g| &g.ways)
            .flat_map(|(_, s)| s)
            .filter_map(|s| s.link)
        {
            assert!(
                [
                    "https://www.canada.ca/",
                    "https://www.irs.gov/",
                    "https://www.usa.gov/",
                    "https://www.revenuquebec.ca/"
                ]
                .iter()
                .any(|p| url.starts_with(p)),
                "{url}"
            );
        }
    }
}
