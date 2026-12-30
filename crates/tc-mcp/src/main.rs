#![forbid(unsafe_code)]

use serde_json::{Value, json};
use std::io::{self, BufRead, Write};
use tc_core::{Currency, FxRate, WhatIfDiff};
use tc_ingest::brokerage::{CostBasisMethod, analyze_brokerage_csv};
use tc_ingest::import_creator_csv;
use tc_rules::ca_2026::{CaReturnInput2026, calculate_ca_2026};
use tc_rules::cross_border::{CrossBorderInput2026, calculate_cross_border_2026};
use tc_rules::us_2026::{UsReturnInput2026, calculate_us_2026};

fn tool_definitions() -> Value {
    json!([
        {
            "name": "calculate_us_2026",
            "description": "Deterministically calculate a 2026 US Federal 1040 + Schedule C/SE/QBI return in fixed-point integer cents with line-level IRS provenance.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "input": { "type": "object", "description": "UsReturnInput2026 fields (all optional; defaults to sample creator return)" }
                }
            }
        },
        {
            "name": "calculate_ca_2026",
            "description": "Deterministically calculate a 2026 Canada CRA T1 + T2125 + CPP/CPP2 + BC/ON/AB provincial return in fixed-point integer cents with CRA provenance.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "input": { "type": "object", "description": "CaReturnInput2026 fields (province: BC|ON|AB)" }
                }
            }
        },
        {
            "name": "run_what_if",
            "description": "Compare tax savings from adding retirement (RRSP/FHSA or Solo 401k) or creator business expenses.",
            "inputSchema": {
                "type": "object",
                "required": ["country"],
                "properties": {
                    "country": { "type": "string", "enum": ["US", "CA"] },
                    "add_retirement_dollars": { "type": "integer", "default": 10000 },
                    "add_expense_dollars": { "type": "integer", "default": 0 }
                }
            }
        },
        {
            "name": "cross_border_us_ca_2026",
            "description": "Run a side-by-side US <-> Canada 2026 cross-border calculation with FX conversion and Form 1116 Foreign Tax Credit offset.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "input": { "type": "object" }
                }
            }
        },
        {
            "name": "import_creator_csv",
            "description": "Parse a creator/freelancer Stripe/Gumroad/expense CSV string into categorized Schedule C / T2125 totals.",
            "inputSchema": {
                "type": "object",
                "required": ["csv_text"],
                "properties": {
                    "csv_text": { "type": "string" },
                    "currency": { "type": "string", "enum": ["USD", "CAD"], "default": "USD" }
                }
            }
        },
        {
            "name": "analyze_brokerage_csv",
            "description": "Analyze stock/RSU/crypto brokerage CSV using US FIFO + 30-day Wash Sale (IRC 1091) or Canada ACB + 30-day Superficial Loss rules.",
            "inputSchema": {
                "type": "object",
                "required": ["csv_text"],
                "properties": {
                    "csv_text": { "type": "string" },
                    "country": { "type": "string", "enum": ["US", "CA"], "default": "US" }
                }
            }
        }
    ])
}

fn call_tool(name: &str, args: &Value) -> Result<Value, String> {
    match name {
        "calculate_us_2026" => {
            let input: UsReturnInput2026 = args
                .get("input")
                .map(|v| serde_json::from_value(v.clone()))
                .transpose()
                .map_err(|e| format!("Invalid UsReturnInput2026: {e}"))?
                .unwrap_or_default();
            Ok(serde_json::to_value(calculate_us_2026(&input)).unwrap())
        }
        "calculate_ca_2026" => {
            let input: CaReturnInput2026 = args
                .get("input")
                .map(|v| serde_json::from_value(v.clone()))
                .transpose()
                .map_err(|e| format!("Invalid CaReturnInput2026: {e}"))?
                .unwrap_or_default();
            Ok(serde_json::to_value(calculate_ca_2026(&input)).unwrap())
        }
        "run_what_if" => {
            let country = args.get("country").and_then(|v| v.as_str()).unwrap_or("US");
            let add_ret = args
                .get("add_retirement_dollars")
                .and_then(|v| v.as_i64())
                .unwrap_or(10_000);
            let add_exp = args
                .get("add_expense_dollars")
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            let diff = if country.eq_ignore_ascii_case("CA") {
                let base_in = CaReturnInput2026::default();
                let mut next_in = base_in.clone();
                next_in.rrsp_fhsa_contrib_cents += add_ret * 100;
                next_in.expenses.other_cents += add_exp * 100;
                WhatIfDiff::compute(
                    format!("CA +${add_ret} RRSP/FHSA, +${add_exp} expenses"),
                    &calculate_ca_2026(&base_in),
                    &calculate_ca_2026(&next_in),
                )
            } else {
                let base_in = UsReturnInput2026::default();
                let mut next_in = base_in.clone();
                next_in.retirement_contrib_cents += add_ret * 100;
                next_in.expenses.other_cents += add_exp * 100;
                WhatIfDiff::compute(
                    format!("US +${add_ret} Solo 401(k)/IRA, +${add_exp} expenses"),
                    &calculate_us_2026(&base_in),
                    &calculate_us_2026(&next_in),
                )
            };
            Ok(serde_json::to_value(diff).unwrap())
        }
        "cross_border_us_ca_2026" => {
            let input: CrossBorderInput2026 = args
                .get("input")
                .map(|v| serde_json::from_value(v.clone()))
                .transpose()
                .map_err(|e| format!("Invalid CrossBorderInput2026: {e}"))?
                .unwrap_or_default();
            Ok(serde_json::to_value(calculate_cross_border_2026(&input)).unwrap())
        }
        "import_creator_csv" => {
            let csv_text = args
                .get("csv_text")
                .and_then(|v| v.as_str())
                .ok_or("missing csv_text")?;
            let cur = match args
                .get("currency")
                .and_then(|v| v.as_str())
                .unwrap_or("USD")
            {
                "CAD" => Currency::CAD,
                _ => Currency::USD,
            };
            let summary = import_creator_csv(csv_text.as_bytes(), cur, FxRate::default())?;
            Ok(serde_json::to_value(summary).unwrap())
        }
        "analyze_brokerage_csv" => {
            let csv_text = args
                .get("csv_text")
                .and_then(|v| v.as_str())
                .ok_or("missing csv_text")?;
            let method = match args.get("country").and_then(|v| v.as_str()).unwrap_or("US") {
                "CA" => CostBasisMethod::CanadaAcbSuperficialLoss,
                _ => CostBasisMethod::UsFifoWashSale,
            };
            let rep = analyze_brokerage_csv(csv_text.as_bytes(), method, FxRate::default())?;
            Ok(serde_json::to_value(rep).unwrap())
        }
        _ => Err(format!("Unknown tool: {name}")),
    }
}

fn main() {
    let stdin = io::stdin();
    let mut stdout = io::stdout();

    for line in stdin.lock().lines().map_while(Result::ok) {
        if line.trim().is_empty() {
            continue;
        }
        let req: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(_) => continue,
        };
        let id = req.get("id").cloned();
        let method = req.get("method").and_then(|m| m.as_str()).unwrap_or("");

        // Notifications have no id and need no reply
        if id.is_none() {
            continue;
        }
        let id = id.unwrap();

        let resp = match method {
            "initialize" => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "protocolVersion": "2024-11-05",
                    "capabilities": { "tools": {} },
                    "serverInfo": { "name": "taxcraft-mcp", "version": "0.1.0" }
                }
            }),
            "tools/list" => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": { "tools": tool_definitions() }
            }),
            "tools/call" => {
                let params = req.get("params").cloned().unwrap_or(json!({}));
                let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let args = params.get("arguments").cloned().unwrap_or(json!({}));
                match call_tool(name, &args) {
                    Ok(data) => json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": {
                            "content": [{ "type": "text", "text": serde_json::to_string_pretty(&data).unwrap() }]
                        }
                    }),
                    Err(msg) => json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": {
                            "isError": true,
                            "content": [{ "type": "text", "text": msg }]
                        }
                    }),
                }
            }
            _ => json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": -32601, "message": format!("Method not found: {method}") }
            }),
        };

        let _ = writeln!(stdout, "{}", resp);
        let _ = stdout.flush();
    }
}
