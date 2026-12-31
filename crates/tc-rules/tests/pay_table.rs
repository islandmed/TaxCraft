//! The pay slider on taxcraft.app reads its numbers from web/site/pay.js. This keeps them the same as the app's.
//! After a change to the tax rules, run: UPDATE_PAY_TABLE=1 cargo test -p tc-rules --test pay_table

use tc_core::TaxReturnResult;
use tc_rules::ca_2026::{CaProvince, CaReturnInput2026, calculate_ca_2026};
use tc_rules::us_2026::{UsReturnInput2026, calculate_us_2026};

/// The default return with every amount set to zero, then only pay from a job.
fn only_pay<T: Default + serde::Serialize + serde::de::DeserializeOwned>(
    field: &str,
    dollars: i64,
) -> T {
    let mut json = serde_json::to_value(T::default()).unwrap();
    for (name, value) in json.as_object_mut().unwrap() {
        if name.ends_with("_cents") && name != "noa_rrsp_limit_cents" {
            *value = 0.into();
        }
        if name == "expenses" {
            for v in value.as_object_mut().unwrap().values_mut() {
                *v = 0.into();
            }
        }
        if name == "qualifying_children" {
            *value = 0.into();
        }
    }
    json[field] = (dollars * 100).into();
    serde_json::from_value(json).unwrap()
}

/// Whole dollars on a line. Returns leave out lines that are zero.
fn line(res: &TaxReturnResult, id: &str) -> i64 {
    res.find_line(id).map_or(0, |l| (l.amount.cents + 50) / 100)
}

#[test]
fn website_slider_matches_the_app() {
    let pay = || (0..=250).map(|k| k * 1000);
    let us: Vec<i64> = pay()
        .map(|d| {
            let mut input: UsReturnInput2026 = only_pay("wages_w2_cents", d);
            input.state_code = "TX".into();
            line(&calculate_us_2026(&input), "1040.line_16")
        })
        .collect();
    let ca: Vec<i64> = pay()
        .map(|d| {
            let mut input: CaReturnInput2026 = only_pay("employment_t4_cents", d);
            input.province = CaProvince::ON;
            line(&calculate_ca_2026(&input), "t1.line_42000")
        })
        .collect();
    let want = format!(
        "// Federal income tax for each $1,000 of pay, from TaxCraft's own calculator.\n\
         // Made by crates/tc-rules/tests/pay_table.rs, so don't edit it by hand.\n\
         const PAY = {{\n  us: {us:?},\n  ca: {ca:?},\n}};\n"
    );
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../web/site/pay.js");
    if std::env::var_os("UPDATE_PAY_TABLE").is_some() {
        std::fs::write(path, &want).unwrap();
    }
    // Git on Windows checks text files out with \r\n
    let found = std::fs::read_to_string(path).unwrap_or_default();
    assert!(
        found.replace("\r\n", "\n") == want,
        "web/site/pay.js is out of date"
    );
}
