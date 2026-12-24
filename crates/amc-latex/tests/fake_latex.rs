//! Stands for LaTeX: writes files that LaTeX made before.
//!
//! The source is made of lines `NAME=VALUE`. `files` is the folder of these
//! files. Each run is added to `runs.txt`.

use std::{
    collections::HashMap,
    fs,
    io::Write as _,
    path::{Path, PathBuf},
};

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let option = |name| arguments.iter().find_map(|a| a.strip_prefix(name));
    let job = option("--jobname=").unwrap();
    let directory = Path::new(option("-output-directory=").unwrap_or("."));
    let source = fs::read_to_string(arguments.last().unwrap()).unwrap();
    let source: HashMap<&str, &str> = source.lines().filter_map(|l| l.split_once('=')).collect();
    let settings = fs::read_to_string(format!("{job}-config.tex")).unwrap();
    let mut runs = fs::File::options()
        .create(true)
        .append(true)
        .open("runs.txt")
        .unwrap();
    runs.write_all(settings.as_bytes()).unwrap();

    // The package must be found on a computer without AMC, after all others.
    let folders = std::env::var_os("TEXINPUTS").unwrap();
    let folders: Vec<PathBuf> = std::env::split_paths(&folders).collect();
    assert!(folders.len() > 1);
    let package = folders.last().unwrap().join("automultiplechoice.sty");
    assert!(
        fs::read_to_string(package)
            .unwrap()
            .contains("ProvidesPackage")
    );

    println!("AMC version: test");
    let (xy, amc) = if settings.contains("SujetExterne") {
        ("subject.xy", "strategy.amc")
    } else if settings.contains("CatalogExterne") {
        ("subject.xy", "catalog.amc")
    } else if settings.contains("CorrigeIndivExterne") {
        ("solutions.xy", "strategy.amc")
    } else {
        ("subject.xy", "strategy.amc")
    };
    if source
        .get("error")
        .is_some_and(|name| settings.contains(name))
    {
        println!("! Undefined control sequence.\nl.1 \\foo\n");
        std::process::exit(1);
    }
    let auxiliary = format!("{job}.aux");
    if source.contains_key("references") && !Path::new(&auxiliary).exists() {
        fs::write(auxiliary, "").unwrap();
        println!("LaTeX Warning: Label(s) may have changed. Rerun to get cross-references right.");
    }
    let files = PathBuf::from(source["files"]);
    fs::create_dir_all(directory).unwrap();
    let output = directory.join(job);
    let first = settings.split_once("AMCid@etudstart\\endcsname=");
    let first = first.map_or(1, |(_, text)| {
        let end = text.find('\\').unwrap();
        text[..end].parse().unwrap()
    });
    for (name, extension) in [(xy, "xy"), (amc, "amc")] {
        let content = fs::read_to_string(files.join(name)).unwrap();
        let content: String = content.lines().map(|line| renumber(line, first)).collect();
        fs::write(output.with_extension(extension), content).unwrap();
    }
    if arguments.iter().any(|argument| argument == "-recorder") {
        let folder = std::env::current_dir().unwrap();
        let mut list = format!("PWD {}\n", folder.display());
        let read = source.get("reads").copied().unwrap_or_default();
        let read = read.split(',').filter(|name| !name.is_empty());
        for name in read.chain([arguments.last().unwrap().as_str()]) {
            list += &format!("INPUT ./{name}\n");
        }
        list += &format!("OUTPUT {job}.aux\nINPUT {job}.aux\n");
        fs::write(output.with_extension("fls"), list).unwrap();
    }
    fs::write(output.with_extension("pdf"), &settings).unwrap();
    let missing = source.get("missing").map(|letter| {
        format!("Missing character: There is no {letter} (U+4E2D) in font Some Font!\n")
    });
    fs::write(output.with_extension("log"), missing.unwrap_or_default()).unwrap();
    let name = output.to_string_lossy().replace('\\', "/");
    println!("Output written on {name}.pdf (1 page, 1 byte).");
}

/// The line for a subject whose first sheet has this number, instead of 1.
fn renumber(line: &str, first: i64) -> String {
    let starts = [
        "\\page{",
        "\\tracepos{",
        "\\boxchar{",
        "\\questionnum{",
        "\\rngstate{",
        "\\association{",
        "\\dontscan{",
        "\\dontannotate{",
        "\\retick{",
        "\\message{ETU=",
    ];
    let start = starts.iter().find(|start| line.starts_with(**start));
    let number = start.and_then(|start| {
        let rest = &line[start.len()..];
        let end = rest.find(|c: char| !c.is_ascii_digit())?;
        let sheet: i64 = rest[..end].parse().ok()?;
        Some(format!("{start}{}{}", sheet + first - 1, &rest[end..]))
    });
    number.unwrap_or_else(|| line.to_owned()) + "\n"
}
