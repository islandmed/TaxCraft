use serde::{Deserialize, Serialize};
use tc_core::{Currency, Money};

// ==================== CANADA 2026 ====================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CaPlanKind {
    /// Personal RRSP (deductible Line 20800; shares RRSP NOA limit)
    PersonalRrsp,
    /// Employer Group RRSP (deductible Line 20800; shares RRSP NOA limit)
    GroupRrsp,
    /// Spousal RRSP (deductible on YOUR Line 20800; shares YOUR RRSP NOA limit)
    SpousalRrsp,
    /// First Home Savings Account (deductible Line 20805; separate $8,000/$16,000 cap)
    Fhsa,
    /// Employer DPSP — Deferred Profit Sharing Plan (T4 Box 52 PA; NOT deducted today, reduces 2027 RRSP room)
    DpspEmployerPa,
    /// Employee Registered Pension Plan (T4 Box 20 — deductible Line 20700; separate from RRSP room)
    RppEmployee,
}

impl CaPlanKind {
    pub const ALL: [CaPlanKind; 6] = [
        CaPlanKind::PersonalRrsp,
        CaPlanKind::GroupRrsp,
        CaPlanKind::SpousalRrsp,
        CaPlanKind::Fhsa,
        CaPlanKind::DpspEmployerPa,
        CaPlanKind::RppEmployee,
    ];

    pub fn label(self) -> &'static str {
        match self {
            CaPlanKind::PersonalRrsp => "Personal RRSP",
            CaPlanKind::GroupRrsp => "Group RRSP",
            CaPlanKind::SpousalRrsp => "Spousal RRSP",
            CaPlanKind::Fhsa => "FHSA",
            CaPlanKind::DpspEmployerPa => "DPSP (T4 Box 52 PA)",
            CaPlanKind::RppEmployee => "RPP Pension (T4 Box 20)",
        }
    }

    pub fn short_rule(self) -> &'static str {
        match self {
            CaPlanKind::PersonalRrsp | CaPlanKind::GroupRrsp | CaPlanKind::SpousalRrsp => {
                "Line 20800 • Shares RRSP NOA room"
            }
            CaPlanKind::Fhsa => "Line 20805 • Separate $8k/yr ($16k max w/ carryforward)",
            CaPlanKind::DpspEmployerPa => {
                "Not deducted today • Reduces 2027 RRSP room (max $17,695)"
            }
            CaPlanKind::RppEmployee => "Line 20700 • Separate from RRSP room",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaRetirementAccount {
    pub institution: String,
    pub kind: CaPlanKind,
    pub amount_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaRetirementSummary {
    pub rrsp_total: Money,
    pub rrsp_limit: Money,
    pub rrsp_deductible: Money,
    pub rrsp_over_contribution: Money,
    pub fhsa_total: Money,
    pub fhsa_deductible: Money,
    pub rpp_deductible: Money,
    pub dpsp_pa_total: Money,
    pub total_deduction_today: Money,
    pub projected_2027_rrsp_new_room: Money,
    pub warnings: Vec<String>,
}

pub const CA_2026_RRSP_DOLLAR_MAX: i64 = 33_810;
pub const CA_2026_FHSA_ANNUAL_MAX: i64 = 8_000;
pub const CA_2026_FHSA_CARRY_MAX: i64 = 16_000;
pub const CA_2026_DPSP_MAX: i64 = 17_695;

pub fn summarize_ca_retirement(
    accounts: &[CaRetirementAccount],
    legacy_rrsp_fhsa_cents: i64,
    noa_rrsp_limit_cents: i64,
    current_earned_income_cents: i64,
) -> CaRetirementSummary {
    let cad = |c: i64| Money::from_cents(c.max(0), Currency::CAD);
    let mut rrsp_c = 0i64;
    let mut fhsa_c = 0i64;
    let mut rpp_c = 0i64;
    let mut dpsp_pa_c = 0i64;

    if accounts.is_empty() {
        rrsp_c = legacy_rrsp_fhsa_cents.max(0);
    } else {
        for a in accounts {
            let amt = a.amount_cents.max(0);
            match a.kind {
                CaPlanKind::PersonalRrsp | CaPlanKind::GroupRrsp | CaPlanKind::SpousalRrsp => {
                    rrsp_c += amt;
                }
                CaPlanKind::Fhsa => fhsa_c += amt,
                CaPlanKind::DpspEmployerPa => dpsp_pa_c += amt,
                CaPlanKind::RppEmployee => rpp_c += amt,
            }
        }
    }

    let rrsp_limit_c = if noa_rrsp_limit_cents > 0 {
        noa_rrsp_limit_cents
    } else {
        CA_2026_RRSP_DOLLAR_MAX * 100
    };
    let rrsp_ded_c = rrsp_c.min(rrsp_limit_c);
    let rrsp_excess_c = (rrsp_c - rrsp_limit_c).max(0);
    let fhsa_ded_c = fhsa_c.min(CA_2026_FHSA_CARRY_MAX * 100);

    let mut warnings = Vec::new();
    if rrsp_excess_c > 2_000_00 {
        warnings.push(format!(
            "RRSP OVER-CONTRIBUTION ALERT: Combined RRSPs ({}) exceed your {} limit by {} (above CRA's $2,000 buffer -> 1%/month Form T1-OVP penalty!).",
            cad(rrsp_c),
            cad(rrsp_limit_c),
            cad(rrsp_excess_c - 2_000_00)
        ));
    } else if rrsp_excess_c > 0 {
        warnings.push(format!(
            "Combined RRSPs ({}) exceed your {} limit by {} (within CRA's $2,000 lifetime buffer — carry excess forward to 2027).",
            cad(rrsp_c),
            cad(rrsp_limit_c),
            cad(rrsp_excess_c)
        ));
    }
    if fhsa_c > CA_2026_FHSA_CARRY_MAX * 100 {
        warnings.push(format!(
            "FHSA contributions ({}) exceed the maximum CA$16,000 annual + carryforward ceiling.",
            cad(fhsa_c)
        ));
    }
    if dpsp_pa_c > CA_2026_DPSP_MAX * 100 {
        warnings.push(format!(
            "DPSP Pension Adjustment ({}) exceeds the 2026 CRA DPSP cap of CA$17,695 — verify T4 Box 52.",
            cad(dpsp_pa_c)
        ));
    }

    let raw_2027_room = ((current_earned_income_cents.max(0) as f64 * 0.18).round() as i64)
        .min(CA_2026_RRSP_DOLLAR_MAX * 100);
    let projected_2027 = (raw_2027_room - dpsp_pa_c).max(0);

    CaRetirementSummary {
        rrsp_total: cad(rrsp_c),
        rrsp_limit: cad(rrsp_limit_c),
        rrsp_deductible: cad(rrsp_ded_c),
        rrsp_over_contribution: cad(rrsp_excess_c),
        fhsa_total: cad(fhsa_c),
        fhsa_deductible: cad(fhsa_ded_c),
        rpp_deductible: cad(rpp_c),
        dpsp_pa_total: cad(dpsp_pa_c),
        total_deduction_today: cad(rrsp_ded_c + fhsa_ded_c + rpp_c),
        projected_2027_rrsp_new_room: cad(projected_2027),
        warnings,
    }
}

// ==================== UNITED STATES 2026 ====================

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum UsAgeBand {
    #[default]
    Under50,
    Age50To59,
    Age60To63,
    Age64Plus,
}

impl UsAgeBand {
    pub fn label(self) -> &'static str {
        match self {
            UsAgeBand::Under50 => "Under 50",
            UsAgeBand::Age50To59 => "50-59 (Catch-Up)",
            UsAgeBand::Age60To63 => "60-63 (Super Catch-Up)",
            UsAgeBand::Age64Plus => "64+",
        }
    }

    pub fn limit_401k_cents(self) -> i64 {
        match self {
            UsAgeBand::Under50 => 24_500_00,
            UsAgeBand::Age50To59 | UsAgeBand::Age64Plus => 32_500_00,
            UsAgeBand::Age60To63 => 35_750_00,
        }
    }

    pub fn limit_ira_cents(self) -> i64 {
        match self {
            UsAgeBand::Under50 => 7_500_00,
            _ => 8_600_00,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum UsPlanKind {
    /// Workplace 401(k) / 403(b) — W-2 Box 12 Code D (already excluded from W-2 Box 1; tracked for shared $24,500 cap!)
    Workplace401kBox12,
    /// Traditional IRA — deductible (shares $7,500/$8,600 cap with Roth IRA)
    TraditionalIra,
    /// Roth IRA — after-tax (NOT deducted today; shares $7,500/$8,600 cap with Traditional IRA)
    RothIra,
    /// Solo 401(k) / SEP-IRA — self-employed deductible (Schedule 1 Line 16)
    Solo401kSep,
    /// HSA Self-Only (Form 8889 — $4,400 cap, 100% deductible)
    HsaSelf,
    /// HSA Family (Form 8889 — $8,750 cap, 100% deductible)
    HsaFamily,
}

impl UsPlanKind {
    pub const ALL: [UsPlanKind; 6] = [
        UsPlanKind::Workplace401kBox12,
        UsPlanKind::TraditionalIra,
        UsPlanKind::RothIra,
        UsPlanKind::Solo401kSep,
        UsPlanKind::HsaSelf,
        UsPlanKind::HsaFamily,
    ];

    pub fn label(self) -> &'static str {
        match self {
            UsPlanKind::Workplace401kBox12 => "Workplace 401(k)/403(b) (Box 12)",
            UsPlanKind::TraditionalIra => "Traditional IRA",
            UsPlanKind::RothIra => "Roth IRA",
            UsPlanKind::Solo401kSep => "Solo 401(k) / SEP-IRA",
            UsPlanKind::HsaSelf => "HSA (Self-Only)",
            UsPlanKind::HsaFamily => "HSA (Family)",
        }
    }

    pub fn short_rule(self) -> &'static str {
        match self {
            UsPlanKind::Workplace401kBox12 => {
                "Already excluded from W-2 Box 1 • Checked against $24,500 combined cap"
            }
            UsPlanKind::TraditionalIra => "Deductible • Shares $7,500/$8,600 IRA cap with Roth",
            UsPlanKind::RothIra => "After-tax (tax-free growth) • Shares $7,500/$8,600 IRA cap",
            UsPlanKind::Solo401kSep => "Schedule 1 Line 16 • Self-employed deductible",
            UsPlanKind::HsaSelf => "Form 8889 • $4,400 2026 limit (100% deductible)",
            UsPlanKind::HsaFamily => "Form 8889 • $8,750 2026 limit (100% deductible)",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsRetirementAccount {
    pub institution: String,
    pub kind: UsPlanKind,
    pub amount_cents: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsRetirementSummary {
    pub workplace_401k_total: Money,
    pub workplace_401k_limit: Money,
    pub ira_combined_total: Money,
    pub ira_limit: Money,
    pub trad_ira_deductible: Money,
    pub solo_401k_deductible: Money,
    pub hsa_deductible: Money,
    pub total_schedule1_deduction: Money,
    pub warnings: Vec<String>,
}

pub fn summarize_us_retirement(
    accounts: &[UsRetirementAccount],
    legacy_retirement_cents: i64,
    age_band: UsAgeBand,
    joint: bool,
) -> UsRetirementSummary {
    // A joint return holds both spouses' accounts, and each has their own limit
    let people = if joint { 2 } else { 1 };
    let usd = |c: i64| Money::from_cents(c.max(0), Currency::USD);
    let mut k401_c = 0i64;
    let mut trad_ira_c = 0i64;
    let mut roth_ira_c = 0i64;
    let mut solo_c = 0i64;
    let mut hsa_c = 0i64;
    let mut hsa_cap_c = 4_400_00i64 * people;

    if accounts.is_empty() {
        solo_c = legacy_retirement_cents.max(0);
    } else {
        for a in accounts {
            let amt = a.amount_cents.max(0);
            match a.kind {
                UsPlanKind::Workplace401kBox12 => k401_c += amt,
                UsPlanKind::TraditionalIra => trad_ira_c += amt,
                UsPlanKind::RothIra => roth_ira_c += amt,
                UsPlanKind::Solo401kSep => solo_c += amt,
                UsPlanKind::HsaSelf => hsa_c += amt,
                UsPlanKind::HsaFamily => {
                    hsa_c += amt;
                    hsa_cap_c = 8_750_00;
                }
            }
        }
    }

    let k401_limit = age_band.limit_401k_cents() * people;
    let ira_limit = age_band.limit_ira_cents() * people;
    let ira_combined = trad_ira_c + roth_ira_c;
    let trad_ded = trad_ira_c.min(ira_limit);
    let hsa_ded = hsa_c.min(hsa_cap_c);

    let mut warnings = Vec::new();
    if k401_c > k401_limit {
        warnings.push(format!(
            "EXCESS 401(k) DEFERRAL: Combined workplace 401(k)/403(b) contributions ({}) exceed your 2026 {} limit by {}. Request a corrective distribution before April 15!",
            usd(k401_c),
            usd(k401_limit),
            usd(k401_c - k401_limit)
        ));
    }
    if ira_combined > ira_limit {
        warnings.push(format!(
            "EXCESS IRA CONTRIBUTION: Combined Traditional + Roth IRAs ({}) exceed your 2026 {} cap by {} (6%/yr IRS Form 5329 penalty if not corrected).",
            usd(ira_combined),
            usd(ira_limit),
            usd(ira_combined - ira_limit)
        ));
    }
    if hsa_c > hsa_cap_c {
        warnings.push(format!(
            "EXCESS HSA: Total HSA ({}) exceeds 2026 cap ({}).",
            usd(hsa_c),
            usd(hsa_cap_c)
        ));
    }

    UsRetirementSummary {
        workplace_401k_total: usd(k401_c),
        workplace_401k_limit: usd(k401_limit),
        ira_combined_total: usd(ira_combined),
        ira_limit: usd(ira_limit),
        trad_ira_deductible: usd(trad_ded),
        solo_401k_deductible: usd(solo_c),
        hsa_deductible: usd(hsa_ded),
        total_schedule1_deduction: usd(trad_ded + solo_c + hsa_ded),
        warnings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ca_multiple_rrsps_dpsp_and_fhsa_rules() {
        let accounts = vec![
            CaRetirementAccount {
                institution: "Wealthsimple".into(),
                kind: CaPlanKind::PersonalRrsp,
                amount_cents: 18_000_00,
            },
            CaRetirementAccount {
                institution: "Sun Life Group".into(),
                kind: CaPlanKind::GroupRrsp,
                amount_cents: 10_000_00,
            },
            CaRetirementAccount {
                institution: "Questrade Spousal".into(),
                kind: CaPlanKind::SpousalRrsp,
                amount_cents: 9_000_00,
            },
            CaRetirementAccount {
                institution: "Sun Life DPSP".into(),
                kind: CaPlanKind::DpspEmployerPa,
                amount_cents: 6_000_00,
            },
            CaRetirementAccount {
                institution: "Wealthsimple FHSA".into(),
                kind: CaPlanKind::Fhsa,
                amount_cents: 8_000_00,
            },
        ];
        // Combined RRSPs = $37,000 against $33,810 cap -> $3,190 over (above $2k buffer -> warning!)
        // DPSP ($6k) NOT deducted today, reduces projected 2027 RRSP room!
        // FHSA ($8k) IS deducted separately on Line 20805!
        let sum = summarize_ca_retirement(&accounts, 0, 33_810_00, 150_000_00);
        assert_eq!(sum.rrsp_total.cents, 37_000_00);
        assert_eq!(sum.rrsp_deductible.cents, 33_810_00);
        assert_eq!(sum.fhsa_deductible.cents, 8_000_00);
        assert_eq!(sum.dpsp_pa_total.cents, 6_000_00);
        assert_eq!(sum.total_deduction_today.cents, 41_810_00); // 33,810 RRSP + 8,000 FHSA (DPSP NOT double-counted!)
        assert_eq!(sum.projected_2027_rrsp_new_room.cents, 21_000_00); // 18% of 150k ($27k) - $6k DPSP PA
        assert!(!sum.warnings.is_empty());
    }

    #[test]
    fn us_two_jobs_401k_excess_and_shared_ira_cap() {
        let accounts = vec![
            UsRetirementAccount {
                institution: "Job A Fidelity 401k".into(),
                kind: UsPlanKind::Workplace401kBox12,
                amount_cents: 16_000_00,
            },
            UsRetirementAccount {
                institution: "Job B Vanguard 401k".into(),
                kind: UsPlanKind::Workplace401kBox12,
                amount_cents: 12_000_00,
            },
            UsRetirementAccount {
                institution: "Schwab Trad IRA".into(),
                kind: UsPlanKind::TraditionalIra,
                amount_cents: 5_000_00,
            },
            UsRetirementAccount {
                institution: "Fidelity Roth IRA".into(),
                kind: UsPlanKind::RothIra,
                amount_cents: 4_000_00,
            },
            UsRetirementAccount {
                institution: "Lively HSA".into(),
                kind: UsPlanKind::HsaSelf,
                amount_cents: 4_400_00,
            },
        ];
        let sum = summarize_us_retirement(&accounts, 0, UsAgeBand::Under50, false);
        // Combined 401k = $28,000 > $24,500 -> warning! Not double-deducted in Schedule 1.
        // Combined IRA = $9,000 > $7,500 -> warning!
        // Schedule 1 deduction = $5,000 Trad IRA + $4,400 HSA = $9,400
        assert_eq!(sum.workplace_401k_total.cents, 28_000_00);
        assert_eq!(sum.total_schedule1_deduction.cents, 9_400_00);
        assert_eq!(sum.warnings.len(), 2);
    }
}
