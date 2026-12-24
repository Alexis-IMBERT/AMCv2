//! Report that the user can publish. It only has what this program writes itself:
//! no name, path, mark, nor text of the project.

use std::{
    any::type_name,
    collections::VecDeque,
    fmt::Debug,
    sync::{Mutex, PoisonError},
};

use tauri::Url;

use crate::commands::{Result, text};

const NEW_ISSUE: &str = "https://github.com/Alexis-IMBERT/AMCv2/issues/new";
/// GitHub refuses the longer addresses.
const LONGEST: usize = 7000;

/// Kinds of the last errors, by message: the window only gets the messages.
static KINDS: Mutex<VecDeque<(String, String)>> = Mutex::new(VecDeque::new());
const KEPT: usize = 50;

/// Names of the type and of the variants of an error, without their values.
fn kind<E: Debug>(error: &E) -> String {
    let mut kind = type_name::<E>().trim_start_matches('&').to_owned();
    let debug = format!("{error:?}");
    let mut rest = debug.as_str();
    loop {
        let end = rest
            .find(|c: char| !c.is_ascii_alphanumeric())
            .unwrap_or(rest.len());
        let (name, after) = rest.split_at(end);
        // The values that are texts are between quotes.
        if !name.starts_with(|c: char| c.is_ascii_uppercase()) {
            return kind;
        }
        kind.push_str("::");
        kind.push_str(name);
        let Some(inner) = after.strip_prefix('(') else {
            return kind;
        };
        rest = inner;
    }
}

pub fn remember<E: Debug>(error: &E, message: &str) {
    let mut kinds = KINDS.lock().unwrap_or_else(PoisonError::into_inner);
    kinds.retain(|(known, _)| known != message);
    if kinds.len() == KEPT {
        kinds.pop_front();
    }
    kinds.push_back((message.to_owned(), kind(error)));
}

#[tauri::command]
pub fn error_kind(message: &str) -> Option<String> {
    let kinds = KINDS.lock().unwrap_or_else(PoisonError::into_inner);
    let found = kinds.iter().find(|(known, _)| known == message);
    found.map(|(_, kind)| kind.clone())
}

#[tauri::command]
pub fn program() -> String {
    // The commit is known when GitHub builds the installers.
    let commit = option_env!("GITHUB_SHA").and_then(|commit| commit.get(..7));
    format!(
        "AMCv2 {} ({}), {} {}",
        env!("CARGO_PKG_VERSION"),
        commit.unwrap_or("local build"),
        std::env::consts::OS,
        std::env::consts::ARCH
    )
}

/// Opens the browser on a new issue. The user still has to publish it.
/// False if the text is too long: it is then left out.
#[tauri::command(async)]
pub fn open_issue(title: &str, body: &str) -> Result<bool> {
    let (url, is_whole) = address(title, body);
    tauri_plugin_opener::open_url(url, None::<&str>).map_err(text)?;
    Ok(is_whole)
}

fn address(title: &str, body: &str) -> (String, bool) {
    let with = |values: &[(&str, &str)]| {
        Url::parse_with_params(NEW_ISSUE, values)
            .expect("the address is valid")
            .to_string()
    };
    let whole = with(&[("title", title), ("body", body)]);
    if whole.len() <= LONGEST {
        return (whole, true);
    }
    let short: String = title.chars().take(200).collect();
    (with(&[("title", &short)]), false)
}

#[cfg(test)]
mod tests {
    use super::{LONGEST, address, error_kind, kind, remember};

    #[derive(Debug)]
    #[allow(dead_code)]
    enum Outer {
        Inner(Inner),
        Text(String),
    }
    #[derive(Debug)]
    #[allow(dead_code)]
    enum Inner {
        Named { file: String },
    }

    #[test]
    fn a_kind_has_no_value() {
        let named = Outer::Inner(Inner::Named {
            file: "Dupont.pdf".into(),
        });
        let name = std::any::type_name::<Outer>();
        assert_eq!(kind(&named), format!("{name}::Inner::Named"));
        assert_eq!(kind(&Outer::Text("Dupont".into())), format!("{name}::Text"));
        assert_eq!(kind(&"Dupont is missing"), "str");
        let missing = std::io::Error::from_raw_os_error(2);
        assert_eq!(kind(&missing), "std::io::error::Error::Os");
    }

    #[test]
    fn finds_the_kind_of_a_message() {
        remember(&"x", "a message");
        assert_eq!(error_kind("a message").as_deref(), Some("str"));
        assert_eq!(error_kind("another message"), None);
    }

    #[test]
    fn leaves_out_a_text_that_is_too_long() {
        let (url, is_whole) = address("Où ?", "a & b\nc");
        assert!(is_whole && url.ends_with("title=O%C3%B9+%3F&body=a+%26+b%0Ac"));
        let (url, is_whole) = address(&"é".repeat(5000), &"é".repeat(5000));
        assert!(!is_whole && !url.contains("body") && url.len() < LONGEST);
    }
}
