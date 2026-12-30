//! 2026 provincial and territorial tax.
//! Rates, thresholds and basic amounts: CRA T4127 (123rd ed. and the 2026 tables 8.22/8.23 of the January 2027 ed.).
//! Donation, medical and tuition rules: provincial finance pages and KPMG's 2026 non-refundable credit table.
//! Quebec: Finances Quebec, "Parameters of the Personal Income Tax System for 2026".

use crate::ca_2026::CaProvince;
use tc_core::{Bracket, Currency, Money, eval_brackets};

const fn b(up_to: i64, rate_bps: i64) -> Bracket {
    Bracket {
        up_to_dollars: Some(up_to),
        rate_bps,
    }
}
const fn top(rate_bps: i64) -> Bracket {
    Bracket {
        up_to_dollars: None,
        rate_bps,
    }
}

pub(crate) struct ProvinceRules {
    pub brackets: &'static [Bracket],
    /// Maximum basic personal amount (Manitoba and Yukon phase it down with income).
    pub bpa_dollars: i64,
    /// Rate applied to non-refundable credits.
    pub credit_bps: i64,
    pub donation_first_200_bps: i64,
    pub donation_rest_bps: i64,
    /// Donation rate up to the income taxed in the top bracket, where a province has one.
    pub donation_top_bps: Option<i64>,
    /// Medical expenses count above the lesser of 3% of net income and this amount (None: no dollar limit).
    pub medical_floor_dollars: Option<i64>,
    pub tuition_credit: bool,
}

pub(crate) fn rules(prov: CaProvince) -> ProvinceRules {
    let make = |brackets,
                bpa_dollars,
                credit_bps,
                donation_first_200_bps,
                donation_rest_bps,
                medical,
                tuition_credit| ProvinceRules {
        brackets,
        bpa_dollars,
        credit_bps,
        donation_first_200_bps,
        donation_rest_bps,
        donation_top_bps: None,
        medical_floor_dollars: Some(medical),
        tuition_credit,
    };
    match prov {
        CaProvince::BC => ProvinceRules {
            donation_top_bps: Some(2_050),
            ..make(
                const {
                    &[
                        b(50_363, 560),
                        b(100_728, 770),
                        b(115_648, 1_050),
                        b(140_430, 1_229),
                        b(190_405, 1_470),
                        b(265_545, 1_680),
                        top(2_050),
                    ]
                },
                13_216,
                560,
                560,
                1_680,
                2_748,
                true,
            )
        },
        CaProvince::AB => make(
            const {
                &[
                    b(61_200, 800),
                    b(154_259, 1_000),
                    b(185_111, 1_200),
                    b(246_813, 1_300),
                    b(370_220, 1_400),
                    top(1_500),
                ]
            },
            22_769,
            800,
            6_000,
            2_100,
            2_942,
            false,
        ),
        CaProvince::SK => make(
            const { &[b(54_532, 1_050), b(155_805, 1_250), top(1_450)] },
            20_381,
            1_050,
            1_050,
            1_450,
            2_735,
            false,
        ),
        CaProvince::MB => make(
            const { &[b(47_000, 1_080), b(100_000, 1_275), top(1_740)] },
            15_780,
            1_080,
            1_080,
            1_740,
            1_728,
            true,
        ),
        CaProvince::ON => make(
            const {
                &[
                    b(53_891, 505),
                    b(107_785, 915),
                    b(150_000, 1_116),
                    b(220_000, 1_216),
                    top(1_316),
                ]
            },
            12_989,
            505,
            505,
            1_116,
            2_940,
            false,
        ),
        CaProvince::QC => ProvinceRules {
            donation_top_bps: Some(2_575),
            medical_floor_dollars: None,
            ..make(
                const {
                    &[
                        b(54_345, 1_400),
                        b(108_680, 1_900),
                        b(132_245, 2_400),
                        top(2_575),
                    ]
                },
                18_952,
                1_400,
                2_000,
                2_400,
                0,
                true,
            )
        },
        CaProvince::NB => make(
            const {
                &[
                    b(52_333, 940),
                    b(104_666, 1_400),
                    b(193_861, 1_600),
                    top(1_950),
                ]
            },
            13_664,
            940,
            940,
            1_795,
            2_854,
            true,
        ),
        CaProvince::NS => make(
            const {
                &[
                    b(30_995, 879),
                    b(61_991, 1_495),
                    b(97_417, 1_667),
                    b(157_124, 1_750),
                    top(2_100),
                ]
            },
            11_932,
            879,
            879,
            2_100,
            1_637,
            true,
        ),
        CaProvince::PE => make(
            const {
                &[
                    b(33_928, 950),
                    b(65_820, 1_347),
                    b(106_890, 1_660),
                    b(142_520, 1_762),
                    b(200_000, 1_900),
                    top(2_000),
                ]
            },
            15_000,
            950,
            950,
            2_000,
            1_678,
            true,
        ),
        CaProvince::NL => make(
            const {
                &[
                    b(44_678, 870),
                    b(89_354, 1_450),
                    b(159_528, 1_580),
                    b(223_340, 1_780),
                    b(285_319, 1_980),
                    b(570_638, 2_080),
                    b(1_141_275, 2_130),
                    top(2_180),
                ]
            },
            13_094,
            870,
            870,
            2_180,
            2_437,
            true,
        ),
        CaProvince::YT => make(
            const {
                &[
                    b(58_523, 640),
                    b(117_045, 900),
                    b(181_440, 1_090),
                    b(500_000, 1_280),
                    top(1_500),
                ]
            },
            16_452,
            640,
            640,
            1_280,
            2_890,
            true,
        ),
        CaProvince::NT => make(
            const {
                &[
                    b(53_003, 590),
                    b(106_009, 860),
                    b(172_346, 1_220),
                    top(1_405),
                ]
            },
            18_198,
            590,
            590,
            1_405,
            2_890,
            true,
        ),
        CaProvince::NU => make(
            const { &[b(55_801, 400), b(111_602, 700), b(181_439, 900), top(1_150)] },
            19_659,
            400,
            400,
            1_150,
            2_890,
            true,
        ),
    }
}

/// What the provincial calculation needs from the federal return.
pub(crate) struct ProvinceInput {
    pub taxable: Money,
    pub net_income: Money,
    /// Employment plus net self-employment income, for Quebec's deduction for workers.
    pub work_income: Money,
    pub federal_bpa: Money,
    /// Base CPP contributions plus EI premiums.
    pub cpp_ei: Money,
    pub canada_employment: Money,
    pub medical: Money,
    pub tuition: Money,
    pub student_loan_interest: Money,
    pub donations: Money,
    pub age_65: bool,
    pub pension: Money,
    /// Net income of the spouse or eligible dependant, if one is claimed
    pub supported_income: Option<Money>,
    /// Grossed-up dividends
    pub eligible_dividends: Money,
    pub other_dividends: Money,
    /// Lives in this province on December 31.
    pub resident: bool,
}

pub(crate) struct ProvinceTax {
    pub gross: Money,
    pub credits: Money,
    pub basic_amount: Money,
    pub surtax: Money,
    pub dividend_credit: Money,
    pub reduction: Money,
    /// Tax after credits, surtax and reductions, before the health premium.
    pub tax: Money,
    /// Ontario residents only; never split between provinces.
    pub health_premium: Money,
    pub marginal_bps: i64,
    pub breakdown: String,
}

/// Credits for age, pension income, a supported person and dividends. Dollar amounts, and dividend
/// rates in parts per million of the taxable dividend.
struct PersonalAmounts {
    support_max: i64,
    support_free: i64,
    age_max: i64,
    age_threshold: i64,
    /// Saskatchewan's senior supplement isn't reduced by income
    age_flat: i64,
    pension_max: i64,
    eligible_ppm: i64,
    other_ppm: i64,
}

/// 2026 amounts, matched between KPMG Tax Facts 2026-27 and TaxTips.ca. Quebec has its own system for the
/// first six, based on family income, so only its dividend credit is here.
#[rustfmt::skip]
fn personal_amounts(prov: CaProvince) -> PersonalAmounts {
    let (support_max, support_free, age_max, age_threshold, age_flat, pension_max, eligible_ppm, other_ppm) = match prov {
        CaProvince::BC => (11_317, 1_132, 5_927, 44_119, 0, 1_000, 120_000, 19_600),
        CaProvince::AB => (22_769, 0, 6_345, 47_234, 0, 1_753, 81_200, 21_800),
        CaProvince::SK => (20_381, 2_038, 5_901, 43_927, 2_569, 1_000, 110_000, 25_190),
        CaProvince::MB => (9_134, 0, 3_728, 27_749, 0, 1_000, 80_000, 7_835),
        CaProvince::ON => (11_029, 1_103, 6_342, 47_210, 0, 1_796, 100_000, 29_863),
        CaProvince::QC => (0, 0, 0, 0, 0, 0, 117_000, 34_200),
        CaProvince::NB => (10_709, 1_072, 6_158, 45_844, 0, 1_000, 140_000, 27_500),
        CaProvince::NS => (11_932, 888, 5_826, 30_828, 0, 1_173, 88_500, 15_000),
        CaProvince::PE => (12_740, 1_274, 6_510, 36_600, 0, 1_000, 105_000, 13_000),
        CaProvince::NL => (9_142, 915, 7_142, 39_138, 0, 1_000, 63_000, 32_000),
        CaProvince::YT => (16_452, 0, 9_208, 46_432, 0, 2_000, 120_200, 6_700),
        CaProvince::NT => (18_198, 0, 8_902, 46_432, 0, 1_000, 115_000, 60_000),
        CaProvince::NU => (19_659, 0, 12_550, 46_432, 0, 2_000, 55_100, 26_100),
    };
    PersonalAmounts { support_max, support_free, age_max, age_threshold, age_flat, pension_max, eligible_ppm, other_ppm }
}

fn cad(dollars: i64) -> Money {
    Money::from_dollars(dollars, Currency::CAD)
}

fn zero() -> Money {
    Money::zero(Currency::CAD)
}

fn over(amount: Money, threshold_dollars: i64) -> Money {
    amount.sub(cad(threshold_dollars)).max_zero()
}

/// Ontario Health Premium by taxable income.
pub(crate) fn ontario_health_premium(taxable: Money) -> Money {
    let step = |base: i64, max: i64, rate_bps: i64, from: i64| {
        cad(base)
            .add(over(taxable, from).mul_bps(rate_bps))
            .min(cad(max))
    };
    match taxable.cents {
        c if c <= 20_000_00 => zero(),
        c if c <= 36_000_00 => step(0, 300, 600, 20_000),
        c if c <= 48_000_00 => step(300, 450, 600, 36_000),
        c if c <= 72_000_00 => step(450, 600, 2_500, 48_000),
        c if c <= 200_000_00 => step(600, 750, 2_500, 72_000),
        _ => step(750, 900, 2_500, 200_000),
    }
}

fn basic_amount(prov: CaProvince, r: &ProvinceRules, i: &ProvinceInput) -> Money {
    match prov {
        CaProvince::YT => i.federal_bpa,
        CaProvince::MB => {
            // $15,780, falling evenly to zero between $200,000 and $400,000 of net income.
            let left = over(cad(400_000), 0)
                .sub(i.net_income)
                .max_zero()
                .min(cad(200_000));
            cad(r.bpa_dollars).mul_ratio(left.cents, 200_000_00)
        }
        _ => cad(r.bpa_dollars),
    }
}

pub(crate) fn calculate(prov: CaProvince, i: &ProvinceInput) -> ProvinceTax {
    let r = rules(prov);
    let quebec = prov == CaProvince::QC;
    let taxable = if quebec {
        i.taxable
            .sub(i.work_income.mul_bps(600).min(cad(1_450)))
            .max_zero()
    } else {
        i.taxable
    };
    let eval = eval_brackets(taxable, r.brackets);
    let bpa = basic_amount(prov, &r, i);

    let floor = i.net_income.mul_bps(300);
    let floor = r.medical_floor_dollars.map_or(floor, |d| floor.min(cad(d)));
    let medical = i.medical.sub(floor).max_zero();

    let first = i.donations.min(cad(200));
    let rest = i.donations.sub(first).max_zero();
    let mut donation_credit = first.mul_bps(r.donation_first_200_bps);
    let top_from = r
        .brackets
        .iter()
        .rev()
        .find_map(|b| b.up_to_dollars)
        .unwrap_or(0);
    let at_top = if r.donation_top_bps.is_some() {
        rest.min(over(taxable, top_from))
    } else {
        zero()
    };
    donation_credit = donation_credit
        .add(at_top.mul_bps(r.donation_top_bps.unwrap_or(0)))
        .add(rest.sub(at_top).mul_bps(r.donation_rest_bps));

    let pa = personal_amounts(prov);
    let support = i.supported_income.map_or(zero(), |income| {
        let max = if prov == CaProvince::YT {
            i.federal_bpa
        } else {
            cad(pa.support_max)
        };
        max.sub(income.sub(cad(pa.support_free)).max_zero())
            .max_zero()
    });
    let age = if i.age_65 {
        crate::ca_2026::age_amount(cad(pa.age_max), pa.age_threshold, i.net_income)
            .add(cad(pa.age_flat))
    } else {
        zero()
    };
    let pension = i.pension.min(cad(pa.pension_max));
    let dividend_credit = i
        .eligible_dividends
        .mul_ratio(pa.eligible_ppm, 1_000_000)
        .add(i.other_dividends.mul_ratio(pa.other_ppm, 1_000_000));

    let credits = if quebec {
        // QPP and EI are already built into Quebec's basic amount.
        bpa.mul_bps(1_400)
            .add(medical.add(i.student_loan_interest).mul_bps(2_000))
            .add(i.tuition.mul_bps(800))
            .add(donation_credit)
    } else {
        let mut base = bpa
            .add(i.cpp_ei)
            .add(medical)
            .add(i.student_loan_interest)
            .add(support)
            .add(age)
            .add(pension);
        if r.tuition_credit {
            base = base.add(i.tuition);
        }
        if prov == CaProvince::YT {
            base = base.add(i.canada_employment);
        }
        let mut c = base.mul_bps(r.credit_bps);
        if prov == CaProvince::AB {
            // Supplemental credit: amounts above the first bracket keep their old 10% value.
            c = c.add(c.sub(cad(61_200).mul_bps(800)).max_zero().mul_bps(2_500));
        }
        c.add(donation_credit)
    };

    let basic_tax = eval.tax.sub(credits).max_zero();
    let mut marginal_bps = eval.marginal_rate_bps;
    let (mut surtax, mut reduction, mut health_premium) = (zero(), zero(), zero());

    match prov {
        CaProvince::ON => {
            surtax = over(basic_tax, 5_818)
                .mul_bps(2_000)
                .add(over(basic_tax, 7_446).mul_bps(3_600));
            let surtax_bps = if basic_tax.cents > 7_446_00 {
                5_600
            } else if basic_tax.cents > 5_818_00 {
                2_000
            } else {
                0
            };
            marginal_bps += (marginal_bps * surtax_bps + 5_000) / 10_000;
            if i.resident {
                let before = basic_tax.add(surtax).sub(dividend_credit).max_zero();
                reduction = cad(600).sub(before).max_zero().min(before);
                health_premium = ontario_health_premium(i.taxable);
            }
        }
        CaProvince::BC if i.resident => {
            let phase_out = over(i.net_income, 25_570).mul_bps(356);
            let before = basic_tax.sub(dividend_credit).max_zero();
            reduction = cad(690).sub(phase_out).max_zero().min(before);
            if phase_out.cents > 0 && phase_out.cents < 690_00 && reduction.cents < before.cents {
                marginal_bps += 356;
            }
        }
        _ => {}
    }

    ProvinceTax {
        gross: eval.tax,
        credits,
        basic_amount: bpa,
        surtax,
        dividend_credit,
        reduction,
        // Ontario's surtax is worked out before the dividend credit comes off
        tax: basic_tax
            .add(surtax)
            .sub(dividend_credit)
            .max_zero()
            .sub(reduction)
            .max_zero(),
        health_premium,
        marginal_bps,
        breakdown: eval.breakdown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CreatorExpenses;
    use crate::ca_2026::{CaReturnInput2026, calculate_ca_2026};

    /// (province, T4 income in dollars, federal tax, provincial tax in cents), worked out separately
    /// with the V x A - KP formulas and constants published in the CRA's T4127 guide.
    #[rustfmt::skip]
    const CRA_FORMULA_RESULTS: &[(CaProvince, i64, i64, i64)] = &[
        (CaProvince::BC, 18000, 0, 0),
        (CaProvince::BC, 30000, 139738, 28250),
        (CaProvince::BC, 65000, 630698, 292974),
        (CaProvince::BC, 120000, 1750261, 766141),
        (CaProvince::BC, 300000, 6966794, 3711289),
        (CaProvince::AB, 18000, 0, 0),
        (CaProvince::AB, 30000, 139738, 41322),
        (CaProvince::AB, 65000, 630698, 306468),
        (CaProvince::AB, 120000, 1750261, 847038),
        (CaProvince::AB, 300000, 6966794, 3102130),
        (CaProvince::SK, 18000, 0, 0),
        (CaProvince::SK, 30000, 139738, 79309),
        (CaProvince::SK, 65000, 630698, 438623),
        (CaProvince::SK, 120000, 1750261, 1114066),
        (CaProvince::SK, 300000, 6966794, 3650212),
        (CaProvince::MB, 18000, 0, 11490),
        (CaProvince::MB, 30000, 139738, 131266),
        (CaProvince::MB, 65000, 630698, 514464),
        (CaProvince::MB, 120000, 1750261, 1291127),
        (CaProvince::MB, 300000, 6966794, 4507379),
        (CaProvince::ON, 18000, 0, 0),
        (CaProvince::ON, 30000, 139738, 105474),
        (CaProvince::ON, 65000, 630698, 341804),
        (CaProvince::ON, 120000, 1750261, 938558),
        (CaProvince::ON, 300000, 6966794, 4442570),
        (CaProvince::NB, 18000, 0, 29891),
        (CaProvince::NB, 30000, 139738, 134140),
        (CaProvince::NB, 65000, 630698, 493673),
        (CaProvince::NB, 120000, 1750261, 1279787),
        (CaProvince::NB, 300000, 6966794, 4527342),
        (CaProvince::NS, 18000, 0, 43175),
        (CaProvince::NS, 30000, 139738, 140660),
        (CaProvince::NS, 65000, 630698, 634744),
        (CaProvince::NS, 120000, 1750261, 1556187),
        (CaProvince::NS, 300000, 6966794, 5202343),
        (CaProvince::PE, 18000, 0, 17517),
        (CaProvince::PE, 30000, 139738, 122875),
        (CaProvince::PE, 65000, 630698, 551080),
        (CaProvince::PE, 120000, 1750261, 1458238),
        (CaProvince::PE, 300000, 6966794, 4944456),
        (CaProvince::NL, 18000, 0, 32624),
        (CaProvince::NL, 30000, 139738, 129110),
        (CaProvince::NL, 65000, 630698, 524862),
        (CaProvince::NL, 120000, 1750261, 1348586),
        (CaProvince::NL, 300000, 6966794, 4635951),
        (CaProvince::YT, 18000, 0, 0),
        (CaProvince::YT, 30000, 139738, 63880),
        (CaProvince::YT, 65000, 630698, 286102),
        (CaProvince::YT, 120000, 1750261, 776604),
        (CaProvince::YT, 300000, 6966794, 2972050),
        (CaProvince::NT, 18000, 0, 0),
        (CaProvince::NT, 30000, 139738, 57444),
        (CaProvince::NT, 65000, 630698, 279031),
        (CaProvince::NT, 120000, 1750261, 790792),
        (CaProvince::NT, 300000, 6966794, 3220807),
        (CaProvince::NU, 18000, 0, 0),
        (CaProvince::NU, 30000, 139738, 33101),
        (CaProvince::NU, 65000, 630698, 188244),
        (CaProvince::NU, 120000, 1750261, 582051),
        (CaProvince::NU, 300000, 6966794, 2495633),
    ];

    fn t4(province: CaProvince, dollars: i64) -> CaReturnInput2026 {
        CaReturnInput2026 {
            province,
            employment_t4_cents: dollars * 100,
            freelance_gross_cents: 0,
            expenses: CreatorExpenses::default(),
            interest_dividends_cents: 0,
            capital_gains_cents: 0,
            rrsp_fhsa_contrib_cents: 0,
            tax_withheld_cents: 0,
            ..Default::default()
        }
    }

    #[test]
    fn every_province_matches_the_cra_payroll_formulas() {
        assert_eq!(CRA_FORMULA_RESULTS.len(), 60);
        for &(prov, income, federal, provincial) in CRA_FORMULA_RESULTS {
            let res = calculate_ca_2026(&t4(prov, income));
            // The CRA rounds its KP constants to the dollar, and the surtax magnifies that slightly.
            let close = |a: i64, b: i64| (a - b).abs() <= 100;
            assert!(
                close(res.federal_tax.cents, federal),
                "{prov:?} {income} federal: {} vs {federal}",
                res.federal_tax.cents
            );
            assert!(
                close(res.regional_tax.cents, provincial),
                "{prov:?} {income} provincial: {} vs {provincial}",
                res.regional_tax.cents
            );
        }
    }

    fn only(
        province: CaProvince,
        f: impl FnOnce(&mut CaReturnInput2026),
    ) -> tc_core::TaxReturnResult {
        let mut i = t4(province, 0);
        f(&mut i);
        calculate_ca_2026(&i)
    }

    /// KPMG Tax Facts 2026-27, "Amount of Dividend Received Tax Free": (province, eligible, other), actual dollars.
    /// Provinces whose low-income reduction TaxCraft leaves out (NB, NS, PE, NL) and Quebec are checked separately.
    #[test]
    fn tax_free_dividends_match_kpmg() {
        for (prov, eligible, other) in [
            (CaProvince::BC, 80_755, 28_265),
            (CaProvince::AB, 80_755, 27_215),
            (CaProvince::SK, 80_755, 23_316),
            (CaProvince::ON, 80_755, 40_279),
            (CaProvince::YT, 80_755, 15_978),
            (CaProvince::NT, 80_755, 40_299),
            (CaProvince::NU, 80_755, 40_299),
        ] {
            // Health premium isn't part of KPMG's figure
            let tax = |f: &dyn Fn(&mut CaReturnInput2026)| {
                let r = only(prov, f);
                r.total_tax.cents
                    - r.find_line("prov.on.health_premium")
                        .map_or(0, |l| l.amount.cents)
            };
            for (what, limit, set) in [
                (
                    "eligible",
                    eligible,
                    (|i, d| i.eligible_dividends_cents = d) as fn(&mut CaReturnInput2026, i64),
                ),
                ("other", other, |i, d| i.other_dividends_cents = d),
            ] {
                let at = tax(&|i| set(i, limit * 100));
                let above = tax(&|i| set(i, (limit + 100) * 100));
                assert!(at <= 100, "{prov:?} {what} {limit}: {at}");
                assert!(above > 100, "{prov:?} {what} {limit}+100: {above}");
            }
        }
    }

    /// KPMG's Manitoba limits include the Family Tax Benefit, 10.8% of ($2,065 less 9% of net income), which
    /// TaxCraft leaves out and warns about. At KPMG's limit, TaxCraft's tax should be exactly that benefit.
    #[test]
    fn manitoba_dividends_match_kpmg_apart_from_the_family_benefit() {
        let eligible = |d: i64| {
            only(CaProvince::MB, |i| i.eligible_dividends_cents = d * 100)
                .total_tax
                .cents
        };
        assert!(eligible(39_981) <= 100 && eligible(40_081) > 100);
        let other = only(CaProvince::MB, |i| i.other_dividends_cents = 15_250_00)
            .total_tax
            .cents;
        let benefit = (2_065_00 - 17_537_50 * 9 / 100) * 108 / 1_000;
        assert!((other - benefit).abs() <= 50, "{other} vs {benefit}");
    }

    /// TaxTips.ca 2026 Ontario combined marginal rates on actual dividends, which include the surtax.
    #[test]
    fn ontario_dividend_marginal_rates() {
        for (salary, eligible, other) in [
            (65_000, 639, 2_028),
            (130_000, 2_538, 3_610),
            (400_000, 3_934, 4_774),
        ] {
            let base = t4(CaProvince::ON, salary);
            let tax = |i: &CaReturnInput2026| {
                let r = calculate_ca_2026(i);
                r.total_tax.cents - r.find_line("prov.on.health_premium").unwrap().amount.cents
            };
            let e = tax(&CaReturnInput2026 {
                eligible_dividends_cents: 1_000_00,
                ..base.clone()
            }) - tax(&base);
            let o = tax(&CaReturnInput2026 {
                other_dividends_cents: 1_000_00,
                ..base.clone()
            }) - tax(&base);
            assert!((e - eligible * 10).abs() <= 20, "{salary} eligible {e}");
            assert!((o - other * 10).abs() <= 20, "{salary} other {o}");
        }
    }

    #[test]
    fn spouse_credit_shrinks_with_their_income() {
        use crate::ca_2026::CaSupport;
        let base = t4(CaProvince::ON, 80_000);
        let saved = |income: i64| {
            let i = CaReturnInput2026 {
                supports: CaSupport::Spouse,
                supported_net_income_cents: income * 100,
                ..base.clone()
            };
            calculate_ca_2026(&base)
                .total_tax
                .sub(calculate_ca_2026(&i).total_tax)
                .cents
        };
        assert_eq!(saved(0), 16_452 * 14 + 11_029 * 505 / 100 + 1);
        assert_eq!(
            saved(5_000),
            (16_452 - 5_000) * 14 + (12_132 - 5_000) * 505 / 100 + 1
        );
        assert_eq!(saved(20_000), 0);
    }

    #[test]
    fn age_and_pension_credits() {
        // $60,000 of pension in Ontario at 65: both age amounts are partly reduced
        let young = only(CaProvince::ON, |i| i.pension_income_cents = 60_000_00);
        let old = only(CaProvince::ON, |i| {
            (i.pension_income_cents, i.age_65) = (60_000_00, true)
        });
        let fed = 9_208_00 - (60_000_00 - 46_432_00) * 15 / 100 + 2_000_00;
        let ont = 6_342_00 - (60_000_00 - 47_210_00) * 15 / 100 + 1_796_00;
        let saved = young.total_tax.sub(old.total_tax).cents;
        assert!(
            (saved - fed * 14 / 100 - ont * 505 / 10_000).abs() <= 2,
            "{saved}"
        );
        // The credit is gone at the published income limit
        let gone = only(CaProvince::ON, |i| {
            (i.pension_income_cents, i.age_65) = (107_820_00, true)
        });
        assert!(gone.find_line("t1.line_30100").is_none());
        // TaxTips.ca: 20.5% + 9.15% bracket, plus 15% of both credit rates
        assert!(
            (old.marginal_rate_bps - (2_965 + 210 + 76)).abs() <= 2,
            "{}",
            old.marginal_rate_bps
        );
    }

    #[test]
    fn oas_is_repaid_above_the_threshold() {
        let oas = |pension: i64| {
            only(CaProvince::BC, |i| {
                (i.pension_income_cents, i.oas_cents, i.age_65) = (pension * 100, 9_000_00, true)
            })
        };
        assert!(oas(86_323).find_line("t1.line_42200").is_none());
        let some = oas(96_323);
        assert_eq!(some.find_line("t1.line_42200").unwrap().amount, cad(1_500));
        assert_eq!(some.taxable_income, cad(105_323 - 1_500));
        assert_eq!(
            oas(300_000).find_line("t1.line_42200").unwrap().amount,
            cad(9_000)
        );
    }

    #[test]
    fn ontario_health_premium_bands() {
        for (income, premium) in [
            (20_000, 0),
            (22_000, 120),
            (30_000, 300),
            (37_000, 360),
            (48_000, 450),
            (48_400, 550),
            (60_000, 600),
            (72_400, 700),
            (150_000, 750),
            (200_400, 850),
            (500_000, 900),
        ] {
            assert_eq!(
                ontario_health_premium(cad(income)),
                cad(premium),
                "{income}"
            );
        }
    }

    #[test]
    fn ontario_top_rate_includes_surtax() {
        // 13.16% x 1.56 = 20.53%, plus 33% federal = 53.53%, Ontario's published top combined rate.
        assert_eq!(
            calculate_ca_2026(&t4(CaProvince::ON, 400_000)).marginal_rate_bps,
            5_353
        );
    }

    #[test]
    fn health_premium_is_not_split_between_provinces() {
        let mut input = t4(CaProvince::ON, 100_000);
        input.multi_prov_allocations = vec![crate::ca_2026::CaProvinceAllocation {
            province: CaProvince::AB,
            share_bps: 4_000,
        }];
        let res = calculate_ca_2026(&input);
        assert_eq!(
            res.find_line("prov.on.health_premium").unwrap().amount,
            cad(750)
        );
        input.province = CaProvince::AB;
        input.multi_prov_allocations[0].province = CaProvince::ON;
        assert!(
            calculate_ca_2026(&input)
                .find_line("prov.on.health_premium")
                .is_none()
        );
    }

    #[test]
    fn provincial_donation_credit_is_included() {
        let base = t4(CaProvince::ON, 80_000);
        let giving = CaReturnInput2026 {
            charity_donations_cents: 1_200_00,
            ..base.clone()
        };
        let saved = calculate_ca_2026(&base).regional_tax.cents
            - calculate_ca_2026(&giving).regional_tax.cents;
        assert_eq!(saved, 10_10 + 111_60);
    }

    #[test]
    fn quebec_uses_its_own_credits_and_worker_deduction() {
        let res = calculate_ca_2026(&t4(CaProvince::QC, 60_000));
        // Enhanced QPP $565; workers' deduction $1,450; 14% to $54,345 then 19%; basic amount $18,952 at 14%.
        let taxable = 60_000_00 - 565_00 - 1_450_00;
        let expected = 54_345 * 14 + (taxable - 54_345_00) * 19 / 100 - 18_952 * 14;
        assert_eq!(res.regional_tax.cents, expected);
    }
}
