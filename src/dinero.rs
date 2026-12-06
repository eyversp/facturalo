//! Dinero en enteros (la unidad menor de cada moneda: pesos para COP, centavos para USD/EUR/MXN). Nunca f64.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, Serialize, Deserialize)]
pub enum Moneda {
    #[default]
    Cop,
    Usd,
    Eur,
    Mxn,
}

impl Moneda {
    pub const TODAS: [Moneda; 4] = [Moneda::Cop, Moneda::Usd, Moneda::Eur, Moneda::Mxn];

    pub fn codigo(self) -> &'static str {
        match self {
            Moneda::Cop => "COP",
            Moneda::Usd => "USD",
            Moneda::Eur => "EUR",
            Moneda::Mxn => "MXN",
        }
    }
    fn simbolo(self) -> &'static str {
        match self {
            Moneda::Cop => "$",
            Moneda::Usd => "US$",
            Moneda::Eur => "€",
            Moneda::Mxn => "MX$",
        }
    }
    pub fn decimales(self) -> usize {
        if self == Moneda::Cop { 0 } else { 2 }
    }
    fn sep_miles(self) -> char {
        if matches!(self, Moneda::Cop | Moneda::Eur) { '.' } else { ',' }
    }
    fn sep_dec(self) -> char {
        if matches!(self, Moneda::Cop | Moneda::Eur) { ',' } else { '.' }
    }

    /// Número sin símbolo ni miles: «1234567» o «1234,50». Sirve para CSV y campos de edición.
    pub fn plano(self, v: i64) -> String {
        let d = self.decimales();
        let abs = v.unsigned_abs();
        let signo = if v < 0 { "-" } else { "" };
        if d == 0 {
            return format!("{signo}{abs}");
        }
        let escala = 10u64.pow(d as u32);
        format!("{signo}{}{}{:0w$}", abs / escala, self.sep_dec(), abs % escala, w = d)
    }

    /// «$ 1.234.567» (COP) con miles agrupados.
    pub fn fmt(self, v: i64) -> String {
        let plano = self.plano(v.abs());
        let (ent, dec) = match plano.split_once(self.sep_dec()) {
            Some((e, d)) => (e.to_string(), Some(d.to_string())),
            None => (plano, None),
        };
        let mut agrupado = String::new();
        for (i, c) in ent.chars().enumerate() {
            if i > 0 && (ent.len() - i) % 3 == 0 {
                agrupado.push(self.sep_miles());
            }
            agrupado.push(c);
        }
        if let Some(d) = dec {
            agrupado.push(self.sep_dec());
            agrupado.push_str(&d);
        }
        format!("{}{} {}", if v < 0 { "-" } else { "" }, self.simbolo(), agrupado)
    }

    /// Lee lo que escribe una persona: «1.234.567», «$ 1234», «12,5» (según la moneda). None si no es un número o desborda.
    pub fn parse(self, s: &str) -> Option<i64> {
        let neg = s.trim_start().starts_with('-');
        let mut ent = String::new();
        let mut dec = String::new();
        let mut en_dec = false;
        for c in s.chars() {
            if c.is_ascii_digit() {
                if en_dec { dec.push(c) } else { ent.push(c) }
            } else if c == self.sep_dec() {
                if en_dec {
                    return None;
                }
                en_dec = true;
            } else if c != self.sep_miles() && !c.is_whitespace() && !"$€-USMX".contains(c) {
                return None;
            }
        }
        if ent.is_empty() && dec.is_empty() {
            return None;
        }
        let d = self.decimales();
        let mut frac: Vec<u8> = dec.bytes().map(|b| b - b'0').collect();
        let redondeo = frac.get(d).is_some_and(|&x| x >= 5) as i64;
        frac.resize(d, 0);
        let mut v: i64 = if ent.is_empty() { 0 } else { ent.parse().ok()? };
        for f in frac {
            v = v.checked_mul(10)?.checked_add(f as i64)?;
        }
        v = v.checked_add(redondeo)?;
        Some(if neg { -v } else { v })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cop_con_miles_colombianos() {
        assert_eq!(Moneda::Cop.fmt(0), "$ 0");
        assert_eq!(Moneda::Cop.fmt(999), "$ 999");
        assert_eq!(Moneda::Cop.fmt(1_234_567), "$ 1.234.567");
        assert_eq!(Moneda::Cop.fmt(-50_000), "-$ 50.000");
        assert_eq!(Moneda::Cop.plano(1_234_567), "1234567");
    }

    #[test]
    fn monedas_con_centavos() {
        assert_eq!(Moneda::Usd.fmt(123_456), "US$ 1,234.56");
        assert_eq!(Moneda::Eur.fmt(5), "€ 0,05");
        assert_eq!(Moneda::Usd.fmt(-1), "-US$ 0.01");
        assert_eq!(Moneda::Eur.plano(150_000), "1500,00");
    }

    #[test]
    fn lee_lo_que_escribe_la_gente() {
        assert_eq!(Moneda::Cop.parse("1.234.567"), Some(1_234_567));
        assert_eq!(Moneda::Cop.parse("$ 12.000"), Some(12_000));
        assert_eq!(Moneda::Cop.parse("1234,6"), Some(1235));
        assert_eq!(Moneda::Cop.parse("-500"), Some(-500));
        assert_eq!(Moneda::Usd.parse("1,234.5"), Some(123_450));
        assert_eq!(Moneda::Usd.parse("0.05"), Some(5));
        assert_eq!(Moneda::Eur.parse("12,345"), Some(1235));
        assert_eq!(Moneda::Cop.parse(""), None);
        assert_eq!(Moneda::Cop.parse("abc"), None);
        assert_eq!(Moneda::Cop.parse("1,2,3"), None);
        assert_eq!(Moneda::Cop.parse("99999999999999999999"), None);
    }

    #[test]
    fn ida_y_vuelta() {
        for m in Moneda::TODAS {
            for v in [0, 1, 99, 100, 12_345, 1_000_000, -777] {
                assert_eq!(m.parse(&m.plano(v)), Some(v), "{m:?} {v}");
                assert_eq!(m.parse(&m.fmt(v)), Some(v), "{m:?} {v}");
            }
        }
    }
}
