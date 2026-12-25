//! Characters, colors, numbers and units.

use std::collections::HashMap;

use crate::lex::Tok;
use crate::reader::Reader;

/// Commands that write characters.
const CHARACTERS: &[(&str, &str)] = &[
    ("ldots", "…"),
    ("dots", "…"),
    ("textellipsis", "…"),
    ("oe", "œ"),
    ("OE", "Œ"),
    ("ae", "æ"),
    ("AE", "Æ"),
    ("aa", "å"),
    ("AA", "Å"),
    ("o", "ø"),
    ("O", "Ø"),
    ("ss", "ß"),
    ("l", "ł"),
    ("L", "Ł"),
    ("i", "ı"),
    ("j", "ȷ"),
    ("S", "§"),
    ("P", "¶"),
    ("pounds", "£"),
    ("euro", "€"),
    ("EUR", "€"),
    ("texteuro", "€"),
    ("copyright", "©"),
    ("textcopyright", "©"),
    ("textregistered", "®"),
    ("texttrademark", "™"),
    ("textdegree", "°"),
    ("degre", "°"),
    ("degres", "°"),
    ("degree", "°"),
    ("textbackslash", "\\"),
    ("textdollar", "$"),
    ("textasciitilde", "~"),
    ("textasciicircum", "^"),
    ("textbar", "|"),
    ("textless", "<"),
    ("textgreater", ">"),
    ("textunderscore", "_"),
    ("textquotesingle", "'"),
    ("textquotedbl", "\""),
    ("textbullet", "•"),
    ("textendash", "–"),
    ("textemdash", "—"),
    ("textperiodcentered", "·"),
    ("textmu", "µ"),
    ("texttimes", "×"),
    ("textpm", "±"),
    ("textrightarrow", "→"),
    ("textleftarrow", "←"),
    ("guillemotleft", "«"),
    ("guillemotright", "»"),
    ("og", "«\u{a0}"),
    ("fg", "\u{a0}»"),
    ("textquoteleft", "‘"),
    ("textquoteright", "’"),
    ("textquotedblleft", "“"),
    ("textquotedblright", "”"),
    ("ier", "er"),
    ("no", "n°\u{a0}"),
    ("numero", "n°\u{a0}"),
    ("LaTeX", "LaTeX"),
    ("TeX", "TeX"),
    ("%", "%"),
    ("&", "&"),
    ("$", "$"),
    ("#", "#"),
    ("_", "_"),
    ("{", "{"),
    ("}", "}"),
    (" ", " "),
    ("space", " "),
    (",", "\u{202f}"),
    ("thinspace", "\u{202f}"),
    ("quad", "\u{2003}"),
    ("qquad", "\u{2003}\u{2003}"),
    ("enspace", "\u{2002}"),
    ("nobreakspace", "\u{a0}"),
    ("-", "\u{ad}"),
    ("dag", "†"),
    ("ddag", "‡"),
];

const ACCENTS: &[(&str, char)] = &[
    ("'", '\u{301}'),
    ("`", '\u{300}'),
    ("^", '\u{302}'),
    ("\"", '\u{308}'),
    ("~", '\u{303}'),
    ("c", '\u{327}'),
    ("=", '\u{304}'),
    (".", '\u{307}'),
    ("u", '\u{306}'),
    ("v", '\u{30c}'),
    ("H", '\u{30b}'),
    ("k", '\u{328}'),
    ("r", '\u{30a}'),
    ("d", '\u{323}'),
    ("b", '\u{331}'),
];

/// Letters with their accents, as one character each.
const COMPOSED: &str = "áàâäãāăåąȧ|a ćĉčçċ|c ďđ|d éèêëẽēĕěęėȩ|e ǵĝğǧġģ|g ĥȟḧ|h íìîïĩīĭį|i ĵ|j ḱǩķ|k ĺľļ|l ńǹňñņṅ|n óòôöõōŏőǫȯ|o ŕřŗ|r śŝšşṡ|s ťţṫ|t úùûüũūŭůűų|u ẃẁŵẅ|w ýỳŷÿỹȳẏ|y źẑžż|z";

/// The text of a command that writes a character, after its argument for accents.
pub fn character(name: &str, reader: &mut Reader) -> Option<String> {
    if let Some((_, text)) = CHARACTERS.iter().find(|(n, _)| *n == name) {
        return Some((*text).to_owned());
    }
    let (_, accent) = ACCENTS.iter().find(|(n, _)| *n == name)?;
    let tokens = reader.argument();
    let letter = match tokens.first().map(|t| &t.tok) {
        Some(Tok::Cmd(name)) if name == "i" => "i".to_owned(),
        Some(Tok::Cmd(name)) if name == "j" => "j".to_owned(),
        _ => crate::lex::source(&tokens),
    };
    let mut chars = letter.chars();
    let Some(first) = chars.next() else {
        return Some(String::new());
    };
    let rest: String = chars.collect();
    Some(compose(first, *accent) + &rest)
}

fn compose(letter: char, accent: char) -> String {
    let lower = letter.to_lowercase().next().unwrap_or(letter);
    let found = COMPOSED
        .split(' ')
        .filter_map(|group| group.split_once('|'))
        .find(|(_, base)| base.starts_with(lower));
    let composed =
        found.and_then(|(accented, _)| accented.chars().find(|c| decomposed(*c) == Some(accent)));
    match composed {
        Some(c) if letter.is_uppercase() => c.to_uppercase().collect(),
        Some(c) => c.to_string(),
        None => format!("{letter}{accent}"),
    }
}

/// The accent of a lower case letter.
fn decomposed(letter: char) -> Option<char> {
    let accents = [
        ('\u{301}', "áćéǵíḱĺńóŕśúẃýź"),
        ('\u{300}', "àèìǹòùẁỳ"),
        ('\u{302}', "âĉêĝĥîĵôŝûŵŷẑ"),
        ('\u{308}', "äëḧïöüẅÿ"),
        ('\u{303}', "ãẽĩñõũỹ"),
        ('\u{327}', "çȩģķļņŗşţ"),
        ('\u{304}', "āēīōūȳ"),
        ('\u{307}', "ȧċėġṅȯṡṫẏż"),
        ('\u{306}', "ăĕğĭŏŭ"),
        ('\u{30c}', "čďěǧȟǩľňřšťž"),
        ('\u{30b}', "őű"),
        ('\u{328}', "ąęįǫų"),
        ('\u{30a}', "åů"),
    ];
    accents
        .iter()
        .find(|(_, letters)| letters.contains(letter))
        .map(|(accent, _)| *accent)
}

type Rgb = [f64; 3];

const COLORS: &[(&str, Rgb)] = &[
    ("black", [0., 0., 0.]),
    ("white", [1., 1., 1.]),
    ("red", [1., 0., 0.]),
    ("green", [0., 1., 0.]),
    ("blue", [0., 0., 1.]),
    ("cyan", [0., 1., 1.]),
    ("magenta", [1., 0., 1.]),
    ("yellow", [1., 1., 0.]),
    ("gray", [0.5; 3]),
    ("darkgray", [0.25; 3]),
    ("lightgray", [0.75; 3]),
    ("brown", [0.75, 0.5, 0.25]),
    ("lime", [0.75, 1., 0.]),
    ("olive", [0.5, 0.5, 0.]),
    ("orange", [1., 0.5, 0.]),
    ("pink", [1., 0.75, 0.75]),
    ("purple", [0.75, 0., 0.25]),
    ("teal", [0., 0.5, 0.5]),
    ("violet", [0.5, 0., 0.5]),
];

/// Typst for a color of xcolor, such as `gray!20`.
pub fn color(name: &str) -> Option<String> {
    named_color(name, &HashMap::new()).map(show_color)
}

pub fn named_color(name: &str, defined: &HashMap<String, Rgb>) -> Option<Rgb> {
    let base = |name: &str| {
        let name = name.trim();
        defined
            .get(name)
            .copied()
            .or_else(|| COLORS.iter().find(|(n, _)| *n == name).map(|(_, c)| *c))
    };
    let mut parts = name.split('!');
    let mut current = base(parts.next()?)?;
    while let Some(percent) = parts.next() {
        let share: f64 = percent.trim().parse().ok()?;
        let other = parts.next().map_or(Some([1.; 3]), base)?;
        current = std::array::from_fn(|i| (current[i] * share + other[i] * (100. - share)) / 100.);
    }
    Some(current)
}

/// The color of `\definecolor{name}{model}{value}`.
pub fn color_model(model: &str, value: &str) -> Option<Rgb> {
    let numbers: Vec<f64> = value
        .split(',')
        .filter_map(|v| v.trim().parse().ok())
        .collect();
    match (model.trim(), numbers.as_slice()) {
        ("gray", [g]) => Some([*g; 3]),
        ("rgb", [r, g, b]) => Some([*r, *g, *b]),
        ("RGB", [r, g, b]) => Some([r / 255., g / 255., b / 255.]),
        ("cmyk", [c, m, y, k]) => Some([c, m, y].map(|v| (1. - v) * (1. - k))),
        ("HTML", _) => {
            let hex = u32::from_str_radix(value.trim(), 16).ok()?;
            Some([hex >> 16, hex >> 8 & 255, hex & 255].map(|v| f64::from(v) / 255.))
        }
        _ => None,
    }
}

pub fn show_color(rgb: Rgb) -> String {
    match rgb {
        [0., 0., 0.] => "black".into(),
        [1., 1., 1.] => "white".into(),
        [r, g, b] if r == g && g == b => format!("luma({}%)", crate::length::number(r * 100.)),
        _ => {
            let hex: String = rgb
                .iter()
                .map(|v| format!("{:02x}", (v * 255.).round() as u8))
                .collect();
            format!("rgb(\"#{hex}\")")
        }
    }
}

/// A number of siunitx, in a formula.
pub fn number(text: &str) -> String {
    let text = text.replace(' ', "");
    let (value, exponent) = text.split_once(['e', 'E', 'd']).unwrap_or((&text, ""));
    let value = value
        .replace("\\pm", " plus.minus ")
        .replace("+-", " plus.minus ")
        .replace(',', "\",\"");
    match (value.as_str(), exponent) {
        (_, "") => value,
        ("", e) => format!("10^({e})"),
        (_, e) => format!("{value} times 10^({e})"),
    }
}

/// A unit of siunitx, in a formula.
pub fn unit(source: &str) -> Option<String> {
    const UNITS: &str = " metre=m meter=m kilogram=kg gram=g second=s ampere=A kelvin=K mole=mol candela=cd hertz=Hz \
        newton=N pascal=Pa joule=J watt=W coulomb=C volt=V farad=F ohm=Ω siemens=S weber=Wb tesla=T henry=H \
        celsius=°C degreeCelsius=°C litre=L liter=L minute=min hour=h day=d degree=° percent=% bar=bar electronvolt=eV \
        kilo=k mega=M giga=G tera=T centi=c milli=m micro=µ nano=n pico=p deci=d hecto=h \
        m=m km=km cm=cm mm=mm nm=nm um=µm kg=kg g=g mg=mg s=s ms=ms us=µs ns=ns A=A mA=mA V=V kV=kV mV=mV W=W kW=kW MW=MW \
        J=J kJ=kJ N=N kN=kN Pa=Pa kPa=kPa MPa=MPa Hz=Hz kHz=kHz MHz=MHz GHz=GHz K=K mol=mol L=L ml=mL mL=mL F=F pF=pF nF=nF \
        uF=µF H=H mH=mH C=C ohm=Ω kohm=kΩ Mohm=MΩ byte=B bit=bit ";
    const PREFIXES: &[&str] = &[
        "kilo", "mega", "giga", "tera", "centi", "milli", "micro", "nano", "pico", "deci", "hecto",
    ];
    if !source.contains('\\') {
        // `m/s^2` or `m.s^{-1}`.
        let mut out = String::new();
        let mut word = String::new();
        let flush = |word: &mut String, out: &mut String| {
            if !word.is_empty() {
                out.push_str(&format!("\"{word}\""));
                word.clear();
            }
        };
        for c in source.chars() {
            match c {
                c if c.is_alphabetic() || c == '°' || c == '%' => word.push(c),
                c => {
                    flush(&mut word, &mut out);
                    match c {
                        '.' | '~' => out += " thin ",
                        '/' => out += "\\/",
                        '{' => out.push('('),
                        '}' => out.push(')'),
                        '^' | '-' => out.push(c),
                        c if c.is_ascii_digit() => out.push(c),
                        ' ' => {}
                        _ => return None,
                    }
                }
            }
        }
        flush(&mut word, &mut out);
        return Some(out);
    }
    let mut out: Vec<String> = vec![];
    let mut prefix = "";
    let mut is_below = false;
    for name in source.split('\\').map(str::trim).filter(|n| !n.is_empty()) {
        match name {
            "per" => is_below = true,
            "squared" | "cubed" => {
                let power = if name == "squared" { "2" } else { "3" };
                let last = out.last_mut()?;
                *last = match last.strip_suffix("^(-1)") {
                    Some(unit) => format!("{unit}^(-{power})"),
                    None => format!("{last}^{power}"),
                };
            }
            _ => {
                let start = UNITS.find(&format!(" {name}="))? + name.len() + 2;
                let symbol = UNITS[start..].split(' ').next()?;
                if PREFIXES.contains(&name) {
                    prefix = symbol;
                    continue;
                }
                out.push(format!(
                    "\"{prefix}{symbol}\"{}",
                    if is_below { "^(-1)" } else { "" }
                ));
                prefix = "";
                is_below = false;
            }
        }
    }
    Some(out.join(" thin "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accents_make_one_character() {
        let mut reader = Reader::default();
        for (latex, text) in [
            ("'e", "é"),
            ("`A", "À"),
            ("^{\\i}", "î"),
            ("c c", "ç"),
            ("\"o", "ö"),
            ("'x", "x\u{301}"),
        ] {
            let mut chars = latex.chars();
            let name = chars.next().unwrap().to_string();
            reader.push(crate::lex::tokens(chars.as_str().trim(), 1, &[]));
            assert_eq!(
                character(&name, &mut reader).as_deref(),
                Some(text),
                "{latex}"
            );
            assert!(reader.is_empty());
        }
    }

    #[test]
    fn colors_can_be_mixed() {
        assert_eq!(color("gray!20").unwrap(), "luma(90%)");
        assert_eq!(color("red!50!blue").unwrap(), "rgb(\"#800080\")");
        assert_eq!(color("unknown"), None);
    }

    #[test]
    fn units() {
        assert_eq!(
            unit("\\kilo\\metre\\per\\hour").unwrap(),
            "\"km\" thin \"h\"^(-1)"
        );
        assert_eq!(unit("m.s^{-2}").unwrap(), "\"m\" thin \"s\"^(-2)");
        assert_eq!(number("3.2e-4"), "3.2 times 10^(-4)");
    }
}
