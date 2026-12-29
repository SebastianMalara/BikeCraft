//! Arithmetic that reproduces the Python reference bit for bit.
//!
//! The brake checks compare exact decimals (`Decimal(str(float))`) and print
//! floats produced by `math.fsum`, `math.hypot`, `round(x, 9)` and `sum`.
//! Each helper here follows the CPython 3.12 behaviour of the same name.

use std::cmp::Ordering;

pub type V3 = [f64; 3];

/// Exact decimal number: `(-1)^neg * sum(mag[i] * 10^(i + exp))`.
#[derive(Clone, Debug)]
pub struct Dec {
    neg: bool,
    /// Little-endian decimal digits without high zeros; empty is zero.
    mag: Vec<u8>,
    exp: i32,
}

impl Dec {
    fn new(neg: bool, mut mag: Vec<u8>, exp: i32) -> Self {
        while mag.last() == Some(&0) {
            mag.pop();
        }
        Dec {
            neg: neg && !mag.is_empty(),
            mag,
            exp,
        }
    }

    /// `Decimal(text)` for `-0.3`, `79`, `1E-7` and the like.
    pub fn lit(text: &str) -> Self {
        let (neg, body) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let (number, exponent) = body.split_once(['e', 'E']).unwrap_or((body, "0"));
        let (whole, frac) = number.split_once('.').unwrap_or((number, ""));
        let digits: Vec<u8> = whole
            .bytes()
            .chain(frac.bytes())
            .rev()
            .map(|b| b - b'0')
            .collect();
        Dec::new(
            neg,
            digits,
            exponent.parse::<i32>().unwrap_or(0) - frac.len() as i32,
        )
    }

    pub fn int(value: i64) -> Self {
        Dec::lit(&value.to_string())
    }

    /// `Decimal(str(value))`. Python's `str` gives the shortest digits that read back as `value`;
    /// when two candidates of that length tie, it takes the one nearer the exact value (even on a tie).
    pub fn from_f64(value: f64) -> Self {
        let abs = value.abs();
        let shortest = format!("{abs:e}");
        let digits = shortest
            .split('e')
            .next()
            .map_or(1, |m| m.bytes().filter(u8::is_ascii_digit).count());
        let text = format!("{:.*e}", digits - 1, abs);
        let (mantissa, exp) = text.split_once('e').unwrap_or((&text, "0"));
        let frac = mantissa.split_once('.').map_or(0, |(_, f)| f.len() as i32);
        let digits: Vec<u8> = mantissa
            .bytes()
            .filter(|b| *b != b'.')
            .rev()
            .map(|b| b - b'0')
            .collect();
        Dec::new(value < 0.0, digits, exp.parse::<i32>().unwrap_or(0) - frac)
    }

    /// `float(decimal)`: the correctly rounded double.
    pub fn to_f64(&self) -> f64 {
        if self.mag.is_empty() {
            return 0.0;
        }
        let digits: String = self
            .mag
            .iter()
            .rev()
            .map(|d| char::from(b'0' + d))
            .collect();
        let sign = if self.neg { "-" } else { "" };
        format!("{sign}{digits}e{}", self.exp)
            .parse()
            .unwrap_or(f64::NAN)
    }

    fn aligned(&self, exp: i32) -> Vec<u8> {
        if self.mag.is_empty() {
            return Vec::new();
        }
        let mut digits = vec![0; (self.exp - exp) as usize];
        digits.extend_from_slice(&self.mag);
        digits
    }

    /// Exact sum or difference, as comparisons need it.
    fn add_exact(&self, other: &Dec, negate_other: bool) -> Dec {
        let exp = self.exp.min(other.exp);
        let (a, b) = (self.aligned(exp), other.aligned(exp));
        let other_neg = other.neg != negate_other && !other.mag.is_empty();
        if self.neg == other_neg {
            return Dec::new(self.neg, add_mag(&a, &b), exp);
        }
        match cmp_mag(&a, &b) {
            Ordering::Equal => Dec::new(false, Vec::new(), exp),
            Ordering::Greater => Dec::new(self.neg, sub_mag(&a, &b), exp),
            Ordering::Less => Dec::new(other_neg, sub_mag(&b, &a), exp),
        }
    }

    pub fn is_positive(&self) -> bool {
        !self.neg && !self.mag.is_empty()
    }

    /// `max(Decimal(0), self)`.
    pub fn at_least_zero(self) -> Dec {
        if self.neg {
            Dec::new(false, Vec::new(), 0)
        } else {
            self
        }
    }
}

/// Python's default decimal context: 28 significant digits, ties to even.
const PRECISION: usize = 28;

impl Dec {
    /// What `Decimal` arithmetic returns: the exact result rounded to the context precision.
    fn rounded(mut self) -> Dec {
        let drop = self.mag.len().saturating_sub(PRECISION);
        if drop == 0 {
            return self;
        }
        let half = self.mag[drop - 1];
        let below = self.mag[..drop - 1].iter().any(|d| *d != 0);
        let mut kept = self.mag.split_off(drop);
        if half > 5 || (half == 5 && (below || kept[0] % 2 == 1)) {
            let mut carry = true;
            for digit in &mut kept {
                if *digit == 9 {
                    *digit = 0;
                } else {
                    *digit += 1;
                    carry = false;
                    break;
                }
            }
            if carry {
                kept.push(1);
            }
        }
        Dec::new(self.neg, kept, self.exp + drop as i32)
    }
}

impl std::ops::Add for &Dec {
    type Output = Dec;
    fn add(self, rhs: &Dec) -> Dec {
        self.add_exact(rhs, false).rounded()
    }
}

impl std::ops::Sub for &Dec {
    type Output = Dec;
    fn sub(self, rhs: &Dec) -> Dec {
        self.add_exact(rhs, true).rounded()
    }
}

impl PartialEq for Dec {
    fn eq(&self, other: &Dec) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Dec {}

impl PartialOrd for Dec {
    fn partial_cmp(&self, other: &Dec) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Dec {
    fn cmp(&self, other: &Dec) -> Ordering {
        let difference = self.add_exact(other, true);
        if difference.mag.is_empty() {
            Ordering::Equal
        } else if difference.neg {
            Ordering::Less
        } else {
            Ordering::Greater
        }
    }
}

/// Operands come from `Dec::aligned`, so neither has high zeros.
fn cmp_mag(a: &[u8], b: &[u8]) -> Ordering {
    a.len()
        .cmp(&b.len())
        .then_with(|| a.iter().rev().cmp(b.iter().rev()))
}

fn add_mag(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(a.len().max(b.len()) + 1);
    let mut carry = 0;
    for i in 0..a.len().max(b.len()) {
        let sum = a.get(i).copied().unwrap_or(0) + b.get(i).copied().unwrap_or(0) + carry;
        out.push(sum % 10);
        carry = sum / 10;
    }
    out.push(carry);
    out
}

/// `a - b` for `a >= b`.
fn sub_mag(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(a.len());
    let mut borrow = 0i8;
    for (i, digit) in a.iter().enumerate() {
        let mut value = *digit as i8 - borrow - b.get(i).copied().unwrap_or(0) as i8;
        borrow = i8::from(value < 0);
        if value < 0 {
            value += 10;
        }
        out.push(value as u8);
    }
    out
}

/// `round(value, 9)`: the nearest double of the correctly rounded decimal.
pub fn round9(value: f64) -> f64 {
    format!("{value:.9}").parse().unwrap_or(value)
}

/// `math.fsum`: the exactly rounded sum (Shewchuk partials, half-even finish).
pub fn fsum(values: &[f64]) -> f64 {
    let mut partials: Vec<f64> = Vec::new();
    for &value in values {
        let mut x = value;
        let mut kept = 0;
        for j in 0..partials.len() {
            let mut y = partials[j];
            if x.abs() < y.abs() {
                std::mem::swap(&mut x, &mut y);
            }
            let hi = x + y;
            let lo = y - (hi - x);
            if lo != 0.0 {
                partials[kept] = lo;
                kept += 1;
            }
            x = hi;
        }
        partials.truncate(kept);
        partials.push(x);
    }
    let Some(mut hi) = partials.pop() else {
        return 0.0;
    };
    let mut lo = 0.0;
    while let Some(y) = partials.pop() {
        let x = hi;
        hi = x + y;
        lo = y - (hi - x);
        if lo != 0.0 {
            break;
        }
    }
    if let Some(&next) = partials.last() {
        let half = (lo < 0.0 && next < 0.0) || (lo > 0.0 && next > 0.0);
        if half {
            let doubled = lo * 2.0;
            let x = hi + doubled;
            if doubled == x - hi {
                hi = x;
            }
        }
    }
    hi
}

/// `sum()` of floats, which since Python 3.12 is Neumaier-compensated.
fn py_sum(values: &[f64]) -> f64 {
    let Some((&first, rest)) = values.split_first() else {
        return 0.0;
    };
    let (mut total, mut compensation) = (first, 0.0);
    for &x in rest {
        let t = total + x;
        compensation += if total.abs() >= x.abs() {
            (total - t) + x
        } else {
            (x - t) + total
        };
        total = t;
    }
    if compensation != 0.0 && compensation.is_finite() {
        total + compensation
    } else {
        total
    }
}

fn dl_mul(x: f64, y: f64) -> (f64, f64) {
    let z = x * y;
    (z, x.mul_add(y, -z))
}

fn dl_fast_sum(a: f64, b: f64) -> (f64, f64) {
    let x = a + b;
    (x, (a - x) + b)
}

/// `frexp(x).1` for a positive finite double.
fn frexp_exponent(x: f64) -> i32 {
    let bits = x.to_bits();
    let biased = ((bits >> 52) & 0x7ff) as i32;
    if biased != 0 {
        return biased - 1022;
    }
    let mantissa = bits & ((1 << 52) - 1);
    (63 - mantissa.leading_zeros() as i32) - 1073
}

fn vector_norm(values: &mut [f64], max: f64) -> f64 {
    if max.is_infinite() || max == 0.0 || values.len() <= 1 {
        return max;
    }
    let max_e = frexp_exponent(max);
    if max_e < -1023 {
        for value in values.iter_mut() {
            *value /= f64::MIN_POSITIVE;
        }
        return f64::MIN_POSITIVE * vector_norm(values, max / f64::MIN_POSITIVE);
    }
    let scale = f64::from_bits(((1023 - max_e) as u64) << 52);
    let (mut csum, mut frac1, mut frac2) = (1.0, 0.0, 0.0);
    for &value in values.iter() {
        let x = value * scale;
        let (hi, lo) = dl_mul(x, x);
        let (sum, error) = dl_fast_sum(csum, hi);
        csum = sum;
        frac1 += lo;
        frac2 += error;
    }
    let mut h = (csum - 1.0 + (frac1 + frac2)).sqrt();
    let (hi, lo) = dl_mul(-h, h);
    let (sum, error) = dl_fast_sum(csum, hi);
    csum = sum;
    frac1 += lo;
    frac2 += error;
    h += (csum - 1.0 + (frac1 + frac2)) / (2.0 * h);
    h / scale
}

/// `math.hypot(*values)`.
pub fn hypot(values: &[f64]) -> f64 {
    // Every caller has two or three components.
    let mut abs = [0.0; 3];
    let abs = &mut abs[..values.len()];
    for (slot, value) in abs.iter_mut().zip(values) {
        *slot = value.abs();
    }
    let max = abs.iter().copied().fold(0.0, f64::max);
    vector_norm(abs, max)
}

/// `math.dist(a, b)`.
pub fn dist(a: &V3, b: &V3) -> f64 {
    hypot(&[a[0] - b[0], a[1] - b[1], a[2] - b[2]])
}

pub fn sub(a: &V3, b: &V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn neg(a: &V3) -> V3 {
    [-a[0], -a[1], -a[2]]
}

pub fn cross(a: &V3, b: &V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// `math.fsum` of the componentwise products.
pub fn dot(a: &V3, b: &V3) -> f64 {
    fsum(&[a[0] * b[0], a[1] * b[1], a[2] * b[2]])
}

/// `geometry.unit`: multiplies by the reciprocal of a `sum`-based norm.
pub fn unit(a: &V3) -> V3 {
    let norm = py_sum(&[a[0] * a[0], a[1] * a[1], a[2] * a[2]]).sqrt();
    let scale = 1.0 / norm;
    [a[0] * scale, a[1] * scale, a[2] * scale]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimals_are_exact() {
        let sum = &Dec::from_f64(0.1) + &Dec::from_f64(0.2);
        assert_eq!(sum, Dec::lit("0.3"));
        assert_eq!(sum.to_f64(), 0.3);
        let tiny = &Dec::from_f64(80.0) - &Dec::from_f64(1e-20);
        assert!(tiny < Dec::lit("80"));
        assert_eq!(Dec::from_f64(1.5e-7), Dec::lit("0.00000015"));
        assert_eq!(Dec::from_f64(-0.0), Dec::lit("0"));
        assert_eq!((&Dec::lit("79.5") - &Dec::lit("0.5")).to_f64(), 79.0);
        assert_eq!((&Dec::lit("-0.3") + &Dec::lit("0.1")).to_f64(), -0.2);
        assert!(Dec::lit("0.001").is_positive() && !Dec::lit("-1").is_positive());
        assert_eq!(
            (&Dec::lit("1") - &Dec::lit("3")).at_least_zero(),
            Dec::lit("0")
        );
    }

    #[test]
    fn python_rounding_and_sums() {
        // Python: round(0.0009765625, 9) == 0.000976562 (exact tie, half-even)
        assert_eq!(round9(0.0009765625), 0.000976562);
        assert_eq!(round9(2.5e-10), 0.0);
        assert_eq!(round9(16.0000000004), 16.0);
        // Python: math.fsum([0.1] * 10) == 1.0, sum([0.1] * 10) != 1.0
        assert_eq!(fsum(&[0.1; 10]), 1.0);
        assert_eq!(fsum(&[1e100, 1.0, -1e100]), 1.0);
        // Python: math.hypot(3, 4) == 5.0; math.dist((0, 0, 0), (1, 1, 1)) == 1.7320508075688772
        assert_eq!(hypot(&[3.0, 4.0]), 5.0);
        assert_eq!(dist(&[0.0; 3], &[1.0; 3]), 1.7320508075688772);
    }

    fn numeric_fixture() -> serde_json::Value {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/mcp_parity/brake_mount_check_numeric.json");
        serde_json::from_str(&std::fs::read_to_string(path).expect("numeric fixture"))
            .expect("json")
    }

    /// Python's own results (tests/fixtures/mcp_parity/brake_mount_check_numeric.json), bit for bit.
    #[test]
    fn float_helpers_match_python_exactly() {
        let v3 = |x: &serde_json::Value| -> V3 {
            std::array::from_fn(|i| x[i].as_f64().expect("number"))
        };
        let number = |row: &serde_json::Value, key: &str| row[key].as_f64().expect("number");
        for row in numeric_fixture()["floats"].as_array().expect("floats") {
            let (v, w) = (v3(&row["v"]), v3(&row["w"]));
            assert_eq!(hypot(&v), number(row, "hypot"), "hypot {v:?}");
            assert_eq!(dist(&v, &w), number(row, "dist"), "dist {v:?} {w:?}");
            assert_eq!(dot(&v, &w), number(row, "dot"), "dot {v:?} {w:?}");
            assert_eq!(unit(&v), v3(&row["unit"]), "unit {v:?}");
            assert_eq!(round9(v[0]), number(row, "round9"), "round9 {v:?}");
        }
    }

    /// `Decimal(str(float))` and Python's 28-digit, half-even `+` and `-`.
    #[test]
    fn decimal_helpers_match_python_exactly() {
        let text = |row: &serde_json::Value, key: &str| row[key].as_str().expect("text").to_owned();
        for row in numeric_fixture()["decimals"].as_array().expect("decimals") {
            let (a, b) = (row["a"].as_f64().expect("a"), row["b"].as_f64().expect("b"));
            let (da, db) = (Dec::from_f64(a), Dec::from_f64(b));
            assert_eq!(da, Dec::lit(&text(row, "repr_a")), "digits of {a:?}");
            assert_eq!(db, Dec::lit(&text(row, "repr_b")), "digits of {b:?}");
            assert_eq!(&da + &db, Dec::lit(&text(row, "sum")), "{a:?} + {b:?}");
            assert_eq!(&da - &db, Dec::lit(&text(row, "diff")), "{a:?} - {b:?}");
        }
    }
}
