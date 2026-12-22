use std::{path::PathBuf, process::ExitCode};

use amc_project::Project;
use amc_scoring::Settings;
use clap::{Parser, Subcommand};

/// Auto Multiple Choice projects from the command line. Results are JSON.
#[derive(Parser)]
#[command(name = "amcv2", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Describe a project without modifying it
    Info { project: PathBuf },
    /// Upgrade databases written by an older AMC, after a backup
    Upgrade { project: PathBuf },
    /// Compute the marks, with the options of the project
    Mark { project: PathBuf },
}

fn run(command: Command) -> amc_scoring::Result<serde_json::Value> {
    Ok(match command {
        Command::Info { project } => serde_json::json!(Project::open(&project)?.summary()?),
        Command::Upgrade { project } => serde_json::json!(Project::open(&project)?.upgrade()?),
        Command::Mark { project } => {
            let project = Project::open(&project)?;
            let settings = Settings::from_options(project.options())?;
            serde_json::json!(amc_scoring::mark(&project, &settings)?)
        }
    })
}

fn main() -> ExitCode {
    match run(Cli::parse().command) {
        Ok(result) => {
            println!("{result:#}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("amcv2: {error}");
            ExitCode::FAILURE
        }
    }
}
