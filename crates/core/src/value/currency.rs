//! The money a number is an amount of.

/// Every way to write one currency. A sign that several countries use stands only for itself.
const CURRENCIES: [&[&str]; 22] = [
    &["z\u{142}", "PLN"],
    &["\u{20AC}", "EUR"],
    &["R$", "BRL"],
    &["US$", "$", "USD"],
    &["\u{A3}", "GBP"],
    &["CHF"],
    &["K\u{10D}", "CZK"],
    &["Ft", "HUF"],
    &["\u{20B4}", "UAH"],
    &["lei", "RON"],
    &["\u{20B9}", "INR"],
    &["\u{20BA}", "TRY"],
    &["kr"],
    &["SEK"],
    &["NOK"],
    &["DKK"],
    &["\u{A5}"],
    &["JPY"],
    &["CNY"],
    &["BGN"],
    &["CAD"],
    &["AUD"],
];

/// The same names as numbers, because this list is looked through for every text with a digit.
const PACKED: [[u32; 3]; CURRENCIES.len()] = {
    let mut all = [[0; 3]; CURRENCIES.len()];
    let mut currency = 0;
    while currency < all.len() {
        let mut name = 0;
        while name < CURRENCIES[currency].len() {
            all[currency][name] = packed(CURRENCIES[currency][name]);
            name += 1;
        }
        currency += 1;
    }
    all
};

/// The bytes of a name in one number, small and capital letters alike. The number is 0 when the
/// name is empty or too long to be one of a currency.
const fn packed(name: &str) -> u32 {
    let bytes = name.as_bytes();
    if bytes.len() > size_of::<u32>() {
        return 0;
    }
    let mut all = 0;
    let mut index = 0;
    while index < bytes.len() {
        all = all << 8 | bytes[index].to_ascii_lowercase() as u32;
        index += 1;
    }
    all
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Currency(usize);

impl Currency {
    /// The currency written before the number, and the rest.
    pub fn before(text: &str) -> Option<(Self, &str)> {
        let rest = text.trim_start_matches(is_in_name);
        let currency = Self::find(&text[..text.len() - rest.len()])?;
        Some((currency, rest.trim()))
    }

    /// The currency written after the number, and the rest.
    pub fn after(text: &str) -> Option<(Self, &str)> {
        let rest = text.trim_end_matches(is_in_name);
        let currency = Self::find(&text[rest.len()..])?;
        Some((currency, rest.trim()))
    }

    fn find(name: &str) -> Option<Self> {
        let name = packed(name);
        if name == 0 {
            return None;
        }
        let mut all = PACKED.iter();
        all.position(|names| names.contains(&name)).map(Self)
    }
}

/// Everything but what a number is written with.
fn is_in_name(sign: char) -> bool {
    let is_of_number = matches!(sign, '0'..='9' | '.' | ',' | '-' | '+' | '\u{2212}');
    !is_of_number && !sign.is_whitespace()
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::format;

    #[test]
    fn every_currency_is_known_on_both_sides_of_a_number() {
        for (currency, names) in CURRENCIES.iter().enumerate() {
            for name in *names {
                assert_ne!(packed(name), 0, "{name}");
                let expected = Some((Currency(currency), "5"));
                assert_eq!(Currency::before(&format!("{name} 5")), expected, "{name} 5");
                assert_eq!(Currency::after(&format!("5 {name}")), expected, "5 {name}");
            }
        }
    }
}
