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
    ("GA", "Georgia (5.19%)"),
    ("HI", "Hawaii"),
    ("ID", "Idaho (5.7%)"),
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
    ("UT", "Utah (4.55%)"),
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

// --- 2026 Progressive State Rate Schedules (Single baseline; MFJ doubles brackets where statutory) ---

const AL_2026: &[Bracket] = &[
    Bracket {
        up_to_dollars: Some(500),
        rate_bps: 200,
    },
    Bracket {
        up_to_dollars: Some(3_000),
        rate_bps: 400,
    },
    Bracket {
        up_to_dollars: None,
        rate_bps: 500,
    },
];

const AR_2026: &[Bracket] = &[
    Bracket {
        up_to_dollars: Some(5_300),
        rate_bps: 200,
    },
    Bracket {
        up_to_dollars: Some(10_600),
        rate_bps: 300,
    },
    Bracket {
        up_to_dollars: None,
        rate_bps: 390,
    },
];

const CA_2026: &[Bracket] = &[
    Bracket {
        up_to_dollars: Some(10_756),
        rate_bps: 100,
    },
    Bracket {
        up_to_dollars: Some(25_499),
        rate_bps: 200,
    },
    Bracket {
        up_to_dollars: Some(40_245),
        rate_bps: 400,
    },
    Bracket {
        up_to_dollars: Some(55_866),
        rate_bps: 600,
    },
    Bracket {
        up_to_dollars: Some(70_606),
        rate_bps: 800,
    },
    Bracket {
        up_to_dollars: Some(360_659),
        rate_bps: 930,
    },
    Bracket {
        up_to_dollars: Some(432_787),
        rate_bps: 1_030,
    },
    Bracket {
        up_to_dollars: Some(721_314),
        rate_bps: 1_130,
    },
    Bracket {
        up_to_dollars: None,
        rate_bps: 1_230,
    },
];

const CT_2026: &[Bracket] = &[
    Bracket {
        up_to_dollars: Some(10_000),
        rate_bps: 200,
    },
    Bracket {
        up_to_dollars: Some(50_000),
        rate_bps: 450,
    },
    Bracket {
        up_to_dollars: Some(100_000),
        rate_bps: 550,
    },
    Bracket {
        up_to_dollars: Some(200_000),
        rate_bps: 600,
    },
    Bracket {
        up_to_dollars: Some(250_000),
        rate_bps: 650,
    },
    Bracket {
        up_to_dollars: Some(500_000),
        rate_bps: 690,
    },
    Bracket {
        up_to_dollars: None,
        rate_bps: 699,
    },
];

const DE_2026: &[Bracket] = &[
    Bracket {
        up_to_dollars: Some(2_000),
        rate_bps: 0,
    },
    Bracket {
        up_to_dollars: Some(5_000),
        rate_bps: 220,
    },
    Bracket {
        up_to_dollars: Some(10_000),
        rate_bps: 390,
    },
    Bracket {
        up_to_dollars: Some(20_000),
        rate_bps: 480,
    },
    Bracket {
        up_to_dollars: Some(25_000),
        rate_bps: 520,
    },
    Bracket {
        up_to_dollars: Some(60_000),
        rate_bps: 555,
    },
    Bracket {
        up_to_dollars: None,
        rate_bps: 660,
    },
];

const DC_2026: &[Bracket] = &[
    Bracket {
        up_to_dollars: Some(10_000),
        rate_bps: 400,
    },
    Bracket {
        up_to_dollars: Some(40_000),
        rate_bps: 600,
    },
    Bracket {
        up_to_dollars: Some(60_000),
        rate_bps: 650,
    },
    Bracket {
        up_to_dollars: Some(250_000),
        rate_bps: 850,
    },
    Bracket {
        up_to_dollars: Some(500_000),
        rate_bps: 925,
    },
    Bracket {
        up_to_dollars: Some(1_000_000),
        rate_bps: 975,
    },
    Bracket {
        up_to_dollars: None,
        rate_bps: 1_075,
    },
];

const HI_2026: &[Bracket] = &[
    Bracket {
        up_to_dollars: Some(9_600),
        rate_bps: 140,
    },
    Bracket {
        up_to_dollars: Some(14_400),
        rate_bps: 320,
    },
    Bracket {
        up_to_dollars: Some(19_200),
        rate_bps: 550,
    },
    Bracket {
        up_to_dollars: Some(24_000),
        rate_bps: 640,
    },
    Bracket {
        up_to_dollars: Some(36_000),
        rate_bps: 680,
    },
    Bracket {
        up_to_dollars: Some(48_000),
        rate_bps: 720,
    },
    Bracket {
        up_to_dollars: Some(125_000),
        rate_bps: 760,
    },
    Bracket {
        up_to_dollars: Some(175_000),
        rate_bps: 790,
    },
    Bracket {
        up_to_dollars: Some(225_000),
        rate_bps: 825,
    },
    Bracket {
        up_to_dollars: Some(275_000),
        rate_bps: 900,
    },
    Bracket {
        up_to_dollars: Some(325_000),
        rate_bps: 1_000,
    },
    Bracket {
        up_to_dollars: None,
        rate_bps: 1_100,
    },
];

const KS_2026: &[Bracket] = &[
    Bracket {
        up_to_dollars: Some(23_000),
        rate_bps: 520,
    },
    Bracket {
        up_to_dollars: None,
        rate_bps: 558,
    },
];

const ME_2026: &[Bracket] = &[
    Bracket {
        up_to_dollars: Some(26_800),
        rate_bps: 580,
    },
    Bracket {
        up_to_dollars: Some(63_450),
        rate_bps: 675,
    },
    Bracket {
        up_to_dollars: None,
        rate_bps: 715,
    },
];

const MD_2026: &[Bracket] = &[
    Bracket {
        up_to_dollars: Some(1_000),
        rate_bps: 200,
    },
    Bracket {
        up_to_dollars: Some(2_000),
        rate_bps: 300,
    },
    Bracket {
        up_to_dollars: Some(3_000),
        rate_bps: 400,
    },
    Bracket {
        up_to_dollars: Some(100_000),
        rate_bps: 475,
    },
    Bracket {
        up_to_dollars: Some(125_000),
        rate_bps: 500,
    },
    Bracket {
        up_to_dollars: Some(150_000),
        rate_bps: 525,
    },
    Bracket {
        up_to_dollars: Some(250_000),
        rate_bps: 550,
    },
    Bracket {
        up_to_dollars: None,
        rate_bps: 575,
    },
];

const MN_2026: &[Bracket] = &[
    Bracket {
        up_to_dollars: Some(32_570),
        rate_bps: 535,
    },
    Bracket {
        up_to_dollars: Some(106_990),
        rate_bps: 680,
    },
    Bracket {
        up_to_dollars: Some(198_630),
        rate_bps: 785,
    },
    Bracket {
        up_to_dollars: None,
        rate_bps: 985,
    },
];

const MO_2026: &[Bracket] = &[
    Bracket {
        up_to_dollars: Some(1_313),
        rate_bps: 0,
    },
    Bracket {
        up_to_dollars: Some(2_626),
        rate_bps: 200,
    },
    Bracket {
        up_to_dollars: Some(3_939),
        rate_bps: 250,
    },
    Bracket {
        up_to_dollars: Some(5_252),
        rate_bps: 300,
    },
    Bracket {
        up_to_dollars: Some(6_565),
        rate_bps: 350,
    },
    Bracket {
        up_to_dollars: Some(7_878),
        rate_bps: 400,
    },
    Bracket {
        up_to_dollars: Some(9_191),
        rate_bps: 450,
    },
    Bracket {
        up_to_dollars: None,
        rate_bps: 470,
    },
];

const MT_2026: &[Bracket] = &[
    Bracket {
        up_to_dollars: Some(21_100),
        rate_bps: 470,
    },
    Bracket {
        up_to_dollars: None,
        rate_bps: 590,
    },
];

const NE_2026: &[Bracket] = &[
    Bracket {
        up_to_dollars: Some(4_030),
        rate_bps: 246,
    },
    Bracket {
        up_to_dollars: Some(24_120),
        rate_bps: 351,
    },
    Bracket {
        up_to_dollars: Some(38_870),
        rate_bps: 455,
    },
    Bracket {
        up_to_dollars: None,
        rate_bps: 455,
    },
];

const NJ_2026: &[Bracket] = &[
    Bracket {
        up_to_dollars: Some(20_000),
        rate_bps: 140,
    },
    Bracket {
        up_to_dollars: Some(35_000),
        rate_bps: 175,
    },
    Bracket {
        up_to_dollars: Some(40_000),
        rate_bps: 350,
    },
    Bracket {
        up_to_dollars: Some(75_000),
        rate_bps: 553,
    },
    Bracket {
        up_to_dollars: Some(500_000),
        rate_bps: 637,
    },
    Bracket {
        up_to_dollars: Some(1_000_000),
        rate_bps: 897,
    },
    Bracket {
        up_to_dollars: None,
        rate_bps: 1_075,
    },
];

const NM_2026: &[Bracket] = &[
    Bracket {
        up_to_dollars: Some(5_500),
        rate_bps: 150,
    },
    Bracket {
        up_to_dollars: Some(16_500),
        rate_bps: 320,
    },
    Bracket {
        up_to_dollars: Some(33_500),
        rate_bps: 430,
    },
    Bracket {
        up_to_dollars: Some(66_500),
        rate_bps: 470,
    },
    Bracket {
        up_to_dollars: Some(210_000),
        rate_bps: 490,
    },
    Bracket {
        up_to_dollars: None,
        rate_bps: 590,
    },
];

const NY_2026: &[Bracket] = &[
    Bracket {
        up_to_dollars: Some(8_500),
        rate_bps: 400,
    },
    Bracket {
        up_to_dollars: Some(11_700),
        rate_bps: 450,
    },
    Bracket {
        up_to_dollars: Some(13_900),
        rate_bps: 525,
    },
    Bracket {
        up_to_dollars: Some(80_650),
        rate_bps: 550,
    },
    Bracket {
        up_to_dollars: Some(215_400),
        rate_bps: 600,
    },
    Bracket {
        up_to_dollars: Some(1_077_550),
        rate_bps: 685,
    },
    Bracket {
        up_to_dollars: None,
        rate_bps: 965,
    },
];

const ND_2026: &[Bracket] = &[
    Bracket {
        up_to_dollars: Some(47_475),
        rate_bps: 0,
    },
    Bracket {
        up_to_dollars: Some(237_675),
        rate_bps: 195,
    },
    Bracket {
        up_to_dollars: None,
        rate_bps: 250,
    },
];

const OH_2026: &[Bracket] = &[
    Bracket {
        up_to_dollars: Some(26_050),
        rate_bps: 0,
    },
    Bracket {
        up_to_dollars: None,
        rate_bps: 275,
    },
];

const OK_2026: &[Bracket] = &[
    Bracket {
        up_to_dollars: Some(1_000),
        rate_bps: 25,
    },
    Bracket {
        up_to_dollars: Some(2_500),
        rate_bps: 75,
    },
    Bracket {
        up_to_dollars: Some(3_750),
        rate_bps: 175,
    },
    Bracket {
        up_to_dollars: Some(4_900),
        rate_bps: 275,
    },
    Bracket {
        up_to_dollars: Some(7_200),
        rate_bps: 375,
    },
    Bracket {
        up_to_dollars: None,
        rate_bps: 475,
    },
];

const OR_2026: &[Bracket] = &[
    Bracket {
        up_to_dollars: Some(4_400),
        rate_bps: 475,
    },
    Bracket {
        up_to_dollars: Some(11_050),
        rate_bps: 675,
    },
    Bracket {
        up_to_dollars: Some(125_000),
        rate_bps: 875,
    },
    Bracket {
        up_to_dollars: None,
        rate_bps: 990,
    },
];

const RI_2026: &[Bracket] = &[
    Bracket {
        up_to_dollars: Some(79_900),
        rate_bps: 375,
    },
    Bracket {
        up_to_dollars: Some(181_650),
        rate_bps: 475,
    },
    Bracket {
        up_to_dollars: None,
        rate_bps: 599,
    },
];

const SC_2026: &[Bracket] = &[
    Bracket {
        up_to_dollars: Some(3_560),
        rate_bps: 0,
    },
    Bracket {
        up_to_dollars: Some(17_830),
        rate_bps: 300,
    },
    Bracket {
        up_to_dollars: None,
        rate_bps: 600,
    },
];

const VT_2026: &[Bracket] = &[
    Bracket {
        up_to_dollars: Some(47_900),
        rate_bps: 335,
    },
    Bracket {
        up_to_dollars: Some(116_000),
        rate_bps: 660,
    },
    Bracket {
        up_to_dollars: Some(242_000),
        rate_bps: 760,
    },
    Bracket {
        up_to_dollars: None,
        rate_bps: 875,
    },
];

const VA_2026: &[Bracket] = &[
    Bracket {
        up_to_dollars: Some(3_000),
        rate_bps: 200,
    },
    Bracket {
        up_to_dollars: Some(5_000),
        rate_bps: 300,
    },
    Bracket {
        up_to_dollars: Some(17_000),
        rate_bps: 500,
    },
    Bracket {
        up_to_dollars: None,
        rate_bps: 575,
    },
];

const WV_2026: &[Bracket] = &[
    Bracket {
        up_to_dollars: Some(10_000),
        rate_bps: 222,
    },
    Bracket {
        up_to_dollars: Some(25_000),
        rate_bps: 296,
    },
    Bracket {
        up_to_dollars: Some(40_000),
        rate_bps: 333,
    },
    Bracket {
        up_to_dollars: Some(60_000),
        rate_bps: 444,
    },
    Bracket {
        up_to_dollars: None,
        rate_bps: 482,
    },
];

const WI_2026: &[Bracket] = &[
    Bracket {
        up_to_dollars: Some(14_680),
        rate_bps: 350,
    },
    Bracket {
        up_to_dollars: Some(29_370),
        rate_bps: 440,
    },
    Bracket {
        up_to_dollars: Some(323_290),
        rate_bps: 530,
    },
    Bracket {
        up_to_dollars: None,
        rate_bps: 765,
    },
];

fn scale_brackets(raw: &[Bracket], mult: i64) -> Vec<Bracket> {
    raw.iter()
        .map(|b| Bracket {
            up_to_dollars: b.up_to_dollars.map(|d| d * mult),
            rate_bps: b.rate_bps,
        })
        .collect()
}

pub fn calculate_us_state_2026(
    state_code: &str,
    status: UsFilingStatus,
    federal_agi: Money,
    federal_taxable: Money,
) -> StateTaxOutput {
    let st = state_code.trim().to_uppercase();
    let mult = if matches!(
        status,
        UsFilingStatus::MarriedFilingJointly | UsFilingStatus::QualifyingSurvivingSpouse
    ) {
        2
    } else {
        1
    };
    let name = state_name_for_code(&st);

    // 1. Nine zero-income-tax states
    if matches!(
        st.as_str(),
        "AK" | "FL" | "NH" | "NV" | "SD" | "TN" | "TX" | "WA" | "WY"
    ) {
        return StateTaxOutput {
            supported: true,
            state_code: st.clone(),
            state_name: name,
            tax: Money::zero(Currency::USD),
            marginal_rate_bps: 0,
            line: None,
            note: format!("{name} ({st}) has $0 state wage/business income tax."),
        };
    }

    // 2. Flat-rate states (2026 statutory rates)
    let flat_spec: Option<(&str, i64, i64, bool)> = match st.as_str() {
        // (Form, rate_bps, state_std_ded_single, use_fed_taxable)
        "AZ" => Some(("AZ Form 140", 250, 16_100 * mult, false)),
        "CO" => Some(("CO DR 0104", 440, 0, true)),
        "GA" => Some(("GA Form 500", 519, 12_000 * mult, false)),
        "IA" => Some(("IA 1040", 380, 0, true)),
        "ID" => Some(("ID Form 40", 570, 16_100 * mult, false)),
        "IL" => Some(("IL-1040", 495, 2_850 * mult, false)),
        "IN" => Some(("IN IT-40", 295, 1_000 * mult, false)),
        "KY" => Some(("KY Form 740", 350, 3_360 * mult, false)),
        "LA" => Some(("LA IT-540", 300, 12_500 * mult, false)),
        "MA" => Some(("MA Form 1", 500, 4_400 * mult, false)),
        "MI" => Some(("MI-1040", 425, 5_800 * mult, false)),
        "MS" => Some(("MS Form 80-105", 400, 10_000 + 2_300 * mult, false)),
        "NC" => Some(("NC D-400", 399, 12_750 * mult, false)),
        "PA" => Some(("PA-40", 307, 0, false)),
        "UT" => Some(("UT TC-40", 455, 0, false)),
        _ => None,
    };

    if let Some((form, rate_bps, ded_dollars, use_fed_taxable)) = flat_spec {
        let base = if use_fed_taxable {
            federal_taxable
        } else {
            federal_agi
                .sub(Money::from_dollars(ded_dollars, Currency::USD))
                .max_zero()
        };
        let mut tax = base.mul_bps(rate_bps);
        // Massachusetts 4% Fair Share surtax above $1,083,150
        if st == "MA" && base.cents > 1_083_150_00 {
            let excess = Money::from_cents(base.cents - 1_083_150_00, Currency::USD);
            tax = tax.add(excess.mul_bps(400));
        }
        // Utah 6% taxpayer tax credit offset on federal std ded
        if st == "UT" {
            let ut_credit = Money::from_dollars(16_100 * mult, Currency::USD).mul_bps(600);
            tax = tax.sub(ut_credit).max_zero();
        }
        return StateTaxOutput {
            supported: true,
            state_code: st.clone(),
            state_name: name,
            tax,
            marginal_rate_bps: rate_bps,
            line: Some(LineItem {
                id: format!("state.{}.tax", st.to_lowercase()),
                form: form.into(),
                line_ref: "State Tax".into(),
                label: format!(
                    "{name} state income tax ({:.2}% flat)",
                    rate_bps as f64 / 100.0
                ),
                amount: tax,
                formula: format!(
                    "{:.2}% * state taxable base {base}",
                    rate_bps as f64 / 100.0
                ),
                citation: format!("2026 {name} {form} Flat Rate Schedule"),
                inputs: vec![format!("state_base = {base}")],
            }),
            note: format!("{name} {form} computed at $0 — all 50 states + DC included free."),
        };
    }

    // 3. Progressive states + DC: (Form, brackets, std_ded_dollars, double_brackets_for_mfj, exemption_credit_dollars)
    let prog_spec: Option<(&str, &[Bracket], i64, bool, i64)> = match st.as_str() {
        "AL" => Some(("AL Form 40", AL_2026, 3_000 * mult, true, 0)),
        "AR" => Some(("AR1000F", AR_2026, 2_410 * mult, false, 29 * mult)),
        "CA" => Some(("CA Form 540", CA_2026, 5_706 * mult, true, 153 * mult)),
        "CT" => Some(("CT-1040", CT_2026, 0, true, 0)),
        "DE" => Some(("DE PIT-RES", DE_2026, 3_250 * mult, false, 110 * mult)),
        "DC" => Some(("DC D-40", DC_2026, 16_100 * mult, false, 0)),
        "HI" => Some(("HI N-11", HI_2026, 4_400 * mult, true, 0)),
        "KS" => Some(("KS K-40", KS_2026, 3_605 * mult, true, 0)),
        "ME" => Some(("ME 1040ME", ME_2026, 16_100 * mult, true, 0)),
        "MD" => Some(("MD Form 502", MD_2026, 2_800 * mult, false, 0)),
        "MN" => Some(("MN Form M1", MN_2026, 15_450 * mult, true, 0)),
        "MO" => Some(("MO-1040", MO_2026, 16_100 * mult, false, 0)),
        "MT" => Some(("MT Form 2", MT_2026, 0, true, 0)),
        "NE" => Some(("NE 1040N", NE_2026, 8_600 * mult, true, 166 * mult)),
        "NJ" => Some(("NJ-1040", NJ_2026, 1_000 * mult, false, 0)),
        "NM" => Some(("NM PIT-1", NM_2026, 16_100 * mult, true, 0)),
        "NY" => Some(("NY IT-201", NY_2026, 8_000 * mult, true, 0)),
        "ND" => Some(("ND Form ND-1", ND_2026, 0, true, 0)),
        "OH" => Some(("OH IT 1040", OH_2026, 2_400 * mult, false, 0)),
        "OK" => Some(("OK Form 511", OK_2026, 6_350 * mult, true, 0)),
        "OR" => Some(("OR-40", OR_2026, 2_835 * mult, true, 256 * mult)),
        "RI" => Some(("RI-1040", RI_2026, 11_150 * mult, false, 0)),
        "SC" => Some(("SC1040", SC_2026, 16_100 * mult, false, 0)),
        "VT" => Some(("VT IN-111", VT_2026, 7_600 * mult, true, 0)),
        "VA" => Some(("VA Form 760", VA_2026, 8_500 * mult, false, 0)),
        "WV" => Some(("WV IT-140", WV_2026, 2_000 * mult, false, 0)),
        "WI" => Some(("WI Form 1", WI_2026, 13_890 * mult, true, 0)),
        _ => None,
    };

    if let Some((form, raw_brackets, ded_dollars, scale_mfj, credit_dollars)) = prog_spec {
        let base_in = if matches!(st.as_str(), "MT" | "ND") {
            federal_taxable
        } else {
            federal_agi
                .sub(Money::from_dollars(ded_dollars, Currency::USD))
                .max_zero()
        };
        let brackets = if scale_mfj && mult == 2 {
            scale_brackets(raw_brackets, 2)
        } else {
            raw_brackets.to_vec()
        };
        let ev = eval_brackets(base_in, &brackets);
        let credit = Money::from_dollars(credit_dollars, Currency::USD);
        let tax = ev.tax.sub(credit).max_zero();
        let credit_note = if credit.cents > 0 {
            format!(" - exemption credit {credit}")
        } else {
            String::new()
        };
        return StateTaxOutput {
            supported: true,
            state_code: st.clone(),
            state_name: name,
            tax,
            marginal_rate_bps: ev.marginal_rate_bps,
            line: Some(LineItem {
                id: format!("state.{}.tax", st.to_lowercase()),
                form: form.into(),
                line_ref: "State Tax".into(),
                label: format!("{name} state income tax"),
                amount: tax,
                formula: format!("Taxable {base_in} -> [{}]{credit_note}", ev.breakdown),
                citation: format!("2026 {name} {form} Tax Rate Schedule"),
                inputs: vec![format!("state_taxable = {base_in}")],
            }),
            note: format!("{name} {form} computed at $0 — all 50 states + DC included free."),
        };
    }

    StateTaxOutput {
        supported: false,
        state_code: st.clone(),
        state_name: "Federal Only",
        tax: Money::zero(Currency::USD),
        marginal_rate_bps: 0,
        line: None,
        note: "Federal 1040 only.".into(),
    }
}

/// Evaluates Home State + any Additional Part-Year / Non-Resident States,
/// including automatic Resident Other-State Tax Credit (OSTC) to eliminate double state taxation.
pub fn calculate_us_multistate_2026(
    home_state_code: &str,
    home_state_withheld_cents: i64,
    additional_states: &[AdditionalStateFiling],
    status: UsFilingStatus,
    federal_agi: Money,
    federal_taxable: Money,
) -> MultiStateOutput {
    let home_code = home_state_code.trim().to_uppercase();
    let home_full = calculate_us_state_2026(&home_code, status, federal_agi, federal_taxable);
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
        let st_full = calculate_us_state_2026(&sc, status, federal_agi, federal_taxable);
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

    #[test]
    fn all_50_states_plus_dc_supported() {
        assert_eq!(SUPPORTED_US_STATES.len(), 51);
        for (code, _) in SUPPORTED_US_STATES {
            let out = calculate_us_state_2026(
                code,
                UsFilingStatus::Single,
                Money::from_dollars(100_000, Currency::USD),
                Money::from_dollars(83_900, Currency::USD),
            );
            assert!(out.supported, "State {code} must be supported");
        }
    }

    #[test]
    fn multistate_nonresident_applies_ostc_credit() {
        // NJ resident ($100k AGI) working in NY ($100k NY-sourced) -> NJ gives OSTC so no double tax!
        let extra = vec![AdditionalStateFiling {
            state_code: "NY".into(),
            residency: StateResidencyKind::NonResident,
            sourced_income_cents: 100_000_00,
            state_withheld_cents: 5_000_00,
        }];
        let res = calculate_us_multistate_2026(
            "NJ",
            0,
            &extra,
            UsFilingStatus::Single,
            Money::from_dollars(100_000, Currency::USD),
            Money::from_dollars(83_900, Currency::USD),
        );
        assert!(res.total_ostc_credit.cents > 0);
        // Combined tax should equal max(NJ, NY), NOT NJ + NY!
        let nj_only = calculate_us_state_2026(
            "NJ",
            UsFilingStatus::Single,
            Money::from_dollars(100_000, Currency::USD),
            Money::from_dollars(83_900, Currency::USD),
        )
        .tax;
        let ny_only = calculate_us_state_2026(
            "NY",
            UsFilingStatus::Single,
            Money::from_dollars(100_000, Currency::USD),
            Money::from_dollars(83_900, Currency::USD),
        )
        .tax;
        assert_eq!(res.total_state_tax.cents, nj_only.cents.max(ny_only.cents));
    }

    #[test]
    fn multistate_part_year_splits_income_cleanly() {
        // Moved CA -> WA mid-year ($50k CA, $50k WA out of $100k AGI)
        let extra = vec![AdditionalStateFiling {
            state_code: "CA".into(),
            residency: StateResidencyKind::PartYear,
            sourced_income_cents: 50_000_00,
            state_withheld_cents: 2_500_00,
        }];
        let res = calculate_us_multistate_2026(
            "WA",
            0,
            &extra,
            UsFilingStatus::Single,
            Money::from_dollars(100_000, Currency::USD),
            Money::from_dollars(83_900, Currency::USD),
        );
        let ca_full = calculate_us_state_2026(
            "CA",
            UsFilingStatus::Single,
            Money::from_dollars(100_000, Currency::USD),
            Money::from_dollars(83_900, Currency::USD),
        )
        .tax;
        // Part-year CA tax on 50% share should be half of full-year CA tax (within 1 cent rounding)
        assert!((res.total_state_tax.cents - ca_full.cents / 2).abs() <= 1);
    }
}
