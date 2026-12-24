//! Printers of the system, with the commands of CUPS or, on Windows, with
//! PowerShell.

use std::{path::Path, process::Command};

use serde::Serialize;

use super::windows;
use crate::{Error, Result};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Printer {
    pub name: String,
    pub default: bool,
    pub options: Vec<PrinterOption>,
}

/// Something that a printer can do, such as `Duplex`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PrinterOption {
    pub name: String,
    pub description: String,
    pub values: Vec<String>,
    pub default: Option<String>,
}

/// Printers of this computer.
pub fn printers() -> Result<Vec<Printer>> {
    if cfg!(windows) {
        return windows::printers();
    }
    let names = run("lpstat", &["-e"])?;
    // This fails when there is none.
    let default = run("lpstat", &["-d"]).unwrap_or_default();
    let default = default.rsplit_once(": ").map(|(_, name)| name.trim());
    let printers = names.lines().map(str::trim).filter(|name| !name.is_empty());
    let printers = printers.map(|name| Printer {
        name: name.to_owned(),
        default: default == Some(name),
        options: options(&run("lpoptions", &["-p", name, "-l"]).unwrap_or_default()),
    });
    Ok(printers.collect())
}

/// Reads lines such as `Duplex/2-Sided Printing: *None DuplexNoTumble`.
fn options(text: &str) -> Vec<PrinterOption> {
    let option = |line: &str| {
        let (name, values) = line.split_once(':')?;
        let (name, description) = name.split_once('/')?;
        let values = values.split_whitespace();
        let default = values.clone().find_map(|value| value.strip_prefix('*'));
        Some(PrinterOption {
            name: name.to_owned(),
            description: description.to_owned(),
            values: values
                .map(|value| value.strip_prefix('*').unwrap_or(value).to_owned())
                .collect(),
            default: default.map(Into::into),
        })
    };
    text.lines().filter_map(option).collect()
}

/// Gives a file to a printer, that of the system by default.
pub fn print(
    printer: Option<&str>,
    options: &[(String, String)],
    title: &str,
    file: &Path,
) -> Result<()> {
    if cfg!(windows) {
        return windows::print(printer, options, title, file);
    }
    let mut command = amc_project::command("lp");
    if let Some(printer) = printer {
        command.args(["-d", printer]);
    }
    command.args(["-t", title]);
    for (name, value) in options {
        command.arg("-o").arg(format!("{name}={value}"));
    }
    output(command.arg(file)).map(drop)
}

fn run(program: &str, arguments: &[&str]) -> Result<String> {
    // The answers are read, so they must not be translated.
    output(
        amc_project::command(program)
            .args(arguments)
            .env("LC_ALL", "C"),
    )
}

/// Runs a program that must succeed, and returns what it says.
pub fn output(command: &mut Command) -> Result<String> {
    let program = command.get_program().to_string_lossy().into_owned();
    let failed = |reason| Error::Print { program, reason };
    let output = match command.output() {
        Ok(output) => output,
        Err(error) => return Err(failed(error.to_string())),
    };
    if !output.status.success() {
        let message = String::from_utf8_lossy(&output.stderr);
        let message = message.trim();
        return Err(failed(match message {
            "" => output.status.to_string(),
            message => message.to_owned(),
        }));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_options_of_a_printer() {
        let text = "PageSize/Media Size: Letter *A4\n\nother\nDuplex/2-Sided: None Long\n";
        let options = options(text);
        assert_eq!(options.len(), 2);
        assert_eq!(options[0].name, "PageSize");
        assert_eq!(options[0].description, "Media Size");
        assert_eq!(options[0].values, ["Letter", "A4"]);
        assert_eq!(options[0].default.as_deref(), Some("A4"));
        assert_eq!(options[1].default, None);
    }
}
