#![forbid(unsafe_code)]

pub mod business_2026;
pub mod ca_2026;
mod ca_provinces_2026;
pub mod cross_border;
pub mod optimizer;
pub mod retirement_2026;
pub mod us_2026;
pub mod us_states_2026;

use serde::{Deserialize, Serialize};
use tc_core::{Currency, Money};

/// Creator / freelancer expense categories mapped to Schedule C (US) and T2125 (Canada).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CreatorExpenses {
    pub hardware_equipment_cents: i64,
    pub software_cloud_cents: i64,
    pub home_studio_cents: i64,
    pub contractors_cents: i64,
    pub platform_fees_cents: i64,
    pub other_cents: i64,
}

impl CreatorExpenses {
    pub fn total(&self, currency: Currency) -> Money {
        Money::from_cents(
            self.hardware_equipment_cents
                + self.software_cloud_cents
                + self.home_studio_cents
                + self.contractors_cents
                + self.platform_fees_cents
                + self.other_cents,
            currency,
        )
    }

    pub fn summary_parts(&self, currency: Currency) -> Vec<String> {
        let mut out = Vec::new();
        let pairs = [
            ("Hardware/Equipment", self.hardware_equipment_cents),
            ("Software/Cloud/AI", self.software_cloud_cents),
            ("Home Studio", self.home_studio_cents),
            ("Contractors", self.contractors_cents),
            ("Platform/Payment Fees", self.platform_fees_cents),
            ("Other Business", self.other_cents),
        ];
        for (name, cents) in pairs {
            if cents > 0 {
                out.push(format!("{}: {}", name, Money::from_cents(cents, currency)));
            }
        }
        out
    }
}
