//! Lengths: from LaTeX to Typst.

/// Typst for a length, or nothing if it is computed.
pub fn parse(source: &str) -> Option<String> {
    let text = source.trim().trim_start_matches('=').trim();
    let text = text.split(" plus").next()?.split(" minus").next()?.trim();
    let text = text.split("plus ").next()?.trim();
    if matches!(text, "\\fill" | "\\stretch{1}" | "0pt plus 1fill") {
        return Some("1fr".into());
    }
    if let Some(factor) = text
        .strip_prefix("\\stretch{")
        .and_then(|t| t.strip_suffix('}'))
    {
        return Some(format!("{}fr", number(factor.parse().ok()?)));
    }
    let end = text
        .find(|c: char| !(c.is_ascii_digit() || "+-., ".contains(c)))
        .unwrap_or(text.len());
    let factor = text[..end].replace(' ', "").replace(',', ".");
    let factor: f64 = match factor.as_str() {
        "" | "+" => 1.,
        "-" => -1.,
        factor => factor.parse().ok()?,
    };
    let unit = text[end..].trim();
    let (factor, unit) = match unit {
        "" if factor == 0. => (0., "pt"),
        "cm" | "mm" | "in" | "em" | "pt" | "truecm" | "truemm" => {
            (factor, unit.trim_start_matches("true"))
        }
        "bp" | "px" => (factor, "pt"),
        "ex" => (factor * 0.43, "em"),
        "mu" => (factor / 18., "em"),
        "pc" => (factor * 12., "pt"),
        "\\baselineskip" | "\\normalbaselineskip" => (factor * 1.2, "em"),
        "\\smallskipamount" => (factor * 3., "pt"),
        "\\medskipamount" => (factor * 6., "pt"),
        "\\bigskipamount" => (factor * 12., "pt"),
        "\\parindent" => (factor * 1.5, "em"),
        "\\parskip" => (0., "pt"),
        "\\linewidth" | "\\textwidth" | "\\columnwidth" | "\\hsize" => (factor * 100., "%"),
        "\\textheight" => (factor * 100., "%"),
        _ => return None,
    };
    Some(format!("{}{unit}", number(factor)))
}

/// Points of a size such as `8`, `8pt` or `3mm`.
pub fn points(source: &str) -> Option<f64> {
    let source = source.trim();
    if let Ok(points) = source.parse() {
        return Some(points);
    }
    let length = parse(source)?;
    let end = length.find(|c: char| c.is_ascii_alphabetic())?;
    let factor: f64 = length[..end].parse().ok()?;
    let unit = match &length[end..] {
        "pt" => 1.,
        "mm" => 72.27 / 25.4,
        "cm" => 72.27 / 2.54,
        "in" => 72.27,
        _ => return None,
    };
    Some(factor * unit)
}

pub fn number(value: f64) -> String {
    let value = (value * 1000.).round() / 1000.;
    if value == 0. {
        "0".into()
    } else {
        value.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths() {
        for (latex, typst) in [
            (".5cm", "0.5cm"),
            ("2ex", "0.86em"),
            (".4\\linewidth", "40%"),
            ("\\linewidth", "100%"),
            ("3mm plus 1mm minus 2pt", "3mm"),
            ("\\fill", "1fr"),
            ("-2 pt", "-2pt"),
            ("=0pt", "0pt"),
        ] {
            assert_eq!(parse(latex).as_deref(), Some(typst), "{latex}");
        }
        assert_eq!(parse("\\dimexpr 2cm"), None);
    }
}
