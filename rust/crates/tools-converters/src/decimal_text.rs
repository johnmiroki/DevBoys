//! Exact decimal text for the converters: numbers are read into an integer mantissa and a decimal scale, and ratios
//! are written rounded half up.

const SIGNIFICANT_DIGITS: usize = 15;
pub const MAX_DECIMALS: u32 = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecimalError {
    Invalid,
    TooLarge,
}

/// Reads an unsigned decimal number such as `1_000.25` into the mantissa 100025 and the scale 2.
pub fn parse(text: &str) -> Result<(u128, u32), DecimalError> {
    let digits: String = text.chars().filter(|c| *c != '_').collect();
    let (integer, fraction) = digits.split_once('.').unwrap_or((&digits, ""));
    if integer.is_empty() && fraction.is_empty() {
        return Err(DecimalError::Invalid);
    }
    let mut mantissa: u128 = 0;
    for c in integer.chars().chain(fraction.chars()) {
        let digit = c.to_digit(10).ok_or(DecimalError::Invalid)?;
        mantissa = mantissa
            .checked_mul(10)
            .and_then(|m| m.checked_add(u128::from(digit)))
            .ok_or(DecimalError::TooLarge)?;
    }
    if fraction.len() > MAX_DECIMALS as usize {
        return Err(DecimalError::TooLarge);
    }
    Ok((mantissa, fraction.len() as u32))
}

/// Writes `numerator / denominator` in decimal, rounded half up to 15 significant digits but keeping every integer
/// digit, without trailing zeros.
pub fn format_ratio(numerator: u128, denominator: u128) -> String {
    let integer = numerator / denominator;
    let mut remainder = numerator % denominator;
    let mut digits: Vec<u8> = integer.to_string().bytes().map(|b| b - b'0').collect();
    let integer_length = digits.len();
    let mut significant = if integer == 0 { 0 } else { integer_length };
    while remainder != 0 && significant < SIGNIFICANT_DIGITS {
        remainder *= 10;
        let digit = (remainder / denominator) as u8;
        remainder %= denominator;
        if significant > 0 || digit != 0 {
            significant += 1;
        }
        digits.push(digit);
    }
    if remainder != 0 && (remainder * 10 / denominator) >= 5 {
        let mut index = digits.len();
        loop {
            if index == 0 {
                digits.insert(0, 1);
                return assemble(&digits, integer_length + 1);
            }
            index -= 1;
            if digits[index] == 9 {
                digits[index] = 0;
            } else {
                digits[index] += 1;
                break;
            }
        }
    }
    assemble(&digits, integer_length)
}

fn assemble(digits: &[u8], integer_length: usize) -> String {
    let text: String = digits.iter().map(|d| char::from(b'0' + d)).collect();
    let (integer, fraction) = text.split_at(integer_length);
    let fraction = fraction.trim_end_matches('0');
    if fraction.is_empty() {
        integer.to_owned()
    } else {
        format!("{integer}.{fraction}")
    }
}
