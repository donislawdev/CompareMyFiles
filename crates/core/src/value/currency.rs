//! The money a number is an amount of.

/// Every way to write one currency. A sign that several countries use stands only for itself. The
/// first one that fits counts, so `R$` stands before `$`.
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Currency(usize);

impl Currency {
    /// The currency written before the number, and the rest.
    pub fn before(text: &str) -> Option<(Self, &str)> {
        find(|name| Some((text.get(..name.len())?, text.get(name.len()..)?)))
    }

    /// The currency written after the number, and the rest.
    pub fn after(text: &str) -> Option<(Self, &str)> {
        find(|name| {
            let start = text.len().checked_sub(name.len())?;
            Some((text.get(start..)?, text.get(..start)?))
        })
    }
}

/// `cut` splits off as many bytes as a name has.
fn find<'a>(cut: impl Fn(&str) -> Option<(&'a str, &'a str)>) -> Option<(Currency, &'a str)> {
    let mut names = CURRENCIES
        .iter()
        .enumerate()
        .flat_map(|(currency, names)| names.iter().map(move |name| (currency, *name)));
    names.find_map(|(currency, name)| {
        let (part, rest) = cut(name)?;
        part.eq_ignore_ascii_case(name)
            .then_some((Currency(currency), rest.trim()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::format;

    #[test]
    fn every_currency_is_known_on_both_sides_of_a_number() {
        for (currency, names) in CURRENCIES.iter().enumerate() {
            for name in *names {
                let expected = Some((Currency(currency), "5"));
                assert_eq!(Currency::before(&format!("{name} 5")), expected, "{name} 5");
                assert_eq!(Currency::after(&format!("5 {name}")), expected, "5 {name}");
            }
        }
    }
}
