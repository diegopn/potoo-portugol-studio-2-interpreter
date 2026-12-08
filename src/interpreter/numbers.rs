use super::*;

pub(super) fn integer_to_radix_string(value: i32, radix: u32) -> String {
    match radix {
        2 => format!("{:032b}", value as u32),
        10 => value.to_string(),
        16 => format!("{:08X}", value as u32),
        _ => unreachable!("validated radix"),
    }
}

pub(super) fn is_integer_text(text: &str, radix: u32) -> bool {
    let text = strip_final_line_terminator(text);
    let digits = match radix {
        2 => text
            .strip_prefix("0b")
            .or_else(|| text.strip_prefix("0B"))
            .unwrap_or(text),
        10 => text.strip_prefix('-').unwrap_or(text),
        16 => text
            .strip_prefix("0x")
            .or_else(|| text.strip_prefix("0X"))
            .unwrap_or(text),
        _ => return false,
    };
    !digits.is_empty()
        && match radix {
            2 => digits.bytes().all(|byte| matches!(byte, b'0' | b'1')),
            10 => digits.bytes().all(|byte| byte.is_ascii_digit()),
            16 => digits.bytes().all(|byte| byte.is_ascii_hexdigit()),
            _ => false,
        }
}

pub(super) fn is_real_text(text: &str) -> bool {
    let text = strip_final_line_terminator(text);
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    let Some((whole, fraction)) = unsigned.split_once('.') else {
        return false;
    };
    !whole.is_empty()
        && !fraction.is_empty()
        && whole.bytes().all(|byte| byte.is_ascii_digit())
        && fraction.bytes().all(|byte| byte.is_ascii_digit())
}

pub(super) fn strip_final_line_terminator(text: &str) -> &str {
    if let Some(text) = text.strip_suffix("\r\n") {
        text
    } else {
        match text.chars().next_back() {
            Some(character)
                if matches!(
                    character,
                    '\n' | '\r' | '\u{0085}' | '\u{2028}' | '\u{2029}'
                ) =>
            {
                &text[..text.len() - character.len_utf8()]
            }
            _ => text,
        }
    }
}

pub(super) fn parse_radix_integer(text: &str, radix: u32) -> Result<i64, ()> {
    let (negative, unsigned) = text.strip_prefix('-').map_or_else(
        || (false, text.strip_prefix('+').unwrap_or(text)),
        |unsigned| (true, unsigned),
    );
    let prefixes: &[&str] = match radix {
        2 => &["0B", "0b"],
        10 => &[],
        16 => &["0X", "0x"],
        _ => return Err(()),
    };
    let mut digits = unsigned.to_owned();
    for prefix in prefixes {
        if let Some(start) = digits.find(prefix) {
            digits.replace_range(start..start + prefix.len(), "");
        }
    }
    if digits.is_empty() {
        return Err(());
    }
    let mut value = 0_i128;
    for character in digits.chars() {
        let digit = java_digit(character, radix).ok_or(())?;
        if digit >= radix {
            return Err(());
        }
        value = value
            .checked_mul(i128::from(radix))
            .and_then(|value| value.checked_add(i128::from(digit)))
            .ok_or(())?;
    }
    let value = if negative { -value } else { value };
    let value = i64::try_from(value).map_err(|_| ())?;
    Ok(i64::from(value as i32))
}

pub(super) fn java_digit(character: char, radix: u32) -> Option<u32> {
    if let Some(digit) = character.to_digit(radix) {
        return Some(digit);
    }
    let codepoint = u32::from(character);
    // shortcut: covers Unicode decimal digit blocks known to the reference JDK; update with JDK data if new blocks matter.
    const DECIMAL_ZEROES: &[u32] = &[
        0x0660, 0x06f0, 0x07c0, 0x0966, 0x09e6, 0x0a66, 0x0ae6, 0x0b66, 0x0be6, 0x0c66, 0x0ce6,
        0x0d66, 0x0de6, 0x0e50, 0x0ed0, 0x0f20, 0x1040, 0x1090, 0x17e0, 0x1810, 0x1946, 0x19d0,
        0x1a80, 0x1a90, 0x1b50, 0x1bb0, 0x1c40, 0x1c50, 0xa620, 0xa8d0, 0xa900, 0xa9d0, 0xa9f0,
        0xaa50, 0xabf0, 0xff10, 0x104a0, 0x10d30, 0x11066, 0x110f0, 0x11136, 0x111d0, 0x112f0,
        0x11450, 0x114d0, 0x11650, 0x116c0, 0x11730, 0x118e0, 0x11950, 0x11c50, 0x11d50, 0x11da0,
        0x11f50, 0x16a60, 0x16ac0, 0x16b50, 0x1d7ce, 0x1e140, 0x1e2f0, 0x1e4f0, 0x1e5f1, 0x1e950,
        0x1fbf0,
    ];
    if let Some(zero) = DECIMAL_ZEROES
        .iter()
        .find(|&&zero| codepoint >= zero && codepoint < zero + 10)
    {
        return Some(codepoint - *zero);
    }
    let fullwidth_letter = match codepoint {
        0xff21..=0xff3a => codepoint - 0xff21 + 10,
        0xff41..=0xff5a => codepoint - 0xff41 + 10,
        _ => return None,
    };
    (fullwidth_letter < radix).then_some(fullwidth_letter)
}

pub(super) fn parse_input(
    text: &str,
    ty: Type,
    expression: &Expression,
) -> Result<Value, Diagnostic> {
    match ty {
        Type::Void => Err(runtime_error(
            expression,
            "o tipo vazio não pode receber entrada",
        )),
        Type::Integer => text
            .trim()
            .parse::<i32>()
            .map(|value| Value::Integer(i64::from(value)))
            .map_err(|_| {
                runtime_error(
                    expression,
                    format!("'{text}' não é um número inteiro válido"),
                )
            }),
        Type::Real => {
            let normalized = text.trim().replace(',', ".");
            parse_java_double(&normalized)
                .map(Value::Real)
                .ok_or_else(|| {
                    runtime_error(expression, format!("'{text}' não é um número real válido"))
                })
        }
        Type::Logical => match text.trim().to_ascii_lowercase().as_str() {
            "verdadeiro" | "true" | "1" => Ok(Value::Logical(true)),
            "falso" | "false" | "0" => Ok(Value::Logical(false)),
            _ => Err(runtime_error(
                expression,
                format!("'{text}' não é um valor lógico válido"),
            )),
        },
        Type::Character => {
            if text.encode_utf16().count() == 1 {
                Ok(Value::Character(
                    text.chars().next().expect("one UTF-16 unit"),
                ))
            } else {
                Err(runtime_error(
                    expression,
                    "a entrada deve conter exatamente um caractere",
                ))
            }
        }
        Type::String => Ok(Value::String(text.to_owned())),
    }
}

pub(super) fn parse_java_double(source: &str) -> Option<f64> {
    let text = source.trim_matches(|character: char| character <= '\u{20}');
    let (negative, unsigned) = text
        .strip_prefix('-')
        .map_or((false, text.strip_prefix('+').unwrap_or(text)), |text| {
            (true, text)
        });
    if unsigned == "NaN" {
        return Some(f64::NAN);
    }
    if unsigned == "Infinity" {
        return Some(if negative {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        });
    }

    let without_suffix = if unsigned
        .chars()
        .last()
        .is_some_and(|character| matches!(character, 'f' | 'F' | 'd' | 'D'))
    {
        &unsigned[..unsigned.len() - 1]
    } else {
        unsigned
    };
    let hex = without_suffix
        .strip_prefix("0x")
        .or_else(|| without_suffix.strip_prefix("0X"));
    if let Some(hex) = hex {
        return parse_java_hex_double(hex, negative);
    }
    if !is_java_decimal_literal(without_suffix) {
        return None;
    }
    let value = without_suffix.parse::<f64>().ok()?;
    Some(if negative { -value } else { value })
}

pub(super) fn parse_java_hex_double(source: &str, negative: bool) -> Option<f64> {
    let exponent_index = source.find(['p', 'P'])?;
    let (significand, exponent) = source.split_at(exponent_index);
    let exponent = parse_saturated_exponent(&exponent[1..])?;
    let mut fractional_digits = 0_i64;
    let mut significant_bits = 0_u64;
    let mut significand_bits = 0_u64;
    let mut round_bit = false;
    let mut sticky_bit = false;
    let mut saw_decimal_point = false;
    let mut saw_digit = false;
    let mut saw_nonzero_digit = false;

    for character in significand.chars() {
        if character == '.' {
            if saw_decimal_point {
                return None;
            }
            saw_decimal_point = true;
            continue;
        }
        let digit = character.to_digit(16)?;
        saw_digit = true;
        if saw_decimal_point {
            fractional_digits = fractional_digits.saturating_add(1);
        }
        if !saw_nonzero_digit {
            if digit == 0 {
                continue;
            }
            saw_nonzero_digit = true;
            for bit_index in (0..4).rev() {
                if bit_index >= u32::BITS - digit.leading_zeros() {
                    continue;
                }
                push_significand_bit(
                    (digit >> bit_index) & 1,
                    &mut significant_bits,
                    &mut significand_bits,
                    &mut round_bit,
                    &mut sticky_bit,
                );
            }
            continue;
        }
        for bit_index in (0..4).rev() {
            push_significand_bit(
                (digit >> bit_index) & 1,
                &mut significant_bits,
                &mut significand_bits,
                &mut round_bit,
                &mut sticky_bit,
            );
        }
    }
    if !saw_digit {
        return None;
    }

    let sign_bit = if negative { 1_u64 << 63 } else { 0 };
    if !saw_nonzero_digit {
        return Some(f64::from_bits(sign_bit));
    }
    if significant_bits < 53 {
        significand_bits <<= 53 - significant_bits;
    }
    let significant_bits = i64::try_from(significant_bits).unwrap_or(i64::MAX);
    let mut binary_exponent = i64::from(exponent)
        .saturating_sub(fractional_digits.saturating_mul(4))
        .saturating_add(significant_bits.saturating_sub(1));

    if binary_exponent >= -1022 {
        if binary_exponent > 1023 {
            return Some(f64::from_bits(sign_bit | (0x7ff_u64 << 52)));
        }
        if round_bit && (sticky_bit || significand_bits_is_odd(significand_bits)) {
            significand_bits += 1;
        }
        if significand_bits == 1_u64 << 53 {
            significand_bits >>= 1;
            binary_exponent += 1;
        }
        if binary_exponent > 1023 {
            return Some(f64::from_bits(sign_bit | (0x7ff_u64 << 52)));
        }
        let exponent_bits = ((binary_exponent + 1023) as u64) << 52;
        return Some(f64::from_bits(
            sign_bit | exponent_bits | (significand_bits & ((1_u64 << 52) - 1)),
        ));
    }

    if binary_exponent < -1075 {
        return Some(f64::from_bits(sign_bit));
    }
    let kept_bits = (binary_exponent + 1075) as u32;
    let discarded_bits = 53 - kept_bits;
    let round_mask = 1_u64 << (discarded_bits - 1);
    let subnormal_round = significand_bits & round_mask != 0;
    let subnormal_sticky = significand_bits & (round_mask - 1) != 0 || round_bit || sticky_bit;
    let mut subnormal = significand_bits >> discarded_bits;
    if subnormal_round && (subnormal_sticky || significand_bits_is_odd(subnormal)) {
        subnormal += 1;
    }
    Some(f64::from_bits(sign_bit | subnormal))
}

pub(super) fn push_significand_bit(
    bit: u32,
    significant_bits: &mut u64,
    significand: &mut u64,
    round_bit: &mut bool,
    sticky_bit: &mut bool,
) {
    match *significant_bits {
        0..=52 => *significand = (*significand << 1) | u64::from(bit),
        53 => *round_bit = bit != 0,
        _ => *sticky_bit |= bit != 0,
    }
    *significant_bits = significant_bits.saturating_add(1);
}

pub(super) fn significand_bits_is_odd(value: u64) -> bool {
    value & 1 != 0
}

pub(super) fn parse_saturated_exponent(source: &str) -> Option<i32> {
    let (negative, digits) = source.strip_prefix('-').map_or(
        (false, source.strip_prefix('+').unwrap_or(source)),
        |digits| (true, digits),
    );
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    Some(
        source
            .parse()
            .unwrap_or(if negative { i32::MIN } else { i32::MAX }),
    )
}

pub(super) fn is_java_decimal_literal(text: &str) -> bool {
    let (significand, exponent) = text.find(['e', 'E']).map_or((text, None), |index| {
        (&text[..index], Some(&text[index + 1..]))
    });
    if let Some(exponent) = exponent {
        let digits = exponent.strip_prefix(['+', '-']).unwrap_or(exponent);
        if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
            return false;
        }
    }
    let mut parts = significand.split('.');
    let whole = parts.next().unwrap_or_default();
    let fraction = parts.next();
    if parts.next().is_some() {
        return false;
    }
    let digits = whole.bytes().chain(fraction.unwrap_or_default().bytes());
    let mut count = 0;
    for digit in digits {
        if !digit.is_ascii_digit() {
            return false;
        }
        count += 1;
    }
    count > 0
}

pub(super) fn java_double_to_string(value: f64) -> String {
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

    let magnitude = value.abs();
    let mut text = if magnitude >= 1e7 || magnitude < 1e-3 {
        format!("{value:e}")
    } else {
        value.to_string()
    };
    if let Some((mantissa, exponent)) = text.split_once('e') {
        let mantissa = if mantissa.contains('.') {
            mantissa.to_owned()
        } else {
            format!("{mantissa}.0")
        };
        let exponent = exponent.parse::<i32>().unwrap_or_default();
        text = format!("{mantissa}E{exponent}");
    } else if !text.contains('.') {
        text.push_str(".0");
    }
    text
}

pub(super) fn java_double_to_int(value: f64) -> i32 {
    if value.is_nan() {
        0
    } else if value >= i32::MAX as f64 {
        i32::MAX
    } else if value <= i32::MIN as f64 {
        i32::MIN
    } else {
        value.trunc() as i32
    }
}

pub(super) fn java_double_to_long(value: f64) -> i64 {
    if value.is_nan() {
        0
    } else if value >= i64::MAX as f64 {
        i64::MAX
    } else if value <= i64::MIN as f64 {
        i64::MIN
    } else {
        value as i64
    }
}

pub(super) fn decode_http_text(
    headers: &[(String, String)],
    body: &[u8],
) -> Result<String, String> {
    let charset = headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("content-type"))
        .and_then(|(_, content_type)| {
            content_type.split(';').skip(1).find_map(|parameter| {
                let (name, value) = parameter.trim().split_once('=')?;
                name.trim().eq_ignore_ascii_case("charset").then(|| {
                    value
                        .trim()
                        .trim_matches(|character| character == '"' || character == '\'')
                        .to_ascii_lowercase()
                })
            })
        })
        .unwrap_or_else(|| "iso-8859-1".to_owned());
    match charset.as_str() {
        "utf-8" | "utf8" => Ok(String::from_utf8_lossy(body).into_owned()),
        "iso-8859-1" | "iso8859-1" | "latin1" | "latin-1" => {
            Ok(body.iter().map(|byte| char::from(*byte)).collect())
        }
        "windows-1252" | "cp1252" => Ok(body
            .iter()
            .map(|byte| match *byte {
                0x80 => '€',
                0x82 => '‚',
                0x83 => 'ƒ',
                0x84 => '„',
                0x85 => '…',
                0x86 => '†',
                0x87 => '‡',
                0x88 => 'ˆ',
                0x89 => '‰',
                0x8a => 'Š',
                0x8b => '‹',
                0x8c => 'Œ',
                0x8e => 'Ž',
                0x91 => '‘',
                0x92 => '’',
                0x93 => '“',
                0x94 => '”',
                0x95 => '•',
                0x96 => '–',
                0x97 => '—',
                0x98 => '˜',
                0x99 => '™',
                0x9a => 'š',
                0x9b => '›',
                0x9c => 'œ',
                0x9e => 'ž',
                0x9f => 'Ÿ',
                byte => char::from(byte),
            })
            .collect()),
        "us-ascii" | "ascii" => Ok(body
            .iter()
            .map(|byte| {
                if byte.is_ascii() {
                    char::from(*byte)
                } else {
                    '\u{fffd}'
                }
            })
            .collect()),
        "utf-16le" | "utf16le" => Ok(String::from_utf16_lossy(
            &body
                .chunks_exact(2)
                .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
                .collect::<Vec<_>>(),
        )),
        "utf-16be" | "utf16be" => Ok(String::from_utf16_lossy(
            &body
                .chunks_exact(2)
                .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
                .collect::<Vec<_>>(),
        )),
        _ => Err(format!("charset HTTP não suportado: {charset}")),
    }
}

pub(super) fn runtime_error<T: HasLocation>(located: &T, message: impl Into<String>) -> Diagnostic {
    Diagnostic::new(
        DiagnosticKind::Runtime,
        message,
        located.line(),
        located.column(),
    )
}
