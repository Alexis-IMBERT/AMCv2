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

/// Variants whose only value is another error, of this program or of rusqlite.
/// The kind stops at anything else, even if its value is an error.
const WRAPPERS: [&str; 4] = ["Project", "Association", "Source", "Sql"];

/// Names of the type and of the variants of an error, without their values.
///
/// The report is public, and `Debug` could write anything: it is only read for the
/// errors of this program, which derive it, and for those that they are known to
/// contain. It then starts with the name of a variant.
fn kind<E: Debug>(error: &E) -> String {
    let mut kind = type_name::<E>().trim_start_matches('&').to_owned();
    if !kind.starts_with("amc_") {
        return kind;
    }
    let debug = format!("{error:?}");
    let mut rest = debug.as_str();
    loop {
        let end = rest
            .find(|c: char| !c.is_ascii_alphanumeric())
            .unwrap_or(rest.len());
        let (name, after) = rest.split_at(end);
        if name.is_empty() {
            return kind;
        }
        kind.push_str("::");
        kind.push_str(name);
        match after.strip_prefix('(') {
            Some(inner) if WRAPPERS.contains(&name) => rest = inner,
            _ => return kind,
        }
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

    #[test]
    fn a_kind_has_no_value() {
        use amc_project::Error as Project;
        let io = |code| std::io::Error::from_raw_os_error(code);
        let name = || "Dupont".to_owned();
        let shown = [
            kind(&Project::NotAProject(name().into())),
            kind(&amc_latex::Error::Read {
                path: name().into(),
                source: io(2),
            }),
            kind(&amc_latex::Error::InvalidLength(name())),
            kind(&amc_report::Error::Association(
                amc_association::Error::Project(Project::InvalidOption(name())),
            )),
        ];
        assert_eq!(
            shown,
            [
                "amc_project::error::Error::NotAProject",
                "amc_latex::error::Error::Read",
                "amc_latex::error::Error::InvalidLength",
                "amc_report::error::Error::Association::Project::InvalidOption",
            ]
        );
    }

    /// The errors of other programs may write a value anywhere.
    #[test]
    fn does_not_read_the_errors_of_others() {
        struct Other;
        impl std::fmt::Debug for Other {
            fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("Dupont(Ada)")
            }
        }
        assert!(kind(&Other).ends_with("::Other"));
        assert_eq!(kind(&"Dupont is missing"), "str");
        assert_eq!(
            kind(&"Dupont is missing".to_owned()),
            "alloc::string::String"
        );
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
