//! Reads the text of a scoring strategy, such as `b=2,m=-1,set.X="a,b"`.

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Directive {
    Named(String, String),
    /// Value without a name, such as `2` in `\scoring{2}`.
    Plain(String),
}

/// Same rules as `parse_defs` in `AMC::ScoringEnv`.
pub(crate) fn parse(strategy: &str) -> Vec<Directive> {
    split(strategy).iter().filter_map(|d| read(d)).collect()
}

/// Splits on commas outside quotes. Returns nothing if quotes are unbalanced,
/// like Perl's `quotewords`.
fn split(text: &str) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut quote = None;
    let mut characters = text.chars();
    while let Some(c) = characters.next() {
        if c == ',' && quote.is_none() {
            parts.push(String::new());
            continue;
        }
        let part = parts.last_mut().expect("never empty");
        part.push(c);
        match c {
            '\\' => match characters.next() {
                Some(escaped) => part.push(escaped),
                None => return Vec::new(),
            },
            '"' | '\'' if quote.is_none() => quote = Some(c),
            _ if quote == Some(c) => quote = None,
            _ => {}
        }
    }
    if quote.is_some() { Vec::new() } else { parts }
}

fn read(definition: &str) -> Option<Directive> {
    let definition = unquote(definition.trim()).unwrap_or(definition);
    if let Some((key, value)) = definition.split_once('=') {
        let key = key.trim();
        let valid = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
        if !key.is_empty() && key.chars().all(valid) {
            let value = value.trim_start().lines().next().unwrap_or("").trim_end();
            return Some(Directive::Named(
                key.into(),
                unquote(value).unwrap_or(value).into(),
            ));
        }
    }
    let value = definition.trim();
    (!value.is_empty()).then(|| Directive::Plain(value.into()))
}

/// Content of a text that begins and ends with the same quote.
fn unquote(text: &str) -> Option<&str> {
    ['"', '\'']
        .iter()
        .find_map(|quote| text.strip_prefix(*quote)?.strip_suffix(*quote))
        .filter(|content| !content.contains('\n'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(key: &str, value: &str) -> Directive {
        Directive::Named(key.into(), value.into())
    }

    #[test]
    fn reads_names_quotes_and_plain_values() {
        assert_eq!(
            parse(r#" b = 2 ,,m=-1,"set.X = min(1,2)",formula="a,b",3, "#),
            [
                named("b", "2"),
                named("m", "-1"),
                named("set.X", "min(1,2)"),
                named("formula", "a,b"),
                Directive::Plain("3".into()),
            ]
        );
    }

    #[test]
    fn unbalanced_quotes_cancel_the_strategy() {
        assert_eq!(parse("b=2,m=\"1"), []);
    }
}
