use crate::us_2026::UsFilingStatus;
use serde::{Deserialize, Serialize};
use tc_core::{Bracket, Currency, LineItem, Money, eval_brackets};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum StateResidencyKind {
    /// Moved into or out of this state during 2026 (income split between states)
    PartYear,
    /// Lived in home state, worked / commuted / earned rental or LLC income here
    #[default]
    NonResident,
}

impl StateResidencyKind {
    pub fn label(self) -> &'static str {
        match self {
            StateResidencyKind::PartYear => "Part-Year Resident (Moved)",
            StateResidencyKind::NonResident => "Non-Resident (Work / Source)",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AdditionalStateFiling {
    pub state_code: String,
    pub residency: StateResidencyKind,
    /// Income sourced / earned in this state during 2026 (cents)
    pub sourced_income_cents: i64,
    /// State income tax withheld on W-2/1099 for this state (cents)
    pub state_withheld_cents: i64,
}

#[derive(Debug, Clone)]
pub struct StateTaxOutput {
    pub supported: bool,
    pub state_code: String,
    pub state_name: &'static str,
    pub tax: Money,
    pub marginal_rate_bps: i64,
    pub line: Option<LineItem>,
    pub note: String,
}

#[derive(Debug, Clone)]
pub struct MultiStateOutput {
    pub home_state_name: &'static str,
    pub total_state_tax: Money,
    pub total_ostc_credit: Money,
    pub total_state_withheld: Money,
    pub combined_marginal_bps: i64,
    pub jurisdiction_label: String,
    pub lines: Vec<LineItem>,
    pub notes: Vec<String>,
}

/// All 50 US states + District of Columbia — 100% free ($0 state add-on fees).
pub const SUPPORTED_US_STATES: &[(&str, &str)] = &[
    ("AL", "Alabama"),
    ("AK", "Alaska (0%)"),
    ("AZ", "Arizona (2.5%)"),
    ("AR", "Arkansas"),
    ("CA", "California"),
    ("CO", "Colorado (4.4%)"),
    ("CT", "Connecticut"),
    ("DE", "Delaware"),
    ("DC", "District of Columbia"),
    ("FL", "Florida (0%)"),
    ("GA", "Georgia (4.99%)"),
    ("HI", "Hawaii"),
    ("ID", "Idaho (5.3%)"),
    ("IL", "Illinois (4.95%)"),
    ("IN", "Indiana (2.95%)"),
    ("IA", "Iowa (3.8%)"),
    ("KS", "Kansas"),
    ("KY", "Kentucky (3.5%)"),
    ("LA", "Louisiana (3.0%)"),
    ("ME", "Maine"),
    ("MD", "Maryland"),
    ("MA", "Massachusetts (5.0%)"),
    ("MI", "Michigan (4.25%)"),
    ("MN", "Minnesota"),
    ("MS", "Mississippi (4.0%)"),
    ("MO", "Missouri"),
    ("MT", "Montana"),
    ("NE", "Nebraska"),
    ("NV", "Nevada (0%)"),
    ("NH", "New Hampshire (0%)"),
    ("NJ", "New Jersey"),
    ("NM", "New Mexico"),
    ("NY", "New York"),
    ("NC", "North Carolina (3.99%)"),
    ("ND", "North Dakota"),
    ("OH", "Ohio"),
    ("OK", "Oklahoma"),
    ("OR", "Oregon"),
    ("PA", "Pennsylvania (3.07%)"),
    ("RI", "Rhode Island"),
    ("SC", "South Carolina"),
    ("SD", "South Dakota (0%)"),
    ("TN", "Tennessee (0%)"),
    ("TX", "Texas (0%)"),
    ("UT", "Utah (4.45%)"),
    ("VT", "Vermont"),
    ("VA", "Virginia"),
    ("WA", "Washington (0%)"),
    ("WV", "West Virginia"),
    ("WI", "Wisconsin"),
    ("WY", "Wyoming (0%)"),
];

pub fn state_name_for_code(code: &str) -> &'static str {
    let up = code.trim().to_uppercase();
    for (c, label) in SUPPORTED_US_STATES {
        if *c == up {
            // Return clean state name without "(0%)" suffix when possible
            return match *c {
                "AL" => "Alabama",
                "AK" => "Alaska",
                "AZ" => "Arizona",
                "AR" => "Arkansas",
                "CA" => "California",
                "CO" => "Colorado",
                "CT" => "Connecticut",
                "DE" => "Delaware",
                "DC" => "District of Columbia",
                "FL" => "Florida",
                "GA" => "Georgia",
                "HI" => "Hawaii",
                "ID" => "Idaho",
                "IL" => "Illinois",
                "IN" => "Indiana",
                "IA" => "Iowa",
                "KS" => "Kansas",
                "KY" => "Kentucky",
                "LA" => "Louisiana",
                "ME" => "Maine",
                "MD" => "Maryland",
                "MA" => "Massachusetts",
                "MI" => "Michigan",
                "MN" => "Minnesota",
                "MS" => "Mississippi",
                "MO" => "Missouri",
                "MT" => "Montana",
                "NE" => "Nebraska",
                "NV" => "Nevada",
                "NH" => "New Hampshire",
                "NJ" => "New Jersey",
                "NM" => "New Mexico",
                "NY" => "New York",
                "NC" => "North Carolina",
                "ND" => "North Dakota",
                "OH" => "Ohio",
                "OK" => "Oklahoma",
                "OR" => "Oregon",
                "PA" => "Pennsylvania",
                "RI" => "Rhode Island",
                "SC" => "South Carolina",
                "SD" => "South Dakota",
                "TN" => "Tennessee",
                "TX" => "Texas",
                "UT" => "Utah",
                "VT" => "Vermont",
                "VA" => "Virginia",
                "WA" => "Washington",
                "WV" => "West Virginia",
                "WI" => "Wisconsin",
                "WY" => "Wyoming",
                _ => label,
            };
        }
    }
    "Federal Only"
}

/// What a state return needs from the federal one. All amounts in cents.
#[derive(Debug, Clone, Default)]
pub struct StateInput {
    pub status: UsFilingStatus,
    /// Form 1040 line 11, and line 15
    pub agi: i64,
    pub federal_taxable: i64,
    /// Income before any adjustments, without Social Security
    pub total_income: i64,
    /// The part of Social Security the federal return taxes
    pub taxable_social_security: i64,
    pub pension: i64,
    pub wages: i64,
    pub business_profit: i64,
    /// Long-term gains after losses
    pub long_term_gains: i64,
    /// Federal income tax after credits
    pub federal_income_tax: i64,
    /// Federal deductions that came off after line 11
    pub federal_deduction: i64,
    pub overtime_deduction: i64,
    pub tips_deduction: i64,
    /// Tips, overtime, car loan interest and the senior deduction together
    pub schedule_1a: i64,
    /// Medical, mortgage interest and charity; no state allows its own income tax
    pub itemized_without_salt: i64,
    pub itemized_on_federal: bool,
    pub children: i64,
    pub other_dependents: i64,
    pub age_65: bool,
    pub spouse_65: bool,
    pub blind: bool,
    pub spouse_blind: bool,
    pub claimed_as_dependent: bool,
}

/// States with no tax on wages.
pub const NO_WAGE_TAX_STATES: [&str; 9] = ["AK", "FL", "NV", "NH", "SD", "TN", "TX", "WA", "WY"];

/// States whose 2026 figures couldn't all be confirmed with the state itself.
pub const UNCONFIRMED_STATES: [&str; 5] = ["ID", "LA", "MD", "NM", "UT"];

/// States where many people also owe a city, county or school district income tax.
pub fn local_tax_hint(code: &str) -> Option<&'static str> {
    Some(match code {
        "MD" => "every Maryland resident also owes county tax of 2.25% to 3.3%",
        "IN" => "every Indiana county also charges its own income tax",
        "NY" => "New York City and Yonkers residents owe city tax too",
        "OH" => "most Ohio cities and some school districts charge their own income tax",
        "PA" => "most Pennsylvania towns charge their own earned income tax",
        "KY" => "many Kentucky counties and cities charge their own tax on pay",
        "MI" => "Detroit and some other Michigan cities charge their own income tax",
        "MO" => "Kansas City and St. Louis charge a 1% earnings tax",
        "DE" => "Wilmington charges its own tax on pay",
        "AL" => "some Alabama cities charge their own tax on pay",
        "OR" => "Portland-area residents and transit districts can have extra taxes",
        _ => return None,
    })
}

const TOP: i64 = i64::MAX;
type Rates = &'static [(i64, i64)];

/// Everything that makes up one state's answer, in cents.
struct Worked {
    form: &'static str,
    source: &'static str,
    /// Income the state starts from, before its own deductions
    income: i64,
    deductions: i64,
    rates: Vec<Bracket>,
    /// Added to the bracket tax: surcharges, and tax on income kept out of the brackets
    extra: i64,
    credits: i64,
}

fn rates(table: Rates) -> Vec<Bracket> {
    table
        .iter()
        .map(|&(up_to, rate_bps)| Bracket {
            up_to_dollars: (up_to != TOP).then_some(up_to),
            rate_bps,
        })
        .collect()
}

/// Thousandths of a percent, for the odd rates some states shrink deductions by.
fn fine(cents: i64, thousandths: i64) -> i64 {
    Money::from_cents(cents, Currency::USD)
        .mul_ratio(thousandths, 100_000)
        .cents
}

fn doubled(table: Rates) -> Vec<Bracket> {
    scaled(table, 2, 1)
}

fn scaled(table: Rates, num: i64, den: i64) -> Vec<Bracket> {
    let mut out = rates(table);
    for b in &mut out {
        b.up_to_dollars = b.up_to_dollars.map(|d| d * num / den);
    }
    out
}

/// `bps` of a cents amount, rounded.
fn pct(cents: i64, bps: i64) -> i64 {
    Money::from_cents(cents, Currency::USD).mul_bps(bps).cents
}

/// How many whole or part steps `cents` is above `over_dollars`.
fn steps(cents: i64, over_dollars: i64, step_dollars: i64) -> i64 {
    let over = (cents - over_dollars * 100).max(0);
    let step = step_dollars * 100;
    over / step + (over % step != 0) as i64
}

/// `amount` shrinking evenly to nothing between two incomes (dollars).
fn fade(amount: i64, income: i64, from: i64, to: i64) -> i64 {
    let left = (to * 100 - income).clamp(0, (to - from) * 100);
    Money::from_cents(amount, Currency::USD)
        .mul_ratio(left, (to - from) * 100)
        .cents
}

fn flat(rate_bps: i64) -> Vec<Bracket> {
    vec![Bracket {
        up_to_dollars: None,
        rate_bps,
    }]
}

fn work_out(code: &str, i: &StateInput) -> Option<Worked> {
    use UsFilingStatus as F;
    let joint = i.status == F::MarriedFilingJointly;
    let widowed = i.status == F::QualifyingSurvivingSpouse;
    let couple = joint || widowed;
    let head = i.status == F::HeadOfHousehold;
    let separate = i.status == F::MarriedFilingSeparately;
    // Whole dollars by filing status: single, joint, head of household, separate
    let by = |single: i64, both: i64, hoh: i64, sep: i64| -> i64 {
        if couple {
            both
        } else if head {
            hoh
        } else if separate {
            sep
        } else {
            single
        }
    };
    let table = |single: Rates, both: Rates, hoh: Rates| {
        rates(if couple {
            both
        } else if head {
            hoh
        } else {
            single
        })
    };
    let people = if i.claimed_as_dependent {
        0
    } else {
        1 + joint as i64
    };
    let kids = i.children + i.other_dependents;
    let aged = i.age_65 as i64 + (joint && i.spouse_65) as i64;
    let blind = i.blind as i64 + (joint && i.spouse_blind) as i64;
    let agi = i.agi;
    let ss = i.taxable_social_security;
    // Most states leave Social Security out
    let income = (agi - ss).max(0);
    let gains = i.long_term_gains.max(0);
    let itemized = i.itemized_without_salt;
    // Some states let you itemize on your own; others only if you did on the federal return
    let best = |standard: i64| (standard * 100).max(itemized);
    let same_choice = |standard: i64| {
        if i.itemized_on_federal {
            best(standard)
        } else {
            standard * 100
        }
    };
    let federal_standard = by(16_100, 32_200, 24_150, 16_100);
    let w = |form, source, income: i64, deductions: i64, rates| Worked {
        form,
        source,
        income,
        deductions,
        rates,
        extra: 0,
        credits: 0,
    };

    Some(match code {
        "AL" => {
            let n = |from: i64, step: i64| {
                let over = agi - from * 100;
                if over < 0 { 0 } else { over / (step * 100) + 1 }
            };
            let standard = if couple {
                (8_500 - 175 * n(26_000, 500)).max(5_000)
            } else if separate {
                (4_250 - 88 * n(13_000, 250)).max(2_500)
            } else if head {
                (5_200 - 135 * n(26_000, 500)).max(2_500)
            } else {
                (3_000 - 25 * n(26_000, 500)).max(2_500)
            };
            let per_child = match agi {
                ..=50_000_00 => 1_000,
                ..=100_000_00 => 500,
                _ => 300,
            };
            let exempt = by(1_500, 3_000, 3_000, 1_500) + per_child * kids;
            let t: Rates = &[(500, 200), (3_000, 400), (TOP, 500)];
            w(
                "Form 40",
                "Alabama Form 40 booklet",
                income,
                best(standard) + i.federal_income_tax.max(0) + exempt * 100,
                if couple { doubled(t) } else { rates(t) },
            )
        }
        "AZ" => {
            let over = steps(agi, by(200_000, 400_000, 200_000, 200_000), 1_000);
            let credit = (i.children * 100 + i.other_dependents * 25) * 100;
            Worked {
                credits: pct(credit, (10_000 - over * 500).max(0)),
                ..w(
                    "Form 140",
                    "Arizona 2026 Form 140ES",
                    income,
                    best(federal_standard) + aged * 2_100_00,
                    flat(250),
                )
            }
        }
        "AR" => {
            let base = income - gains / 2;
            let deductions = best(by(2_470, 4_940, 2_470, 2_470));
            let net = (base - deductions).max(0);
            // Above $94,700 the lower brackets are taken back over about $3,100
            let back = if net > 94_700_00 {
                289_30 * (net - 94_700_00).min(3_100_00) / 3_100_00
            } else {
                0
            };
            Worked {
                extra: back,
                credits: (people + kids + aged + blind + head as i64) * 29_00,
                ..w(
                    "Form AR1000F",
                    "Arkansas 2026 tables, with the May 2026 cut to 3.7%",
                    base,
                    deductions,
                    rates(&[
                        (5_599, 0),
                        (11_199, 200),
                        (15_999, 300),
                        (26_399, 340),
                        (TOP, 370),
                    ]),
                )
            }
        }
        "CA" => {
            let single: Rates = &[
                (11_456, 100),
                (27_157, 200),
                (42_861, 400),
                (59_498, 600),
                (75_197, 800),
                (384_109, 930),
                (460_927, 1_030),
                (768_213, 1_130),
                (TOP, 1_230),
            ];
            let hoh: Rates = &[
                (22_927, 100),
                (54_316, 200),
                (70_018, 400),
                (86_654, 600),
                (102_356, 800),
                (522_385, 930),
                (626_864, 1_030),
                (1_044_771, 1_130),
                (TOP, 1_230),
            ];
            let both: Rates = &[
                (22_912, 100),
                (54_314, 200),
                (85_722, 400),
                (118_996, 600),
                (150_394, 800),
                (768_218, 930),
                (921_854, 1_030),
                (1_536_426, 1_130),
                (TOP, 1_230),
            ];
            let deductions = best(by(5_900, 11_800, 11_800, 5_900));
            let own = if widowed && people > 0 { 2 } else { people };
            Worked {
                extra: pct((income - deductions - 1_000_000_00).max(0), 100),
                credits: ((own + aged + blind) * 158 + kids * 491) * 100,
                ..w(
                    "Form 540",
                    "California FTB 2026 tax rate schedules",
                    income,
                    deductions,
                    table(single, both, hoh),
                )
            }
        }
        "CO" => {
            let ss_free = aged > 0 || agi <= by(75_000, 95_000, 75_000, 75_000) * 100;
            w(
                "Form DR 0104",
                "Colorado Form DR 0104",
                (i.federal_taxable + i.overtime_deduction - if ss_free { ss } else { 0 }).max(0),
                0,
                flat(440),
            )
        }
        "CT" => return Some(connecticut(i)),
        "DE" => {
            let pension = i
                .pension
                .min(aged.max(1) * if aged > 0 { 12_500_00 } else { 2_000_00 });
            Worked {
                credits: (people + kids + aged) * 110_00,
                ..w(
                    "Form PIT-RES",
                    "Delaware 2026 estimated tax worksheet",
                    income - pension,
                    best(by(3_250, 6_500, 3_250, 3_250) + 2_500 * (aged + blind)),
                    rates(&[
                        (2_000, 0),
                        (5_000, 220),
                        (10_000, 390),
                        (20_000, 480),
                        (25_000, 520),
                        (60_000, 555),
                        (TOP, 660),
                    ]),
                )
            }
        }
        "DC" => {
            let each = if couple || separate { 1_650 } else { 2_050 };
            w(
                "Form D-40",
                "DC Office of Tax and Revenue 2026 notice",
                income,
                same_choice(by(15_000, 30_000, 22_500, 15_000) + each * (aged + blind))
                    + i.schedule_1a,
                rates(&[
                    (10_000, 400),
                    (40_000, 600),
                    (60_000, 650),
                    (250_000, 850),
                    (500_000, 925),
                    (1_000_000, 975),
                    (TOP, 1_075),
                ]),
            )
        }
        "GA" => {
            let retired = i.pension.min(aged * 65_000_00);
            w(
                "Form 500",
                "Georgia House Bill 463 (2026)",
                income - retired,
                same_choice(by(15_000, 30_000, 15_000, 15_000))
                    + kids * 5_000_00
                    + i.tips_deduction.min(1_750_00)
                    + i.overtime_deduction.min(1_750_00),
                flat(499),
            )
        }
        "HI" => {
            let t: Rates = &[
                (9_600, 140),
                (14_400, 320),
                (19_200, 550),
                (24_000, 640),
                (36_000, 680),
                (48_000, 720),
                (125_000, 760),
                (175_000, 790),
                (225_000, 825),
                (275_000, 900),
                (325_000, 1_000),
                (TOP, 1_100),
            ];
            w(
                "Form N-11",
                "Hawaii Tax Rate Schedules, Form N-11",
                income - i.pension,
                best(by(8_000, 16_000, 12_000, 8_000)) + (people + kids + aged) * 1_144_00,
                if couple {
                    doubled(t)
                } else if head {
                    scaled(t, 3, 2)
                } else {
                    rates(t)
                },
            )
        }
        "ID" => Worked {
            credits: (people + kids) * 155_00,
            ..w(
                "Form 40",
                "Idaho Form 40, using 2025's rate and brackets",
                income,
                best(federal_standard),
                rates(if couple || head {
                    &[(9_622, 0), (TOP, 530)]
                } else {
                    &[(4_811, 0), (TOP, 530)]
                }),
            )
        },
        "IL" => {
            let exempt = if agi > by(250_000, 500_000, 250_000, 250_000) * 100 {
                0
            } else {
                (people + kids) * 2_925_00 + (aged + blind) * 1_000_00
            };
            w(
                "Form IL-1040",
                "Illinois Department of Revenue 2026 figures",
                income - i.pension,
                exempt,
                flat(495),
            )
        }
        "IN" => w(
            "Form IT-40",
            "Indiana Form IT-40",
            income,
            (people + kids + aged + blind) * 1_000_00 + i.children * 1_500_00,
            flat(295),
        ),
        "IA" => Worked {
            credits: ((people + kids + head as i64) * 40 + (aged + blind) * 20) * 100,
            ..w(
                "Form IA 1040",
                "Iowa 2026 income tax rate",
                (i.federal_taxable - ss - if aged > 0 { i.pension } else { 0 }).max(0),
                0,
                flat(380),
            )
        },
        "KS" => {
            let t: Rates = &[(23_000, 520), (TOP, 558)];
            let exempt = by(9_160, 18_320, 9_160 + 2_320, 9_160) + 2_320 * kids;
            w(
                "Form K-40",
                "Kansas 2026 Form K-40 booklet",
                income,
                best(by(3_605, 8_240, 6_180, 4_120)) + exempt * 100,
                if couple { doubled(t) } else { rates(t) },
            )
        }
        "KY" => w(
            "Form 740",
            "Kentucky 2026 standard deduction",
            income - i.pension.min((1 + joint as i64) * 31_110_00),
            best(3_360),
            flat(350),
        ),
        "LA" => w(
            "Form IT-540",
            "Louisiana Form IT-540",
            income - i.pension.min(aged * 12_000_00),
            by(12_875, 25_750, 25_750, 12_875) * 100,
            flat(300),
        ),
        "ME" => {
            let each = if couple || separate { 1_650 } else { 2_050 };
            let deductions =
                same_choice(by(15_700, 31_400, 23_550, 15_700) + each * (aged + blind))
                    + people * 5_300_00;
            Worked {
                extra: pct(
                    (income - deductions - by(1_000_000, 1_500_000, 1_500_000, 750_000) * 100)
                        .max(0),
                    200,
                ),
                credits: kids * 305_00,
                ..w(
                    "Form 1040ME",
                    "Maine 2026 rate schedules, revised May 2026",
                    income,
                    deductions,
                    table(
                        &[(27_400, 580), (64_850, 675), (TOP, 715)],
                        &[(54_850, 580), (129_750, 675), (TOP, 715)],
                        &[(41_100, 580), (97_300, 675), (TOP, 715)],
                    ),
                )
            }
        }
        "MD" => {
            let shift = if couple || head { 50_000_00 } else { 0 };
            let each = match agi - shift {
                ..=100_000_00 => 3_200,
                ..=125_000_00 => 1_600,
                ..=150_000_00 => 800,
                _ => 0,
            };
            w(
                "Form 502",
                "Maryland 2026 withholding guide",
                income,
                same_choice(by(3_400, 6_800, 6_800, 3_400))
                    + (people + kids) * each * 100
                    + (aged + blind) * 1_000_00,
                if couple || head {
                    rates(&[
                        (1_000, 200),
                        (2_000, 300),
                        (3_000, 400),
                        (150_000, 475),
                        (175_000, 500),
                        (225_000, 525),
                        (300_000, 550),
                        (600_000, 575),
                        (1_200_000, 625),
                        (TOP, 650),
                    ])
                } else {
                    rates(&[
                        (1_000, 200),
                        (2_000, 300),
                        (3_000, 400),
                        (100_000, 475),
                        (125_000, 500),
                        (150_000, 525),
                        (250_000, 550),
                        (500_000, 575),
                        (1_000_000, 625),
                        (TOP, 650),
                    ])
                },
            )
        }
        "MA" => {
            // Up to $2,000 of Social Security and Medicare tax comes off pay
            let payroll = pct(i.wages, 765).min(2_000_00);
            w(
                "Form 1",
                "Massachusetts 2026 rates and exemptions",
                income - payroll,
                (by(4_400, 8_800, 6_800, 4_400) + kids * 1_000 + aged * 700 + blind * 2_200) * 100,
                rates(&[(1_107_750, 500), (TOP, 900)]),
            )
        }
        "MI" => w(
            "Form MI-1040",
            "Michigan 2026 withholding guide",
            income,
            (people + kids) * 5_900_00,
            flat(425),
        ),
        "MN" => {
            let limit = if separate { 122_200_00 } else { 244_400_00 };
            let standard = by(15_300, 30_600, 23_000, 15_300) * 100;
            let full = standard.max(itemized);
            let cut = if agi >= 1_107_750_00 {
                pct(full, 8_000)
            } else {
                pct((agi - limit).max(0), 300).min(pct(full, 8_000))
            };
            let over = steps(
                agi,
                by(244_500, 366_700, 305_600, 183_350),
                if separate { 1_250 } else { 2_500 },
            );
            let exempt = pct(kids * 5_300_00, (10_000 - over * 200).max(0));
            w(
                "Form M1",
                "Minnesota 2026 Form M1 instructions",
                income,
                full - cut + exempt,
                if separate {
                    rates(&[(24_350, 535), (96_740, 680), (168_965, 785), (TOP, 985)])
                } else {
                    table(
                        &[(33_310, 535), (109_430, 680), (203_150, 785), (TOP, 985)],
                        &[(48_700, 535), (193_480, 680), (337_930, 785), (TOP, 985)],
                        &[(41_010, 535), (164_800, 680), (270_060, 785), (TOP, 985)],
                    )
                },
            )
        }
        "MS" => {
            // Head of family's $9,500 already counts the first dependent
            let extra_kids = if head { (kids - 1).max(0) } else { kids };
            w(
                "Form 80-105",
                "Mississippi 2026 withholding tables",
                income - i.pension,
                best(by(2_300, 4_600, 3_400, 2_300))
                    + (by(6_000, 12_000, 9_500, 6_000) + (extra_kids + aged + blind) * 1_500) * 100,
                rates(&[(10_000, 0), (TOP, 400)]),
            )
        }
        "MO" => {
            let share = match agi {
                ..=25_000_00 => 3_500,
                ..=50_000_00 => 2_500,
                ..=100_000_00 => 1_500,
                ..=125_000_00 => 500,
                _ => 0,
            };
            let federal = pct(i.federal_income_tax.max(0), share).min(if joint {
                10_000_00
            } else {
                5_000_00
            });
            let each = if couple || separate { 1_650 } else { 2_050 };
            let more = if head || widowed { 1_400_00 } else { 0 };
            w(
                "Form MO-1040",
                "Missouri 2026 rate chart",
                income - gains,
                same_choice(federal_standard + each * (aged + blind)) + federal + more,
                rates(&[
                    (1_348, 0),
                    (2_696, 200),
                    (4_044, 250),
                    (5_392, 300),
                    (6_740, 350),
                    (8_088, 400),
                    (9_436, 450),
                    (TOP, 470),
                ]),
            )
        }
        "MT" => {
            let edge = by(47_500, 95_000, 71_250, 47_500);
            let taxed_gains = gains.min(i.federal_taxable);
            let ordinary = i.federal_taxable - taxed_gains;
            let low = (edge * 100 - ordinary).clamp(0, taxed_gains);
            Worked {
                extra: pct(low, 300) + pct(taxed_gains - low, 410),
                ..w(
                    "Form 2",
                    "Montana 2026 withholding and tax tables",
                    ordinary,
                    0,
                    vec![
                        Bracket {
                            up_to_dollars: Some(edge),
                            rate_bps: 470,
                        },
                        Bracket {
                            up_to_dollars: None,
                            rate_bps: 565,
                        },
                    ],
                )
            }
        }
        "NE" => Worked {
            credits: (people + kids) * 176_00,
            ..w(
                "Form 1040N",
                "Nebraska 2026 Form 1040N tax tables",
                income,
                same_choice(by(8_850, 17_700, 12_950, 8_850)),
                table(
                    &[(4_130, 246), (24_760, 351), (TOP, 455)],
                    &[(8_250, 246), (49_530, 351), (TOP, 455)],
                    &[(7_710, 246), (39_600, 351), (TOP, 455)],
                ),
            )
        },
        "NJ" => {
            // New Jersey has no deduction for IRAs, student loans or half of self-employment tax
            let gross = i.total_income.max(0);
            let single: Rates = &[
                (20_000, 140),
                (35_000, 175),
                (40_000, 350),
                (75_000, 553),
                (500_000, 637),
                (1_000_000, 897),
                (TOP, 1_075),
            ];
            let both: Rates = &[
                (20_000, 140),
                (50_000, 175),
                (70_000, 245),
                (80_000, 350),
                (150_000, 553),
                (500_000, 637),
                (1_000_000, 897),
                (TOP, 1_075),
            ];
            let exempt = if gross <= by(10_000, 20_000, 20_000, 10_000) * 100 {
                gross
            } else {
                // Everyone keeps their own exemption here, even on a parent's return
                (1 + joint as i64 + aged + blind) * 1_000_00 + kids * 1_500_00
            };
            let taxable = (gross - exempt).max(0);
            // The 5.525% rate doesn't fit in whole basis points: 5.53% less 0.005%
            let (from, to) = if couple || head {
                (80_000_00, 150_000_00)
            } else {
                (40_000_00, 75_000_00)
            };
            let slice = (taxable.min(to) - from).max(0);
            Worked {
                extra: -((slice + 10_000) / 20_000),
                ..w(
                    "Form NJ-1040",
                    "New Jersey 2026 Form NJ-1040 rate tables",
                    gross,
                    exempt,
                    table(single, both, both),
                )
            }
        }
        "NM" => {
            let single: Rates = &[
                (5_500, 150),
                (16_500, 320),
                (33_500, 430),
                (66_500, 470),
                (210_000, 490),
                (TOP, 590),
            ];
            let both: Rates = &[
                (8_000, 150),
                (25_000, 320),
                (50_000, 430),
                (100_000, 470),
                (315_000, 490),
                (TOP, 590),
            ];
            let ss_free = agi <= by(100_000, 150_000, 150_000, 75_000) * 100;
            w(
                "Form PIT-1",
                "New Mexico Form PIT-1",
                if ss_free { income } else { agi },
                same_choice(federal_standard),
                if separate {
                    scaled(both, 1, 2)
                } else {
                    table(single, both, both)
                },
            )
        }
        "NY" => return Some(new_york(i)),
        "NC" => {
            let brackets = if couple {
                [40, 60, 80, 100, 120, 140]
            } else if head {
                [30, 45, 60, 75, 90, 105]
            } else {
                [20, 30, 40, 50, 60, 70]
            };
            let per_child = brackets
                .iter()
                .position(|b| agi <= b * 1_000_00)
                .map_or(0, |n| 3_000 - 500 * n as i64);
            w(
                "Form D-400",
                "North Carolina 2026 tax rate and standard deduction",
                income,
                best(by(12_750, 25_500, 19_125, 12_750)) + i.children * per_child * 100,
                flat(399),
            )
        }
        "ND" => {
            let taxed_gains = gains.min(i.federal_taxable);
            w(
                "Form ND-1",
                "North Dakota 2026 tax rate schedules",
                (i.federal_taxable - ss - pct(taxed_gains, 4_000)).max(0),
                0,
                if separate {
                    rates(&[(41_400, 0), (152_425, 195), (TOP, 250)])
                } else {
                    table(
                        &[(49_575, 0), (250_400, 195), (TOP, 250)],
                        &[(82_800, 0), (304_850, 195), (TOP, 250)],
                        &[(66_400, 0), (277_600, 195), (TOP, 250)],
                    )
                },
            )
        }
        "OH" => {
            let business = i.business_profit.max(0);
            let exempt_business = business.min(if separate { 125_000_00 } else { 250_000_00 });
            let magi = income;
            let each = match magi {
                ..=40_000_00 => 2_400,
                ..=80_000_00 => 2_150,
                ..500_000_00 => 1_900,
                _ => 0,
            };
            let exempt = (people + kids) * each * 100;
            let other = income - business;
            let taxable = (other - exempt).max(0);
            let start = if taxable > 26_050_00 { 332_00 } else { 0 };
            let credit = if magi - exempt < 30_000_00 {
                (people + kids) * 20_00
            } else {
                0
            };
            Worked {
                extra: start + pct(business - exempt_business, 300),
                credits: credit,
                ..w(
                    "Form IT 1040",
                    "Ohio 2026 IT 1040 instructions",
                    other,
                    exempt,
                    rates(&[(26_050, 0), (TOP, 275)]),
                )
            }
        }
        "OK" => {
            let t: Rates = &[(3_750, 0), (4_900, 250), (7_200, 350), (TOP, 450)];
            w(
                "Form 511",
                "Oklahoma 2026 Form 511 packet",
                income - i.pension.min((1 + joint as i64) * 10_000_00),
                same_choice(by(6_350, 12_700, 9_350, 6_350)) + (people + kids + blind) * 1_000_00,
                if couple || head { doubled(t) } else { rates(t) },
            )
        }
        "OR" => {
            let t: Rates = &[(4_550, 475), (11_400, 675), (125_000, 875), (TOP, 990)];
            // The federal tax subtraction drops in steps at high incomes
            let scale = if couple || head { 2 } else { 1 };
            let drop = steps(agi + 1, 125_000 * scale, 5_000 * scale).min(5);
            let mut cap = 8_750_00 * (5 - drop) / 5;
            if separate {
                cap /= 2;
            }
            let extra = if couple || separate { 1_000 } else { 1_200 };
            let credit = if agi > by(100_000, 200_000, 200_000, 100_000) * 100 {
                0
            } else {
                (people + kids) * 260_00
            };
            Worked {
                credits: credit,
                ..w(
                    "Form OR-40",
                    "Oregon 2026 Form OR-ESTIMATE instructions",
                    income - i.federal_income_tax.clamp(0, cap),
                    best(by(2_900, 5_800, 4_650, 2_900) + extra * (aged + blind)),
                    if couple || head { doubled(t) } else { rates(t) },
                )
            }
        }
        "PA" => w(
            "Form PA-40",
            "Pennsylvania 3.07% flat rate",
            i.total_income - i.pension,
            0,
            flat(307),
        ),
        "RI" => {
            // Above about $261,000 the deduction and exemptions go away in fifths
            let gone = steps(agi, 261_000, 7_450).min(5);
            let ss_free = aged > 0 && agi <= by(107_000, 133_750, 107_000, 107_000) * 100;
            let full = by(11_200, 22_400, 16_800, 11_200) + (people + kids) * 5_250;
            w(
                "Form RI-1040",
                "Rhode Island 2026 inflation adjustments",
                if ss_free { income } else { agi },
                full * 100 * (5 - gone) / 5,
                rates(&[(82_050, 375), (186_450, 475), (TOP, 599)]),
            )
        }
        "SC" => {
            let full = by(15_000, 30_000, 22_500, 15_000) * 100;
            let deduction = fade(
                full,
                agi,
                by(40_000, 80_000, 60_000, 40_000),
                by(95_000, 190_000, 142_500, 95_000),
            ) / 10_00
                * 10_00;
            w(
                "Form SC1040",
                "South Carolina Act from House Bill 4216 (2026)",
                income - pct(gains, 4_400),
                deduction + kids * 5_040_00,
                rates(&[(30_000, 199), (TOP, 521)]),
            )
        }
        "UT" => {
            let base = (i.federal_deduction + kids * 2_111_00).max(0);
            let over = (agi - by(18_696, 37_392, 28_045, 18_696) * 100).max(0);
            Worked {
                credits: (pct(base, 600) - pct(over, 130)).max(0),
                ..w("Form TC-40", "Utah Form TC-40", agi, 0, flat(445))
            }
        }
        "VT" => {
            let ss_free = agi <= by(55_000, 70_000, 55_000, 55_000) * 100;
            let base = if ss_free { income } else { agi };
            let deductions = (by(7_850, 15_700, 11_800, 7_850)
                + 1_300 * (aged + blind)
                + 5_400 * (people + kids))
                * 100;
            let brackets = if separate {
                rates(&[(42_350, 335), (102_375, 660), (156_025, 760), (TOP, 875)])
            } else {
                table(
                    &[(50_750, 335), (122_850, 660), (256_300, 760), (TOP, 875)],
                    &[(84_700, 335), (204_750, 660), (312_050, 760), (TOP, 875)],
                    &[(68_000, 335), (175_500, 660), (284_150, 760), (TOP, 875)],
                )
            };
            // At least 3% of federal income once it passes $150,000
            let least = if agi > 150_000_00 { pct(agi, 300) } else { 0 };
            let tax = tax_on(base - deductions, &brackets);
            Worked {
                extra: (least - tax).max(0),
                ..w(
                    "Form IN-111",
                    "Vermont 2026 Form IN-114 rate schedules",
                    base,
                    deductions,
                    brackets,
                )
            }
        }
        "VA" => {
            let over = (income - by(50_000, 75_000, 50_000, 75_000) * 100).max(0);
            let age = (aged * 12_000_00 - over).max(0);
            w(
                "Form 760",
                "Virginia 2026 Form 760ES",
                income,
                same_choice(by(8_750, 17_500, 8_750, 8_750))
                    + ((people + kids) * 930 + (aged + blind) * 800) * 100
                    + age,
                rates(&[(3_000, 200), (5_000, 300), (17_000, 500), (TOP, 575)]),
            )
        }
        "WV" => {
            let t: Rates = &[
                (10_000, 211),
                (25_000, 281),
                (40_000, 316),
                (60_000, 422),
                (TOP, 458),
            ];
            w(
                "Form IT-140",
                "West Virginia 2026 rate schedules",
                income,
                (people + kids) * 2_000_00,
                if separate { scaled(t, 1, 2) } else { rates(t) },
            )
        }
        "WI" => {
            let single = |agi: i64| 13_960_00 - pct((agi - 20_120_00).max(0), 1_200);
            let base = income - pct(gains, 3_000);
            let standard = if couple {
                25_840_00 - fine((base - 29_040_00).max(0), 19_778)
            } else if separate {
                12_280_00 - fine((base - 13_780_00).max(0), 19_778)
            } else if head {
                (18_030_00 - fine((base - 20_120_00).max(0), 22_515)).max(single(base))
            } else {
                single(base)
            };
            w(
                "Form 1",
                "Wisconsin 2026 Form 1-ES instructions",
                base,
                standard.max(0) + ((people + kids) * 700 + aged * 250) * 100,
                if separate {
                    rates(&[(10_080, 350), (34_630, 440), (221_820, 530), (TOP, 765)])
                } else {
                    table(
                        &[(15_110, 350), (51_950, 440), (332_720, 530), (TOP, 765)],
                        &[(20_150, 350), (69_260, 440), (443_630, 530), (TOP, 765)],
                        &[(15_110, 350), (51_950, 440), (332_720, 530), (TOP, 765)],
                    )
                },
            )
        }
        _ => return None,
    })
}

fn tax_on(cents: i64, brackets: &[Bracket]) -> i64 {
    eval_brackets(Money::from_cents(cents.max(0), Currency::USD), brackets)
        .tax
        .cents
}

/// Connecticut works from tables A to E: an exemption that shrinks with income, two
/// add-backs for higher incomes, then a credit for lower ones.
fn connecticut(i: &StateInput) -> Worked {
    use UsFilingStatus as F;
    let ss_line = match i.status {
        F::Single | F::MarriedFilingSeparately => 75_000_00,
        _ => 100_000_00,
    };
    let agi = if i.agi < ss_line {
        i.agi - i.taxable_social_security
    } else {
        i.agi
    }
    .max(0);
    // (exemption, where it starts to shrink)
    // (add-back per step, over, step size, most), and three recapture steps the same way
    // Credit: where 75%, 35%, 15% and 10% end
    let (exemption, add_back, recapture, credit, brackets) = match i.status {
        F::MarriedFilingJointly | F::QualifyingSurvivingSpouse => (
            (24_000, 48_000),
            (50, 100_500, 5_000, 500),
            [
                (50, 210_000, 10_000, 500),
                (180, 400_000, 10_000, 5_400),
                (100, 1_000_000, 10_000, 900),
            ],
            [30_000, 40_000, 50_000, 96_000],
            scaled(CT_SINGLE, 2, 1),
        ),
        F::HeadOfHousehold => (
            (19_000, 38_000),
            (40, 78_500, 4_000, 400),
            [
                (40, 168_000, 8_000, 400),
                (140, 320_000, 8_000, 4_200),
                (80, 800_000, 8_000, 720),
            ],
            [24_000, 34_000, 44_000, 74_000],
            scaled(CT_SINGLE, 8, 5),
        ),
        other => {
            let separate = other == F::MarriedFilingSeparately;
            (
                if separate {
                    (12_000, 24_000)
                } else {
                    (15_000, 30_000)
                },
                if separate {
                    (25, 50_250, 2_500, 250)
                } else {
                    (25, 56_500, 5_000, 250)
                },
                [
                    (25, 105_000, 5_000, 250),
                    (90, 200_000, 5_000, 2_700),
                    (50, 500_000, 5_000, 450),
                ],
                if separate {
                    [15_000, 20_000, 25_000, 48_000]
                } else {
                    [18_800, 25_000, 31_300, 60_000]
                },
                rates(CT_SINGLE),
            )
        }
    };
    let shrunk = if agi < exemption.1 * 100 {
        0
    } else {
        (agi - exemption.1 * 100) / 1_000_00 + 1
    };
    let exempt = (exemption.0 - shrunk * 1_000).max(0) * 100;
    let climb = |(per, over, step, most): (i64, i64, i64, i64)| {
        (steps(agi, over, step) * per).min(most) * 100
    };
    let extra = climb(add_back) + recapture.into_iter().map(climb).sum::<i64>();
    let past = |edge: i64| steps(agi, edge, 500);
    let [a, b, c, d] = credit;
    let share = if agi <= a * 100 {
        75
    } else if agi <= b * 100 {
        (75 - 5 * past(a)).max(35)
    } else if agi <= c * 100 {
        (35 - 5 * past(b)).max(15)
    } else if agi <= d * 100 {
        (15 - past(c)).max(10)
    } else {
        (10 - past(d)).max(0)
    };
    let before = tax_on(agi - exempt, &brackets) + extra;
    Worked {
        form: "Form CT-1040",
        source: "Connecticut Tax Calculation Schedule, tables A to E",
        income: agi,
        deductions: exempt,
        rates: brackets,
        extra,
        credits: pct(before, share * 100),
    }
}

const CT_SINGLE: Rates = &[
    (10_000, 200),
    (50_000, 450),
    (100_000, 550),
    (200_000, 600),
    (250_000, 650),
    (500_000, 690),
    (TOP, 699),
];

/// New York takes back the benefit of its lower brackets as income passes $107,650.
fn new_york(i: &StateInput) -> Worked {
    use UsFilingStatus as F;
    let couple = matches!(
        i.status,
        F::MarriedFilingJointly | F::QualifyingSurvivingSpouse
    );
    let head = i.status == F::HeadOfHousehold;
    let agi = (i.agi - i.taxable_social_security).max(0);
    let kids = i.children + i.other_dependents;
    let standard = if i.claimed_as_dependent {
        3_100_00
    } else if couple {
        16_050_00
    } else if head {
        11_200_00
    } else {
        8_000_00
    };
    let deductions = standard.max(i.itemized_without_salt) + kids * 1_000_00;
    let taxable = (agi - deductions).max(0);
    // Edges of the 5.9% to 9.65% brackets, the flat rate used below the first one, and
    // the worksheets' (starts above, recapture base, incremental benefit)
    type Sheets = [(i64, i64, i64); 3];
    let (table, flat_bps, sheets): (Rates, i64, Sheets) = if couple {
        (
            &[
                (17_150, 390),
                (23_600, 440),
                (27_900, 515),
                (161_550, 540),
                (323_200, 590),
                (2_155_350, 685),
                (5_000_000, 965),
                (25_000_000, 1_030),
                (TOP, 1_090),
            ],
            540,
            [
                (323_200, 1_140, 3_071),
                (2_155_350, 4_211, 60_350),
                (5_000_000, 64_561, 32_500),
            ],
        )
    } else if head {
        (
            &[
                (12_800, 390),
                (17_650, 440),
                (20_900, 515),
                (107_650, 540),
                (269_300, 590),
                (1_616_450, 685),
                (5_000_000, 965),
                (25_000_000, 1_030),
                (TOP, 1_090),
            ],
            590,
            [
                (269_300, 787, 2_559),
                (1_616_450, 3_346, 45_260),
                (5_000_000, 48_606, 32_500),
            ],
        )
    } else {
        (
            &[
                (8_500, 390),
                (11_700, 440),
                (13_900, 515),
                (80_650, 540),
                (215_400, 590),
                (1_077_550, 685),
                (5_000_000, 965),
                (25_000_000, 1_030),
                (TOP, 1_090),
            ],
            590,
            [
                (215_400, 567, 2_047),
                (1_077_550, 2_614, 30_172),
                (5_000_000, 32_786, 32_500),
            ],
        )
    };
    let brackets = rates(table);
    let tax = tax_on(taxable, &brackets);
    let phase = |over: i64, amount: i64| {
        let into = (agi - over * 100).clamp(0, 50_000_00);
        Money::from_cents(amount, Currency::USD)
            .mul_ratio(into, 50_000_00)
            .cents
    };
    let extra = if agi <= 107_650_00 {
        0
    } else if agi > 25_000_000_00 {
        pct(taxable, 1_090) - tax
    } else if let Some((over, base, more)) =
        sheets.iter().rev().find(|s| taxable > s.0 * 100).copied()
    {
        base * 100 + phase(over, more * 100)
    } else if couple && taxable > 161_550_00 {
        333_00 + phase(161_550, 807_00)
    } else {
        phase(107_650, (pct(taxable, flat_bps) - tax).max(0))
    };
    let household = if i.claimed_as_dependent {
        0
    } else if couple || head {
        // (income up to, credit for one, more for each other person)
        let size = 1 + (i.status == F::MarriedFilingJointly) as i64 + kids;
        [
            (5_000, 90, 15),
            (6_000, 75, 15),
            (7_000, 65, 15),
            (20_000, 60, 15),
            (22_000, 60, 10),
            (25_000, 50, 10),
            (28_000, 40, 5),
            (32_000, 20, 5),
        ]
        .into_iter()
        .find(|r| agi <= r.0 * 100)
        .map_or(0, |r| r.1 + r.2 * (size - 1))
    } else {
        [
            (5_000, 75),
            (6_000, 60),
            (7_000, 50),
            (20_000, 45),
            (25_000, 40),
            (28_000, 20),
        ]
        .into_iter()
        .find(|r| agi <= r.0 * 100)
        .map_or(0, |r| r.1)
    };
    Worked {
        form: "Form IT-201",
        source: "New York 2026 Form IT-2105-I",
        income: agi,
        deductions,
        rates: brackets,
        extra,
        credits: household * 100,
    }
}

pub fn calculate_us_state_2026(state_code: &str, input: &StateInput) -> StateTaxOutput {
    let st = state_code.trim().to_uppercase();
    let name = state_name_for_code(&st);
    let usd = |cents: i64| Money::from_cents(cents, Currency::USD);
    if NO_WAGE_TAX_STATES.contains(&st.as_str()) {
        // Washington taxes only large long-term gains
        let taxed = if st == "WA" {
            (input.long_term_gains - 278_000_00).max(0)
        } else {
            0
        };
        let tax = usd(pct(taxed, 700) + pct((taxed - 1_000_000_00).max(0), 200));
        return StateTaxOutput {
            supported: true,
            line: (taxed > 0).then(|| LineItem {
                id: "state.wa.tax".into(),
                form: "WA Capital Gains".into(),
                line_ref: "State Tax".into(),
                label: "Washington capital gains tax".into(),
                amount: tax,
                formula: format!(
                    "7% of long-term gains over $278,000 ({}), and 2% more over $1,000,000 of that",
                    usd(taxed)
                ),
                citation: "Washington capital gains excise tax".into(),
                inputs: vec![],
            }),
            marginal_rate_bps: 0,
            tax,
            note: format!("{name} has no tax on wages."),
            state_name: name,
            state_code: st,
        };
    }
    let Some(s) = work_out(&st, input) else {
        return StateTaxOutput {
            supported: false,
            state_code: st,
            state_name: "Federal Only",
            tax: usd(0),
            marginal_rate_bps: 0,
            line: None,
            note: "Federal return only.".into(),
        };
    };
    let taxable = usd((s.income - s.deductions).max(0));
    let ev = eval_brackets(taxable, &s.rates);
    let before = usd((ev.tax.cents + s.extra).max(0));
    let tax = before.sub(usd(s.credits)).max_zero();
    let mut formula = if s.deductions > 0 {
        format!(
            "Income {} - deductions and exemptions {} = taxable {taxable}. ",
            usd(s.income.max(0)),
            usd(s.deductions)
        )
    } else {
        format!("Taxable income {taxable}. ")
    };
    formula += &ev.breakdown;
    // New Jersey's odd half-cent rate is a rounding matter, not a separate tax
    if s.extra > 0 {
        formula += &format!(" + other state amounts {}", usd(s.extra));
    }
    if s.credits > 0 {
        formula += &format!(" - credits {}", usd(s.credits));
    }
    StateTaxOutput {
        supported: true,
        tax,
        marginal_rate_bps: if tax.cents > 0 {
            ev.marginal_rate_bps
        } else {
            0
        },
        line: Some(LineItem {
            id: format!("state.{}.tax", st.to_lowercase()),
            form: format!("{st} {}", s.form),
            line_ref: "State Tax".into(),
            label: format!("{name} state income tax"),
            amount: tax,
            formula,
            citation: s.source.into(),
            inputs: vec![format!("state_taxable = {taxable}")],
        }),
        note: format!(
            "{name} tax covers the main income tax. {name}'s own credits and any local income tax aren't included."
        ),
        state_name: name,
        state_code: st,
    }
}

/// Evaluates Home State + any Additional Part-Year / Non-Resident States,
/// including automatic Resident Other-State Tax Credit (OSTC) to eliminate double state taxation.
pub fn calculate_us_multistate_2026(
    home_state_code: &str,
    home_state_withheld_cents: i64,
    additional_states: &[AdditionalStateFiling],
    input: &StateInput,
) -> MultiStateOutput {
    let federal_agi = Money::from_cents(input.agi, Currency::USD);
    let home_code = home_state_code.trim().to_uppercase();
    let home_full = calculate_us_state_2026(&home_code, input);
    let home_withheld = Money::from_cents(home_state_withheld_cents.max(0), Currency::USD);

    // Filter out empty or duplicate-of-home entries
    let active_extras: Vec<&AdditionalStateFiling> = additional_states
        .iter()
        .filter(|s| {
            let c = s.state_code.trim().to_uppercase();
            !c.is_empty() && c != home_code
        })
        .collect();

    if active_extras.is_empty() {
        let mut lines = Vec::new();
        if let Some(l) = home_full.line {
            lines.push(l);
        }
        return MultiStateOutput {
            home_state_name: home_full.state_name,
            total_state_tax: home_full.tax,
            total_ostc_credit: Money::zero(Currency::USD),
            total_state_withheld: home_withheld,
            combined_marginal_bps: home_full.marginal_rate_bps,
            jurisdiction_label: home_full.state_name.to_string(),
            lines,
            notes: vec![home_full.note],
        };
    }

    let agi_cents = federal_agi.cents.max(1);
    let mut lines = Vec::new();
    let mut notes = Vec::new();
    let mut extra_tax_total = Money::zero(Currency::USD);
    let mut ostc_total = Money::zero(Currency::USD);
    let mut total_withheld = home_withheld;
    let mut part_year_away_cents: i64 = 0;
    let mut state_codes_used = vec![home_code.clone()];
    let mut max_marginal = home_full.marginal_rate_bps;

    // 1. Compute Part-Year away income first so home state isn't taxed on income earned while resident elsewhere
    for s in &active_extras {
        if s.residency == StateResidencyKind::PartYear {
            part_year_away_cents =
                part_year_away_cents.saturating_add(s.sourced_income_cents.max(0));
        }
    }
    let home_ratio_num = (agi_cents - part_year_away_cents).clamp(0, agi_cents);
    let home_tax_before_ostc = if part_year_away_cents > 0 {
        home_full.tax.mul_ratio(home_ratio_num, agi_cents)
    } else {
        home_full.tax
    };

    // 2. Evaluate each additional state return + OSTC (for Non-Resident double-taxed slices)
    for (idx, s) in active_extras.iter().enumerate() {
        let sc = s.state_code.trim().to_uppercase();
        let st_full = calculate_us_state_2026(&sc, input);
        let sourced = Money::from_cents(s.sourced_income_cents.max(0), Currency::USD);
        let ratio_num = sourced.cents.min(agi_cents);
        let st_tax = if federal_agi.cents > 0 && ratio_num > 0 {
            st_full.tax.mul_ratio(ratio_num, agi_cents)
        } else {
            Money::zero(Currency::USD)
        };
        let st_withheld = Money::from_cents(s.state_withheld_cents.max(0), Currency::USD);
        total_withheld = total_withheld.add(st_withheld);
        extra_tax_total = extra_tax_total.add(st_tax);
        if st_full.marginal_rate_bps > max_marginal {
            max_marginal = st_full.marginal_rate_bps;
        }
        if !state_codes_used.contains(&sc) {
            state_codes_used.push(sc.clone());
        }

        let share_pct = (ratio_num as f64 / agi_cents as f64) * 100.0;
        lines.push(LineItem {
            id: format!("state.extra.{}.{}", idx, sc.to_lowercase()),
            form: format!(
                "{sc} {}",
                if s.residency == StateResidencyKind::PartYear {
                    "Part-Year"
                } else {
                    "Non-Resident"
                }
            ),
            line_ref: "Apportioned".into(),
            label: format!("{} ({}) state tax", st_full.state_name, s.residency.label()),
            amount: st_tax,
            formula: format!(
                "{share_pct:.1}% income share ({sourced} / {federal_agi}) * full-year {sc} tax {}",
                st_full.tax
            ),
            citation: format!(
                "2026 {} Multi-State Apportionment Schedule",
                st_full.state_name
            ),
            inputs: vec![
                format!("sourced_income = {sourced}"),
                format!("state_withheld = {st_withheld}"),
            ],
        });

        // Non-Resident double-tax protection: Home Resident State Other-State Tax Credit (OSTC)
        if s.residency == StateResidencyKind::NonResident
            && home_tax_before_ostc.cents > 0
            && st_tax.cents > 0
        {
            let home_tax_on_slice = home_full.tax.mul_ratio(ratio_num, agi_cents);
            let credit = st_tax.min(home_tax_on_slice);
            ostc_total = ostc_total.add(credit);
        }
    }

    ostc_total = ostc_total.min(home_tax_before_ostc);
    let net_home_tax = home_tax_before_ostc.sub(ostc_total).max_zero();

    // Prepend Home State line & OSTC credit line so the schedule reads top-down cleanly
    let mut ordered_lines = Vec::new();
    if home_full.tax.cents > 0 || part_year_away_cents > 0 {
        let home_share_pct = (home_ratio_num as f64 / agi_cents as f64) * 100.0;
        ordered_lines.push(LineItem {
            id: format!("state.home.{}", home_code.to_lowercase()),
            form: format!("{home_code} Resident"),
            line_ref: if part_year_away_cents > 0 { "Part-Year" } else { "Resident" }.into(),
            label: format!("{} home state tax (after OSTC)", home_full.state_name),
            amount: net_home_tax,
            formula: if part_year_away_cents > 0 {
                format!(
                    "{home_share_pct:.1}% resident share * full {} = {home_tax_before_ostc} - OSTC {ostc_total}",
                    home_full.tax
                )
            } else {
                format!("Full resident tax {home_tax_before_ostc} - Other-State Tax Credit {ostc_total}")
            },
            citation: format!("2026 {} Resident / Part-Year Return", home_full.state_name),
            inputs: vec![
                format!("home_before_ostc = {home_tax_before_ostc}"),
                format!("ostc_credit = {ostc_total}"),
            ],
        });
    }
    if ostc_total.cents > 0 {
        ordered_lines.push(LineItem {
            id: "state.ostc".into(),
            form: format!("{home_code} Credit"),
            line_ref: "OSTC".into(),
            label: format!(
                "{} Credit for Taxes Paid to Other States",
                home_full.state_name
            ),
            amount: ostc_total,
            formula: "min(non-resident state tax paid, home state tax on same income slice)".into(),
            citation: "Resident State Other-State Tax Credit (Double-Tax Shield)".into(),
            inputs: vec![format!("ostc = {ostc_total}")],
        });
    }
    ordered_lines.extend(lines);

    let total_state_tax = net_home_tax.add(extra_tax_total);
    notes.push(format!(
        "Multi-State return active ({}) — all extra states calculated at $0.",
        state_codes_used.join(" + ")
    ));
    if ostc_total.cents > 0 {
        notes.push(format!(
            "Other-State Tax Credit automatically shielded {ostc_total} from double state taxation."
        ));
    }

    MultiStateOutput {
        home_state_name: home_full.state_name,
        total_state_tax,
        total_ostc_credit: ostc_total,
        total_state_withheld: total_withheld,
        combined_marginal_bps: max_marginal,
        jurisdiction_label: format!("{} (Multi-State)", state_codes_used.join("+")),
        lines: ordered_lines,
        notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use UsFilingStatus::{
        HeadOfHousehold as Hoh, MarriedFilingJointly as Mfj, MarriedFilingSeparately as Mfs, Single,
    };

    /// Someone with only wages and the federal standard deduction.
    fn wages(status: UsFilingStatus, dollars: i64) -> StateInput {
        let standard = match status {
            Mfj => 32_200,
            Hoh => 24_150,
            _ => 16_100,
        };
        StateInput {
            status,
            agi: dollars * 100,
            total_income: dollars * 100,
            wages: dollars * 100,
            federal_taxable: (dollars - standard).max(0) * 100,
            federal_deduction: standard * 100,
            ..Default::default()
        }
    }

    fn tax(code: &str, input: &StateInput) -> i64 {
        calculate_us_state_2026(code, input).tax.cents
    }

    /// Worked by hand from each state's 2026 schedule.
    #[test]
    fn single_worker_on_60_000() {
        let mut wrong = Vec::new();
        for (code, expected) in [
            // 60,000 - 2,500 - 1,500 = 56,000: 10 + 100 + 5% of 53,000 (no federal tax given)
            ("AL", 2_760_00),
            // 43,900 at 2.5%
            ("AZ", 1_097_50),
            // 57,530: 112 + 144 + 353.60 + 3.7% of 31,131 = 1,151.85, less 29
            ("AR", 1_732_45),
            // 54,100: 114.56 + 314.02 + 628.16 + 6% of 11,239 = 674.34, less 158
            ("CA", 1_573_08),
            // 43,900 at 4.4%
            ("CO", 1_931_60),
            // No exemption: 2,000 + 5.5% of 10,000 = 2,550, + 25 add-back, less 10%
            ("CT", 2_317_50),
            // 56,750: 66 + 195 + 480 + 260 + 5.55% of 31,750 = 1,762.13, less 110
            ("DE", 2_653_13),
            // 45,000: 400 + 1,800 + 325
            ("DC", 2_525_00),
            // 45,000 at 4.99%
            ("GA", 2_245_50),
            // 50,856: 134.40+153.60+264+307.20+816+864 = 2,539.20, + 7.6% of 2,856
            ("HI", 2_756_26),
            // 57,075 at 4.95%
            ("IL", 2_825_21),
            // 59,000 at 2.95%
            ("IN", 1_740_50),
            // 43,900 at 3.8% = 1,668.20, less 40
            ("IA", 1_628_20),
            // 47,235: 1,196 + 5.58% of 24,235
            ("KS", 2_548_31),
            // 56,640 at 3.5%
            ("KY", 1_982_40),
            // 39,000: 5.8% of 27,400 + 6.75% of 11,600
            ("ME", 2_372_20),
            // 60,000 - 2,000 payroll - 4,400 = 53,600 at 5%
            ("MA", 2_680_00),
            // 54,100 at 4.25%
            ("MI", 2_299_25),
            // 44,700: 1,782.09 + 6.8% of 11,390 (1,782.085)
            ("MN", 2_556_61),
            // 51,700 less the first 10,000, at 4%
            ("MS", 1_668_00),
            // 43,900: 26.96+33.70+40.44+47.18+53.92+60.66 = 262.86, + 4.7% of 34,464
            ("MO", 1_882_67),
            // 43,900 at 4.7%
            ("MT", 2_063_30),
            // 51,150: 101.60 + 724.11 + 4.55% of 26,390 = 1,200.75, less 176
            ("NE", 1_850_46),
            // 59,000: 280 + 262.50 + 175 + 5.525% of 19,000 = 1,049.75
            ("NJ", 1_767_25),
            // 52,000: 331.50 + 140.80 + 113.30 + 5.4% of 38,100
            ("NY", 2_643_00),
            // 47,250 at 3.99%
            ("NC", 1_885_28),
            // 43,900 is under the first 49,575
            ("ND", 0),
            // 57,850: 332 + 2.75% of 31,800
            ("OH", 1_206_50),
            // 52,650: 28.75 + 80.50 + 4.5% of 45,450
            ("OK", 2_154_50),
            // 57,100: 216.13 + 462.38 + 8.75% of 45,700 = 3,998.75, less 260
            ("OR", 4_417_26),
            ("PA", 1_842_00),
            // 43,550 at 3.75%
            ("RI", 1_633_13),
            // Deduction 15,000 x 35/55 = 9,545, down to 9,540: 50,460 at 5.21% less 966
            ("SC", 1_662_97),
            // 46,750 at 3.35%
            ("VT", 1_566_13),
            // 50,320: 60 + 60 + 600 + 5.75% of 33,320
            ("VA", 2_635_90),
            // 58,000: 211 + 421.50 + 474 + 4.22% of 18,000
            ("WV", 1_866_10),
            // Deduction 13,960 - 12% of 39,880 = 9,174.40; less 700 = 50,125.60:
            // 528.85 + 4.4% of 35,015.60
            ("WI", 2_069_54),
        ] {
            let got = tax(code, &wages(Single, 60_000));
            if (got - expected).abs() > 100 {
                wrong.push(format!("{code}: worked by hand {expected}, got {got}"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// A couple on $120,000 with two children.
    #[test]
    fn family_on_120_000() {
        let mut family = wages(Mfj, 120_000);
        family.children = 2;
        let mut wrong = Vec::new();
        for (code, expected) in [
            // 108,200: 229.12 + 628.04 + 1,256.32 + 6% of 22,478 = 1,348.68, less 316 and 982
            ("CA", 2_164_16),
            // 101,950: 668.85 + 283.80 + 221.45 + 5.4% of 74,050 = 5,172.80, plus the
            // recapture: 5.4% of 101,950 is 5,505.30, 332.50 more, times 12,350/50,000
            ("NY", 5_254_93),
            // 115,000: 280+525+490+350 = 1,645, + 5.525% of 35,000
            ("NJ", 3_578_75),
            // 80,000 at 4.99%
            ("GA", 3_992_00),
            // 108,300 at 4.95%
            ("IL", 5_360_85),
            // 94,500 at 3.99%, after 2 x 1,000 for the children: 92,500
            ("NC", 3_690_75),
            // 87,800 at 2.5% less 200
            ("AZ", 1_995_00),
            // 120,000 - 30,600 - 10,600 = 78,800: 2,605.45 + 6.8% of 30,100
            ("MN", 4_652_25),
            // Deduction 30,000 x 70/110 = 19,090; less 10,080 = 90,830 at 5.21% less 966
            ("SC", 3_766_24),
            // 1,900 each over $80,000 of income. 112,400: 332 + 2.75% of 86,350
            ("OH", 2_706_63),
        ] {
            let got = tax(code, &family);
            if (got - expected).abs() > 100 {
                wrong.push(format!("{code}: worked by hand {expected}, got {got}"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn high_incomes_lose_the_lower_brackets() {
        // New York over the first recapture range: everything at 5.9%
        let ny = wages(Single, 200_000);
        assert_eq!(tax("NY", &ny), 192_000_00 * 59 / 1_000);
        // Connecticut single at $600,000: no exemption or credit
        // 31,250 + 6.99% of 100,000 + 250 + 250 + 2,700 + 450
        assert_eq!(tax("CT", &wages(Single, 600_000)), 41_890_00);
        // Massachusetts: 4% more above $1,107,750
        assert_eq!(tax("MA", &wages(Single, 1_114_150)), 1_107_750_00 * 5 / 100);
        // California: 1% more above $1,000,000 of taxable income
        let ca = |d| tax("CA", &wages(Single, d));
        assert_eq!(ca(1_205_900) - ca(1_105_900), 13_300_00);
    }

    #[test]
    fn filing_status_changes_the_brackets() {
        for code in ["CA", "CT", "HI", "ME", "MN", "NE", "NY", "OR", "VT"] {
            let [single, head, joint] = [Single, Hoh, Mfj].map(|s| tax(code, &wages(s, 90_000)));
            assert!(
                single > head && head > joint,
                "{code}: {single} {head} {joint}"
            );
        }
        // Half of a couple's income on a separate return comes to half of a couple's tax
        for code in ["ND", "MT", "VT", "HI", "CA", "OK", "VA"] {
            let half = tax(code, &wages(Mfs, 120_000)) * 2;
            let joint = tax(code, &wages(Mfj, 240_000));
            let near = if code == "VA" { 400_00 } else { 100 };
            assert!((half - joint).abs() <= near, "{code}: {half} {joint}");
        }
    }

    #[test]
    fn social_security_is_left_out_where_the_state_says_so() {
        let mut i = wages(Single, 60_000);
        i.age_65 = true;
        let without = tax("NY", &i);
        i.agi += 20_000_00;
        i.taxable_social_security = 20_000_00;
        assert_eq!(tax("NY", &i), without);
        assert_eq!(
            tax("CT", &{
                let mut c = i.clone();
                c.agi = 70_000_00;
                c
            }),
            {
                let mut c = i.clone();
                c.agi = 50_000_00;
                c.taxable_social_security = 0;
                tax("CT", &c)
            }
        );
    }

    #[test]
    fn long_term_gains_rules() {
        // Washington: 7% over $278,000
        let mut i = wages(Single, 400_000);
        i.long_term_gains = 378_000_00;
        assert_eq!(tax("WA", &i), 7_000_00);
        assert_eq!(tax("TX", &i), 0);
        // Montana: 22,000 of other income leaves 25,500 of gains at 3%, the rest at 4.1%
        let i = StateInput {
            agi: 88_100_00,
            federal_taxable: 72_000_00,
            long_term_gains: 50_000_00,
            ..Default::default()
        };
        assert_eq!(tax("MT", &i), 1_034_00 + 765_00 + 1_004_50);
    }

    #[test]
    fn every_state_rises_with_income_and_never_goes_negative() {
        assert_eq!(SUPPORTED_US_STATES.len(), 51);
        for (code, _) in SUPPORTED_US_STATES {
            for status in [Single, Mfj, Hoh, Mfs] {
                let mut last = 0;
                for thousands in [0, 5, 10, 20, 35, 50, 80, 120, 200, 400, 900, 2_000, 30_000] {
                    let out = calculate_us_state_2026(code, &wages(status, thousands * 1_000));
                    assert!(out.supported, "{code}");
                    assert!(out.tax.cents >= last, "{code} {status:?} {thousands}k");
                    assert!(out.tax.cents <= thousands * 1_000_00 * 14 / 100, "{code}");
                    last = out.tax.cents;
                }
            }
        }
    }

    #[test]
    fn working_in_another_state_is_not_taxed_twice() {
        let extra = vec![AdditionalStateFiling {
            state_code: "NY".into(),
            residency: StateResidencyKind::NonResident,
            sourced_income_cents: 100_000_00,
            state_withheld_cents: 5_000_00,
        }];
        let i = wages(Single, 100_000);
        let res = calculate_us_multistate_2026("NJ", 0, &extra, &i);
        assert!(res.total_ostc_credit.cents > 0);
        assert_eq!(res.total_state_tax.cents, tax("NJ", &i).max(tax("NY", &i)));
    }

    #[test]
    fn moving_mid_year_splits_the_tax() {
        let extra = vec![AdditionalStateFiling {
            state_code: "CA".into(),
            residency: StateResidencyKind::PartYear,
            sourced_income_cents: 50_000_00,
            state_withheld_cents: 2_500_00,
        }];
        let i = wages(Single, 100_000);
        let res = calculate_us_multistate_2026("WA", 0, &extra, &i);
        assert!((res.total_state_tax.cents - tax("CA", &i) / 2).abs() <= 1);
    }
}
