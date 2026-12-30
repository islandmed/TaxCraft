use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Read;
use tc_core::{Currency, FxRate, Money};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CostBasisMethod {
    /// US IRS FIFO + 30-day Wash Sale rule (IRC §1091)
    UsFifoWashSale,
    /// Canada CRA Weighted-Average Adjusted Cost Base (ACB) + 30-day Superficial Loss rule
    CanadaAcbSuperficialLoss,
}

#[derive(Debug, Clone, Deserialize)]
struct CsvTradeRow {
    date: String,
    symbol: String,
    action: String,
    quantity: f64,
    price: f64,
    #[serde(default)]
    fees: f64,
    #[serde(default)]
    currency: String,
    /// Optional trade-date FX rate (CAD per 1 USD, e.g. 1.3850 Bank of Canada daily rate)
    #[serde(default)]
    fx_rate: Option<f64>,
    /// Optional brokerage label (e.g. "Wealthsimple", "Questrade", "IBKR", "Coinbase")
    #[serde(default)]
    brokerage: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TradeAction {
    Buy,
    Sell,
    /// Return of Capital distribution (reduces ACB/basis; excess over ACB triggers immediate capital gain)
    ReturnOfCapital,
}

#[derive(Debug, Clone)]
struct NormalizedTrade {
    day_num: i64,
    date_str: String,
    symbol: String,
    action: TradeAction,
    qty: f64,
    unit_price_cents: i64,
    fees_cents: i64,
    brokerage: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RealizedTrade {
    pub symbol: String,
    pub acquired_date: String,
    pub sold_date: String,
    pub quantity: f64,
    pub proceeds: Money,
    pub cost_basis: Money,
    pub raw_gain_loss: Money,
    pub disallowed_loss: Money,
    pub net_gain_loss: Money,
    pub is_long_term: bool,
    pub wash_or_superficial: bool,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrokerageReport {
    pub method: CostBasisMethod,
    pub currency: Currency,
    pub sources: Vec<String>,
    pub trades_processed: usize,
    pub dispositions: Vec<RealizedTrade>,
    pub total_proceeds: Money,
    pub total_cost_basis: Money,
    pub total_roc_reduction: Money,
    pub short_term_net_gain: Money,
    pub long_term_net_gain: Money,
    pub total_disallowed_loss: Money,
    pub total_net_gain: Money,
    pub wash_sale_count: usize,
}

/// Convert `YYYY-MM-DD` to civil day number (Howard Hinnant algorithm — exact, zero external crates).
fn parse_ymd_days(s: &str) -> Result<i64, String> {
    let parts: Vec<&str> = s.trim().split('-').collect();
    if parts.len() != 3 {
        return Err(format!("Expected YYYY-MM-DD date, got '{s}'"));
    }
    let y: i64 = parts[0].parse().map_err(|_| format!("Bad year in '{s}'"))?;
    let m: i64 = parts[1]
        .parse()
        .map_err(|_| format!("Bad month in '{s}'"))?;
    let d: i64 = parts[2].parse().map_err(|_| format!("Bad day in '{s}'"))?;
    let y_adj = y - if m <= 2 { 1 } else { 0 };
    let era = if y_adj >= 0 { y_adj } else { y_adj - 399 } / 400;
    let yoe = y_adj - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Ok(era * 146_097 + doe - 719_468)
}

fn parse_csv_into_trades<R: Read>(
    reader: R,
    source_name: &str,
    target_currency: Currency,
    default_fx: FxRate,
    out: &mut Vec<NormalizedTrade>,
) -> Result<(), String> {
    let mut rdr = csv::ReaderBuilder::new()
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(reader);

    for res in rdr.deserialize::<CsvTradeRow>() {
        let row = res.map_err(|e| format!("Brokerage CSV '{source_name}' error: {e}"))?;
        let day_num = parse_ymd_days(&row.date)?;
        let row_cur = match row.currency.trim().to_uppercase().as_str() {
            "CAD" | "CA$" => Currency::CAD,
            _ => Currency::USD,
        };
        let row_fx = match row.fx_rate {
            Some(r) if r > 0.2 && r < 5.0 => FxRate {
                cad_per_usd_micro: (r * 1_000_000.0).round() as i64,
                source_note: default_fx.source_note,
            },
            _ => default_fx,
        };
        let price_cents = row_fx
            .convert(
                Money::from_cents((row.price * 100.0).round() as i64, row_cur),
                target_currency,
            )
            .cents;
        let fees_cents = row_fx
            .convert(
                Money::from_cents((row.fees * 100.0).round() as i64, row_cur),
                target_currency,
            )
            .cents;
        let action_up = row.action.trim().to_uppercase();
        let action = match action_up.as_str() {
            "BUY" | "B" | "RSU_VEST" | "VEST" | "REINVEST" | "DRIP" | "STAKE_REWARD" => {
                TradeAction::Buy
            }
            "ROC" | "RETURN_OF_CAPITAL" | "CAP_RETURN" => TradeAction::ReturnOfCapital,
            _ => TradeAction::Sell,
        };
        let brokerage = if row.brokerage.trim().is_empty() {
            source_name.to_string()
        } else {
            row.brokerage.trim().to_string()
        };
        out.push(NormalizedTrade {
            day_num,
            date_str: row.date,
            symbol: row.symbol.trim().to_uppercase(),
            action,
            qty: row.quantity.abs(),
            unit_price_cents: price_cents,
            fees_cents,
            brokerage,
        });
    }
    Ok(())
}

pub fn analyze_brokerage_csv<R: Read>(
    reader: R,
    method: CostBasisMethod,
    fx: FxRate,
) -> Result<BrokerageReport, String> {
    let mut buf = Vec::new();
    let mut r = reader;
    r.read_to_end(&mut buf)
        .map_err(|e| format!("Failed to read brokerage CSV: {e}"))?;
    analyze_brokerage_csvs(&[("Brokerage CSV", buf.as_slice())], method, fx)
}

/// Merges one or more brokerage CSVs (e.g. Wealthsimple + Questrade + IBKR + Coinbase)
/// chronologically before computing cross-brokerage ACB / FIFO, Return of Capital (ROC),
/// per-trade FX, and ±30-day Superficial Loss / Wash Sale rules.
pub fn analyze_brokerage_csvs(
    inputs: &[(&str, &[u8])],
    method: CostBasisMethod,
    fx: FxRate,
) -> Result<BrokerageReport, String> {
    let currency = match method {
        CostBasisMethod::UsFifoWashSale => Currency::USD,
        CostBasisMethod::CanadaAcbSuperficialLoss => Currency::CAD,
    };

    let mut trades = Vec::new();
    let mut sources = Vec::new();
    for (name, bytes) in inputs {
        sources.push((*name).to_string());
        parse_csv_into_trades(*bytes, name, currency, fx, &mut trades)?;
    }

    // Order buys first on same day, then ROC, then sells
    trades.sort_by_key(|t| {
        let ord = match t.action {
            TradeAction::Buy => 0,
            TradeAction::ReturnOfCapital => 1,
            TradeAction::Sell => 2,
        };
        (t.day_num, ord)
    });

    let trades_processed = trades.len();
    let mut dispositions = Vec::new();
    let mut total_roc_reduction = Money::zero(currency);

    match method {
        CostBasisMethod::UsFifoWashSale => {
            #[derive(Clone)]
            struct Lot {
                day_num: i64,
                date_str: String,
                qty: f64,
                unit_basis_cents: f64,
                buy_idx: usize,
            }
            let mut lots_by_sym: BTreeMap<String, Vec<Lot>> = BTreeMap::new();
            let mut pending_basis_adj: BTreeMap<usize, i64> = BTreeMap::new();

            for (idx, tr) in trades.iter().enumerate() {
                match tr.action {
                    TradeAction::Buy => {
                        let adj = pending_basis_adj.remove(&idx).unwrap_or(0) as f64;
                        let total_cost =
                            (tr.qty * tr.unit_price_cents as f64) + tr.fees_cents as f64 + adj;
                        let unit_basis = if tr.qty > 0.0 {
                            total_cost / tr.qty
                        } else {
                            0.0
                        };
                        lots_by_sym.entry(tr.symbol.clone()).or_default().push(Lot {
                            day_num: tr.day_num,
                            date_str: tr.date_str.clone(),
                            qty: tr.qty,
                            unit_basis_cents: unit_basis,
                            buy_idx: idx,
                        });
                    }
                    TradeAction::ReturnOfCapital => {
                        // ROC reduces basis across existing lots; excess over basis triggers capital gain
                        let roc_total = ((if tr.qty > 0.0 { tr.qty } else { 1.0 })
                            * tr.unit_price_cents as f64)
                            .round() as i64;
                        total_roc_reduction =
                            total_roc_reduction.add(Money::from_cents(roc_total.max(0), currency));
                        let mut rem_roc = roc_total.max(0) as f64;
                        let lots = lots_by_sym.entry(tr.symbol.clone()).or_default();
                        for lot in lots.iter_mut() {
                            if rem_roc <= 0.0 {
                                break;
                            }
                            let lot_basis = lot.qty * lot.unit_basis_cents;
                            let reduce = rem_roc.min(lot_basis);
                            if lot.qty > 0.0 {
                                lot.unit_basis_cents = (lot_basis - reduce) / lot.qty;
                            }
                            rem_roc -= reduce;
                        }
                        if rem_roc > 1.0 {
                            let gain_c = rem_roc.round() as i64;
                            dispositions.push(RealizedTrade {
                                symbol: tr.symbol.clone(),
                                acquired_date: "ROC Excess".into(),
                                sold_date: tr.date_str.clone(),
                                quantity: tr.qty,
                                proceeds: Money::from_cents(gain_c, currency),
                                cost_basis: Money::zero(currency),
                                raw_gain_loss: Money::from_cents(gain_c, currency),
                                disallowed_loss: Money::zero(currency),
                                net_gain_loss: Money::from_cents(gain_c, currency),
                                is_long_term: true,
                                wash_or_superficial: false,
                                note: format!("Return of Capital exceeded cost basis ({}) -> taxable capital gain.", tr.brokerage),
                            });
                        }
                    }
                    TradeAction::Sell => {
                        let mut rem = tr.qty;
                        let lots = lots_by_sym.entry(tr.symbol.clone()).or_default();
                        let proceeds_per_unit = if tr.qty > 0.0 {
                            (tr.qty * tr.unit_price_cents as f64 - tr.fees_cents as f64) / tr.qty
                        } else {
                            0.0
                        };

                        let mut i = 0;
                        while rem > 1e-9 && i < lots.len() {
                            let take = rem.min(lots[i].qty);
                            let proceeds_c = (take * proceeds_per_unit).round() as i64;
                            let basis_c = (take * lots[i].unit_basis_cents).round() as i64;
                            let raw_gain_c = proceeds_c - basis_c;
                            let is_lt = (tr.day_num - lots[i].day_num) > 365;

                            let mut disallowed_c = 0i64;
                            let mut wash_flag = false;
                            let mut note = if is_lt {
                                format!("Long-term (>1 yr) [{}]", tr.brokerage)
                            } else {
                                format!("Short-term (<=1 yr) [{}]", tr.brokerage)
                            };

                            if raw_gain_c < 0 {
                                let repl = trades.iter().enumerate().find(|(j, other)| {
                                    *j != lots[i].buy_idx
                                        && other.action == TradeAction::Buy
                                        && other.symbol == tr.symbol
                                        && (other.day_num - tr.day_num).abs() <= 30
                                });
                                if let Some((repl_idx, repl_trade)) = repl {
                                    wash_flag = true;
                                    disallowed_c = raw_gain_c.abs();
                                    note = format!(
                                        "WASH SALE (IRC §1091): repurchased {} on {} via {} (within 30 days). Disallowed loss added to replacement basis.",
                                        repl_trade.symbol,
                                        repl_trade.date_str,
                                        repl_trade.brokerage
                                    );
                                    if repl_idx > idx {
                                        *pending_basis_adj.entry(repl_idx).or_insert(0) +=
                                            disallowed_c;
                                    } else {
                                        for lot in lots.iter_mut() {
                                            if lot.buy_idx == repl_idx && lot.qty > 0.0 {
                                                lot.unit_basis_cents +=
                                                    disallowed_c as f64 / lot.qty;
                                            }
                                        }
                                    }
                                }
                            }

                            dispositions.push(RealizedTrade {
                                symbol: tr.symbol.clone(),
                                acquired_date: lots[i].date_str.clone(),
                                sold_date: tr.date_str.clone(),
                                quantity: take,
                                proceeds: Money::from_cents(proceeds_c, currency),
                                cost_basis: Money::from_cents(basis_c, currency),
                                raw_gain_loss: Money::from_cents(raw_gain_c, currency),
                                disallowed_loss: Money::from_cents(disallowed_c, currency),
                                net_gain_loss: Money::from_cents(
                                    raw_gain_c + disallowed_c,
                                    currency,
                                ),
                                is_long_term: is_lt,
                                wash_or_superficial: wash_flag,
                                note,
                            });

                            lots[i].qty -= take;
                            rem -= take;
                            if lots[i].qty <= 1e-9 {
                                lots.remove(i);
                            } else {
                                i += 1;
                            }
                        }
                    }
                }
            }
        }
        CostBasisMethod::CanadaAcbSuperficialLoss => {
            #[derive(Default)]
            struct AcbPool {
                qty: f64,
                total_acb_cents: f64,
            }
            let mut pools: BTreeMap<String, AcbPool> = BTreeMap::new();
            for (idx, tr) in trades.iter().enumerate() {
                let pool = pools.entry(tr.symbol.clone()).or_default();
                match tr.action {
                    TradeAction::Buy => {
                        pool.qty += tr.qty;
                        pool.total_acb_cents +=
                            tr.qty * tr.unit_price_cents as f64 + tr.fees_cents as f64;
                    }
                    TradeAction::ReturnOfCapital => {
                        // CRA ITA s.53(2)(h) / s.40(3): ROC reduces ACB; negative ACB triggers immediate capital gain and resets ACB to $0
                        let roc_c = ((if tr.qty > 0.0 { tr.qty } else { 1.0 })
                            * tr.unit_price_cents as f64)
                            .round() as i64;
                        total_roc_reduction =
                            total_roc_reduction.add(Money::from_cents(roc_c.max(0), currency));
                        pool.total_acb_cents -= roc_c.max(0) as f64;
                        if pool.total_acb_cents < 0.0 {
                            let excess_gain_c = (-pool.total_acb_cents).round() as i64;
                            pool.total_acb_cents = 0.0;
                            dispositions.push(RealizedTrade {
                                symbol: tr.symbol.clone(),
                                acquired_date: "Negative ACB (ROC)".into(),
                                sold_date: tr.date_str.clone(),
                                quantity: tr.qty,
                                proceeds: Money::from_cents(excess_gain_c, currency),
                                cost_basis: Money::zero(currency),
                                raw_gain_loss: Money::from_cents(excess_gain_c, currency),
                                disallowed_loss: Money::zero(currency),
                                net_gain_loss: Money::from_cents(excess_gain_c, currency),
                                is_long_term: true,
                                wash_or_superficial: false,
                                note: "CRA ITA s.40(3): Return of Capital reduced ACB below $0 -> immediate capital gain (ACB reset to $0).".into(),
                            });
                        }
                    }
                    TradeAction::Sell => {
                        let avg_acb = if pool.qty > 1e-9 {
                            pool.total_acb_cents / pool.qty
                        } else {
                            0.0
                        };
                        let proceeds_c = (tr.qty * tr.unit_price_cents as f64
                            - tr.fees_cents as f64)
                            .round() as i64;
                        let basis_c = (tr.qty * avg_acb).round() as i64;
                        let raw_gain_c = proceeds_c - basis_c;

                        pool.qty = (pool.qty - tr.qty).max(0.0);
                        pool.total_acb_cents = (pool.total_acb_cents - basis_c as f64).max(0.0);

                        let mut disallowed_c = 0i64;
                        let mut sup_flag = false;
                        let mut note = format!(
                            "CRA Weighted-Average ACB [{}] — 50% inclusion",
                            tr.brokerage
                        );

                        if raw_gain_c < 0 {
                            let repl = trades.iter().enumerate().find(|(j, other)| {
                                *j != idx
                                    && other.action == TradeAction::Buy
                                    && other.symbol == tr.symbol
                                    && (other.day_num - tr.day_num).abs() <= 30
                            });
                            if let Some((_, repl_trade)) = repl {
                                sup_flag = true;
                                disallowed_c = raw_gain_c.abs();
                                pool.total_acb_cents += disallowed_c as f64;
                                note = format!(
                                    "SUPERFICIAL LOSS (CRA ITA s.40(2)(g)): acquired {} on {} via {} within ±30 days. Denied loss added to ACB.",
                                    repl_trade.symbol, repl_trade.date_str, repl_trade.brokerage
                                );
                            }
                        }

                        dispositions.push(RealizedTrade {
                            symbol: tr.symbol.clone(),
                            acquired_date: "ACB Pool".into(),
                            sold_date: tr.date_str.clone(),
                            quantity: tr.qty,
                            proceeds: Money::from_cents(proceeds_c, currency),
                            cost_basis: Money::from_cents(basis_c, currency),
                            raw_gain_loss: Money::from_cents(raw_gain_c, currency),
                            disallowed_loss: Money::from_cents(disallowed_c, currency),
                            net_gain_loss: Money::from_cents(raw_gain_c + disallowed_c, currency),
                            is_long_term: true,
                            wash_or_superficial: sup_flag,
                            note,
                        });
                    }
                }
            }
        }
    }

    let mut total_proceeds = Money::zero(currency);
    let mut total_cost_basis = Money::zero(currency);
    let mut short_term_net_gain = Money::zero(currency);
    let mut long_term_net_gain = Money::zero(currency);
    let mut total_disallowed_loss = Money::zero(currency);
    let mut wash_sale_count = 0usize;

    for d in &dispositions {
        total_proceeds = total_proceeds.add(d.proceeds);
        total_cost_basis = total_cost_basis.add(d.cost_basis);
        total_disallowed_loss = total_disallowed_loss.add(d.disallowed_loss);
        if d.wash_or_superficial {
            wash_sale_count += 1;
        }
        if d.is_long_term {
            long_term_net_gain = long_term_net_gain.add(d.net_gain_loss);
        } else {
            short_term_net_gain = short_term_net_gain.add(d.net_gain_loss);
        }
    }
    let total_net_gain = short_term_net_gain.add(long_term_net_gain);

    Ok(BrokerageReport {
        method,
        currency,
        sources,
        trades_processed,
        dispositions,
        total_proceeds,
        total_cost_basis,
        total_roc_reduction,
        short_term_net_gain,
        long_term_net_gain,
        total_disallowed_loss,
        total_net_gain,
        wash_sale_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
date,symbol,action,quantity,price,fees,currency
2024-03-10,AAPL,BUY,50,170.00,0,USD
2026-06-15,AAPL,SELL,50,235.00,10.00,USD
2026-01-15,NVDA,BUY,20,145.00,0,USD
2026-02-05,NVDA,SELL,20,120.00,0,USD
2026-02-20,NVDA,BUY,20,125.00,0,USD
";

    #[test]
    fn detects_us_wash_sale_and_ltcg() {
        let rep = analyze_brokerage_csv(
            SAMPLE.as_bytes(),
            CostBasisMethod::UsFifoWashSale,
            FxRate::default(),
        )
        .unwrap();
        assert_eq!(rep.wash_sale_count, 1);
        assert_eq!(rep.total_disallowed_loss.cents, 500_00);
        assert_eq!(rep.long_term_net_gain.cents, 3_240_00);
        assert_eq!(rep.short_term_net_gain.cents, 0);
    }

    #[test]
    fn detects_canada_acb_superficial_loss() {
        let rep = analyze_brokerage_csv(
            SAMPLE.as_bytes(),
            CostBasisMethod::CanadaAcbSuperficialLoss,
            FxRate::default(),
        )
        .unwrap();
        assert_eq!(rep.wash_sale_count, 1);
        assert_eq!(rep.currency, Currency::CAD);
        assert!(rep.total_disallowed_loss.cents > 0);
    }

    #[test]
    fn canada_acb_tracks_roc_fx_and_cross_brokerage_superficial_loss() {
        // Wealthsimple sells XEQT at a loss, Questrade repurchases XEQT 10 days later + ROC on VFV!
        let ws_csv = "\
date,symbol,action,quantity,price,fees,currency,fx_rate
2025-01-10,XEQT,BUY,100,30.00,0,CAD,
2026-03-01,XEQT,SELL,100,25.00,0,CAD,
2025-05-01,VFV,BUY,10,100.00,0,USD,1.4000
2026-01-15,VFV,ROC,10,5.00,0,CAD,
2026-06-01,VFV,SELL,10,150.00,0,CAD,
";
        let qt_csv = "\
date,symbol,action,quantity,price,fees,currency
2026-03-11,XEQT,BUY,100,26.00,0,CAD
";
        let rep = analyze_brokerage_csvs(
            &[
                ("Wealthsimple", ws_csv.as_bytes()),
                ("Questrade", qt_csv.as_bytes()),
            ],
            CostBasisMethod::CanadaAcbSuperficialLoss,
            FxRate::default(),
        )
        .unwrap();
        assert_eq!(rep.sources.len(), 2);
        // Cross-brokerage superficial loss caught on XEQT ($500 denied!)
        assert_eq!(rep.wash_sale_count, 1);
        assert_eq!(rep.total_disallowed_loss.cents, 500_00);
        // VFV: Bought 10 @ $100 USD * 1.40 = CA$1,400 ACB; ROC of CA$50 drops ACB to CA$1,350; Sold for CA$1,500 -> Gain = CA$150 exact!
        assert_eq!(rep.total_roc_reduction.cents, 50_00);
        assert_eq!(rep.total_net_gain.cents, 150_00);
    }
}
