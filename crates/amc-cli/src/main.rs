use std::{path::PathBuf, process::ExitCode};

use amc_project::Project;
use clap::{Args, Parser, Subcommand, ValueEnum};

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
    /// Read scans, one page per file, with the options of the project
    ///
    /// Files that are upside down are turned: work on copies.
    Capture {
        project: PathBuf,
        #[arg(required = true)]
        scans: Vec<PathBuf>,
        #[command(flatten)]
        options: CaptureOptions,
    },
    /// Read any files: images, PDF scans, PDF forms
    ///
    /// The pages are copied to the project, so the files do not change.
    Import {
        project: PathBuf,
        #[arg(required = true)]
        files: Vec<PathBuf>,
        /// Password of the PDF files
        #[arg(long)]
        pdf_password: Option<String>,
        /// Pixels per inch for PDF pages that are not images
        #[arg(long, value_parser = clap::value_parser!(u32).range(72..=1200))]
        pdf_density: Option<u32>,
        #[command(flatten)]
        options: CaptureOptions,
    },
    /// Draw how a scan is understood, to find out why it is not recognized
    Diagnose {
        project: PathBuf,
        scan: PathBuf,
        /// PNG image to write
        output: PathBuf,
        #[command(flatten)]
        options: CaptureOptions,
    },
}

/// Settings that replace those of the project.
#[derive(Args)]
struct CaptureOptions {
    /// Whether some sheets were photocopied
    #[arg(long)]
    photocopied: Option<bool>,
    /// How the pages of photocopied sheets are grouped
    #[arg(long, value_enum)]
    grouping: Option<Grouping>,
    /// Number of the first photocopy
    #[arg(long)]
    first_copy: Option<i64>,
    /// Accepted relative difference for the size of corner marks
    #[arg(long)]
    mark_tolerance: Option<f64>,
    /// Brightness below which a pixel is dark, from 0 to 1
    #[arg(long)]
    dark_threshold: Option<f64>,
    /// Whether red ink is considered as white
    #[arg(long)]
    ignore_red: Option<bool>,
    /// Save images of the pages with the boxes that were read
    #[arg(long)]
    report_images: bool,
}

#[derive(Clone, Copy, ValueEnum)]
enum Grouping {
    Strict,
    SkipUnrecognized,
    Increasing,
    File,
}

impl CaptureOptions {
    fn settings(self, project: &Project) -> amc_omr::Result<amc_omr::Settings> {
        let mut settings = amc_omr::Settings::from_options(project.options())?;
        settings.photocopied = self.photocopied.or(settings.photocopied);
        settings.first_copy = self.first_copy;
        settings.report_images |= self.report_images;
        if let Some(grouping) = self.grouping {
            settings.grouping = match grouping {
                Grouping::Strict => amc_omr::Grouping::Strict,
                Grouping::SkipUnrecognized => amc_omr::Grouping::SkipUnrecognized,
                Grouping::Increasing => amc_omr::Grouping::Increasing,
                Grouping::File => amc_omr::Grouping::File,
            };
        }
        if let Some(tolerance) = self.mark_tolerance {
            settings.mark_tolerance = (tolerance, tolerance);
        }
        if let Some(threshold) = self.dark_threshold {
            settings.dark_threshold = threshold;
        }
        if let Some(ignore_red) = self.ignore_red {
            settings.ignore_red = ignore_red;
        }
        Ok(settings)
    }
}

fn run(command: Command) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    Ok(match command {
        Command::Info { project } => serde_json::json!(Project::open(&project)?.summary()?),
        Command::Upgrade { project } => serde_json::json!(Project::open(&project)?.upgrade()?),
        Command::Mark { project } => {
            let project = Project::open(&project)?;
            let settings = amc_scoring::Settings::from_options(project.options())?;
            serde_json::json!(amc_scoring::mark(&project, &settings)?)
        }
        Command::Capture {
            project,
            scans,
            options,
        } => {
            let project = Project::open(&project)?;
            let settings = options.settings(&project)?;
            serde_json::json!(amc_omr::capture(&project, &settings, &scans)?)
        }
        Command::Import {
            project,
            files,
            pdf_password,
            pdf_density,
            options,
        } => {
            let project = Project::open(&project)?;
            let mut settings = options.settings(&project)?;
            settings.pdf_password = pdf_password.unwrap_or(settings.pdf_password);
            settings.pdf_density = pdf_density.map_or(settings.pdf_density, f64::from);
            serde_json::json!(amc_omr::import(&project, &settings, &files)?)
        }
        Command::Diagnose {
            project,
            scan,
            output,
            options,
        } => {
            let project = Project::open(&project)?;
            let settings = options.settings(&project)?;
            let image = amc_omr::diagnose(&project, &settings, &scan)??;
            image.save_with_format(&output, amc_omr::ImageFormat::Png)?;
            serde_json::json!({ "image": output })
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
