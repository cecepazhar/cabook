//! Decimal evaluation. Empty input is 0, division by zero is null, and null spreads.

use edition_format::Format;
use edition_format::expr::Expr;
use rust_decimal::{Decimal, RoundingStrategy};
use std::collections::BTreeMap;
use std::str::FromStr;

pub fn parse_decimal(s: &str) -> Option<Decimal> {
    Decimal::from_str(s)
        .ok()
        .or_else(|| Decimal::from_scientific(s).ok())
}

fn round(d: Decimal) -> Decimal {
    d.round_dp_with_strategy(0, RoundingStrategy::MidpointAwayFromZero)
}

fn truth(b: bool) -> Decimal {
    if b { Decimal::ONE } else { Decimal::ZERO }
}

/// A variable that is absent is an empty input and counts as 0. A variable that is
/// present with `None` is a null result and spreads.
pub fn eval(e: &Expr, vars: &BTreeMap<String, Option<Decimal>>) -> Option<Decimal> {
    match e {
        Expr::Num(n) => parse_decimal(n),
        Expr::Var(name) => match vars.get(name) {
            Some(v) => *v,
            None => Some(Decimal::ZERO),
        },
        Expr::Neg(a) => eval(a, vars).map(|v| -v),
        Expr::Bin(op, a, b) => {
            let (a, b) = (eval(a, vars)?, eval(b, vars)?);
            match *op {
                "+" => a.checked_add(b),
                "-" => a.checked_sub(b),
                "*" => a.checked_mul(b),
                "/" => a.checked_div(b),
                ">" => Some(truth(a > b)),
                "<" => Some(truth(a < b)),
                ">=" => Some(truth(a >= b)),
                "<=" => Some(truth(a <= b)),
                "==" => Some(truth(a == b)),
                "!=" => Some(truth(a != b)),
                "and" => Some(truth(!a.is_zero() && !b.is_zero())),
                "or" => Some(truth(!a.is_zero() || !b.is_zero())),
                _ => None,
            }
        }
        Expr::Call(name, args) => match *name {
            "if" => {
                let [c, a, b] = args.as_slice() else {
                    return None;
                };
                if eval(c, vars)?.is_zero() {
                    eval(b, vars)
                } else {
                    eval(a, vars)
                }
            }
            "round" => eval(args.first()?, vars).map(round),
            "min" | "max" => {
                let mut values = args.iter().map(|a| eval(a, vars));
                let mut best = values.next()??;
                for v in values {
                    let v = v?;
                    best = if *name == "min" {
                        best.min(v)
                    } else {
                        best.max(v)
                    };
                }
                Some(best)
            }
            _ => None,
        },
    }
}

/// Applies the output format: money is whole rupiah.
pub fn finish(value: Option<Decimal>, format: Format) -> Option<Decimal> {
    value.map(|v| if format == Format::Money { round(v) } else { v }.normalize())
}
