use std::cmp::Ordering;

// The scaled binary values used by the Java 8 conversion fit in 1,280 bits.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Wide([u32; 40]);

impl Wide {
    fn scaled(value: u64, fives: u32, twos: u32) -> Self {
        let mut result = Self([0; 40]);
        result.0[0] = value as u32;
        result.0[1] = (value >> 32) as u32;
        let mut fives = fives;
        while fives >= 13 {
            result.multiply(1_220_703_125);
            fives -= 13;
        }
        result.multiply(5_u32.pow(fives));
        let words = (twos / 32) as usize;
        let bits = twos % 32;
        result.0.copy_within(..40 - words, words);
        result.0[..words].fill(0);
        if bits != 0 {
            let mut carry = 0_u64;
            for word in &mut result.0 {
                let shifted = (u64::from(*word) << bits) | carry;
                *word = shifted as u32;
                carry = shifted >> 32;
            }
        }
        result
    }

    fn multiply(&mut self, factor: u32) {
        let mut carry = 0_u64;
        for word in &mut self.0 {
            let product = u64::from(*word) * u64::from(factor) + carry;
            *word = product as u32;
            carry = product >> 32;
        }
    }

    fn compare(&self, other: &Self) -> Ordering {
        self.0.iter().rev().cmp(other.0.iter().rev())
    }

    fn subtract(&mut self, other: &Self) {
        let mut borrow = false;
        for (word, &subtrahend) in self.0.iter_mut().zip(&other.0) {
            let (difference, first) = word.overflowing_sub(subtrahend);
            let (difference, second) = difference.overflowing_sub(u32::from(borrow));
            *word = difference;
            borrow = first || second;
        }
    }

    fn signed_low(&self, width: u32) -> i64 {
        let low = u64::from(self.0[0]) | (u64::from(self.0[1]) << 32);
        if width == 32 {
            i64::from(low as i32)
        } else {
            low as i64
        }
    }
}

fn rounded_signed(value: i64, width: u32) -> i64 {
    if width == 32 {
        i64::from(value as i32)
    } else {
        value
    }
}

fn render(sign: &str, digits: Vec<u8>, exp: i32) -> String {
    if (-3..7).contains(&exp) {
        let point = exp + 1;
        let digits: String = digits.into_iter().map(|d| char::from(b'0' + d)).collect();
        if point <= 0 {
            format!("{sign}0.{}{digits}", "0".repeat((-point) as usize))
        } else if point as usize >= digits.len() {
            format!(
                "{sign}{digits}{}.0",
                "0".repeat(point as usize - digits.len())
            )
        } else {
            let (a, b) = digits.split_at(point as usize);
            format!("{sign}{a}.{b}")
        }
    } else {
        let first = digits[0];
        let fraction: String = digits[1..].iter().map(|d| char::from(b'0' + d)).collect();
        format!(
            "{sign}{}.{}E{exp}",
            char::from(b'0' + first),
            if fraction.is_empty() { "0" } else { &fraction }
        )
    }
}

fn five_bits(n: u32) -> i32 {
    if n == 0 {
        0
    } else if n <= 26 {
        (5_u64.pow(n)).ilog2() as i32 + 1
    } else {
        (n * 3) as i32
    }
}

pub(in crate::interpreter) fn java_double_to_string(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_owned();
    }
    if value == f64::INFINITY {
        return "Infinity".to_owned();
    }
    if value == f64::NEG_INFINITY {
        return "-Infinity".to_owned();
    }
    if value == 0.0 {
        return if value.is_sign_negative() {
            "-0.0"
        } else {
            "0.0"
        }
        .to_owned();
    }
    let sign = if value.is_sign_negative() { "-" } else { "" };
    let value = value.abs();
    let bits = value.to_bits();
    let raw_exp = (bits >> 52) as i32;
    let frac = bits & ((1_u64 << 52) - 1);
    let (bin_exp, normalized, significant) = if raw_exp == 0 {
        let count = 64 - frac.leading_zeros() as i32;
        (count - 1075, frac << (53 - count), count)
    } else {
        (raw_exp - 1023, (1 << 52) | frac, 53)
    };
    if (0..=62).contains(&bin_exp) && value.fract() == 0.0 {
        let p2 = bin_exp - 54;
        let insignificant = if p2 > 1 { (1_u64 << p2).ilog10() } else { 0 };
        let scale = 10_u64.pow(insignificant);
        let integer = (value as u64 + scale / 2) / scale;
        let text = integer.to_string();
        let exp = text.len() as i32 - 1 + insignificant as i32;
        let digits = text
            .trim_end_matches('0')
            .bytes()
            .map(|c| c - b'0')
            .collect();
        return render(sign, digits, exp);
    }
    // Studio 2.7.5 bundles Java 8. Its decimal conversion uses a symmetric
    // half-ULP interval, narrowed again for powers of two.
    let fraction_bits = 53 - normalized.trailing_zeros() as i32;
    let tiny = (fraction_bits - bin_exp - 1).max(0);
    let d2 = f64::from_bits((1023_u64 << 52) | (normalized & ((1_u64 << 52) - 1)));
    let mut exp = ((d2 - 1.5) * 0.289529654 + 0.176091259 + f64::from(bin_exp) * 0.301029995663981)
        .floor() as i32;
    let b5 = (-exp).max(0);
    let s5 = exp.max(0);
    let mut b2 = b5 + tiny + bin_exp;
    let mut s2 = s5 + tiny;
    let mut m2 = b2 - significant;
    b2 -= fraction_bits - 1;
    let common = b2.min(s2);
    b2 -= common;
    s2 -= common;
    m2 -= common;
    if fraction_bits == 1 {
        m2 -= 1;
    }
    if m2 < 0 {
        b2 -= m2;
        s2 -= m2;
        m2 = 0;
    }
    let b_width = fraction_bits + b2 + five_bits(b5 as u32);
    let s_width = s2 + 1 + five_bits((s5 + 1) as u32);
    // Java 8 uses signed 32- or 64-bit arithmetic when the scaled values fit.
    // Preserve its overflow behavior when deciding the last decimal digit.
    let width = if b_width < 32 && s_width < 32 {
        32
    } else if b_width < 64 && s_width < 64 {
        64
    } else {
        0
    };
    let mut b = Wide::scaled(normalized >> (53 - fraction_bits), b5 as u32, b2 as u32);
    let s = Wide::scaled(1, s5 as u32, s2 as u32);
    let mut m = Wide::scaled(1, b5 as u32, m2 as u32);
    let mut ten_s = s;
    ten_s.multiply(10);
    let mut digits = Vec::new();
    let mut first = true;
    loop {
        let mut q = 0;
        while b.compare(&s) != Ordering::Less {
            b.subtract(&s);
            q += 1;
        }
        b.multiply(10);
        m.multiply(10);
        let (mut low, mut high) = if width == 0 {
            let mut sum_gap = ten_s;
            sum_gap.subtract(&b);
            (
                b.compare(&m) == Ordering::Less,
                sum_gap.compare(&m) != Ordering::Greater,
            )
        } else if !first && m.signed_low(width) <= 0 {
            (true, true)
        } else {
            let b = b.signed_low(width);
            let m = m.signed_low(width);
            let ten_s = ten_s.signed_low(width);
            (b < m, rounded_signed(b.wrapping_add(m), width) > ten_s)
        };
        if first && q == 0 && !high {
            exp -= 1;
        } else {
            digits.push(q);
        }
        if first && (exp < -3 || exp >= 8) {
            low = false;
            high = false;
        }
        if low || high {
            let round = high
                && (!low || {
                    let comparison = if width == 0 {
                        let mut twice = b;
                        twice.multiply(2);
                        twice.compare(&ten_s)
                    } else {
                        let twice = rounded_signed(b.signed_low(width).wrapping_mul(2), width);
                        rounded_signed(twice.wrapping_sub(ten_s.signed_low(width)), width).cmp(&0)
                    };
                    comparison == Ordering::Greater
                        || (comparison == Ordering::Equal && digits.last().unwrap() % 2 == 1)
                });
            if round {
                let mut i = digits.len() - 1;
                loop {
                    if digits[i] < 9 {
                        digits[i] += 1;
                        break;
                    }
                    digits[i] = 0;
                    if i == 0 {
                        digits[0] = 1;
                        exp += 1;
                        break;
                    }
                    i -= 1;
                }
            }
            return render(sign, digits, exp);
        }
        first = false;
    }
}
