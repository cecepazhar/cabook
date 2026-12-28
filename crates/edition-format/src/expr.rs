//! Formula grammar of the format document, section 10. Evaluation lives in `planner-engine`.

use std::collections::BTreeSet;

pub const MAX_LEN: usize = 200;
const MAX_DEPTH: usize = 64;

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    /// Decimal literal, kept as text so no binary float is ever involved.
    Num(String),
    Var(String),
    Neg(Box<Expr>),
    Bin(&'static str, Box<Expr>, Box<Expr>),
    Call(&'static str, Vec<Expr>),
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(String),
    Name(String),
    Op(&'static str),
}

const OPS: [&str; 13] = [
    ">=", "<=", "==", "!=", "-", "+", "*", "/", "(", ")", ",", "<", ">",
];

fn lex(s: &str) -> Result<Vec<Tok>, String> {
    let b = s.as_bytes();
    let mut i = 0;
    let mut out = Vec::new();
    while i < b.len() {
        let c = b[i];
        if c.is_ascii_whitespace() {
            i += 1;
        } else if c.is_ascii_digit() {
            let start = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            if i + 1 < b.len() && b[i] == b'.' && b[i + 1].is_ascii_digit() {
                i += 1;
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
            }
            out.push(Tok::Num(s[start..i].to_string()));
        } else if c.is_ascii_lowercase() {
            let start = i;
            while i < b.len()
                && (b[i].is_ascii_lowercase() || b[i].is_ascii_digit() || b[i] == b'_')
            {
                i += 1;
            }
            out.push(Tok::Name(s[start..i].to_string()));
        } else {
            let op = OPS
                .iter()
                .find(|op| b[i..].starts_with(op.as_bytes()))
                .ok_or_else(|| format!("unknown character at byte {i} in {s:?}"))?;
            out.push(Tok::Op(op));
            i += op.len();
        }
    }
    Ok(out)
}

struct Parser {
    toks: Vec<Tok>,
    pos: usize,
    depth: usize,
    names: BTreeSet<String>,
}

impl Parser {
    /// The operator or keyword at the cursor, if it is one of `set`.
    fn eat(&mut self, set: &[&'static str]) -> Option<&'static str> {
        let found = match self.toks.get(self.pos)? {
            Tok::Op(o) => set.iter().find(|s| *s == o),
            Tok::Name(n) => set.iter().find(|s| **s == n.as_str()),
            Tok::Num(_) => None,
        }
        .copied();
        if found.is_some() {
            self.pos += 1;
        }
        found
    }

    fn level(&mut self, level: usize) -> Result<Expr, String> {
        const LEVELS: [&[&str]; 5] = [
            &["or"],
            &["and"],
            &[">", "<", ">=", "<=", "==", "!="],
            &["+", "-"],
            &["*", "/"],
        ];
        if level == LEVELS.len() {
            return self.atom();
        }
        let mut left = self.level(level + 1)?;
        let mut links = 0;
        while let Some(op) = self.eat(LEVELS[level]) {
            links += 1;
            if links > MAX_DEPTH {
                return Err("formula is too deep".into());
            }
            let right = self.level(level + 1)?;
            left = Expr::Bin(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn atom(&mut self) -> Result<Expr, String> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err("formula is too deep".into());
        }
        let tok = self
            .toks
            .get(self.pos)
            .cloned()
            .ok_or("formula is incomplete")?;
        self.pos += 1;
        let out = match tok {
            Tok::Num(n) => Expr::Num(n),
            Tok::Op("(") => {
                let e = self.level(0)?;
                self.eat(&[")"]).ok_or("expected )")?;
                e
            }
            Tok::Op("-") => Expr::Neg(Box::new(self.atom()?)),
            Tok::Name(n) if n != "and" && n != "or" => {
                if self.eat(&["("]).is_some() {
                    let (name, lo, hi) = match n.as_str() {
                        "if" => ("if", 3, 3),
                        "min" => ("min", 2, 9),
                        "max" => ("max", 2, 9),
                        "round" => ("round", 1, 1),
                        _ => return Err(format!("unknown function: {n}")),
                    };
                    let mut args = vec![self.level(0)?];
                    while self.eat(&[","]).is_some() {
                        args.push(self.level(0)?);
                    }
                    self.eat(&[")"]).ok_or("expected )")?;
                    if args.len() < lo || args.len() > hi {
                        return Err(format!("wrong number of arguments for {name}"));
                    }
                    Expr::Call(name, args)
                } else {
                    self.names.insert(n.clone());
                    Expr::Var(n)
                }
            }
            _ => return Err("formula is incomplete".into()),
        };
        self.depth -= 1;
        Ok(out)
    }
}

/// Parses a formula and returns it with the variable names it uses.
pub fn parse(s: &str) -> Result<(Expr, BTreeSet<String>), String> {
    if s.chars().count() > MAX_LEN {
        return Err(format!("formula is longer than {MAX_LEN} characters"));
    }
    let mut p = Parser {
        toks: lex(s)?,
        pos: 0,
        depth: 0,
        names: BTreeSet::new(),
    };
    let e = p.level(0)?;
    if p.pos != p.toks.len() {
        return Err(format!("unexpected text after formula {s:?}"));
    }
    Ok((e, p.names))
}
