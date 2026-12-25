//! What only LaTeX can draw: each passage becomes a page of a document, made with
//! the preamble of the source, and the Typst source shows this page.

use std::collections::BTreeMap;

use crate::{
    Conversion, Note, Reason,
    latex::{FIGURE, string},
};

/// Start of the lines of the log where the figures begin and end.
const MARK: &str = "AMCv2-figure:";

/// Environments that are boxes in a line of text. The others need a width.
const BOXES: [&str; 11] = [
    "tikzpicture",
    "tabular",
    "tabular*",
    "array",
    "circuitikz",
    "picture",
    "pspicture",
    "pspicture*",
    "minipage",
    "forest",
    "tikzcd",
];

/// Place and size of a figure, in points of TeX.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drawn {
    pub page: u32,
    pub width: f64,
    pub height: f64,
    pub depth: f64,
}

/// What LaTeX says of a figure.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Outcome {
    Drawn(Drawn),
    /// It prints nothing.
    Empty,
    Failed,
}

impl Conversion {
    /// A LaTeX document with a page for each of these figures.
    pub fn figures_source(&self, figures: &[usize]) -> String {
        let mut out = format!("{}\\begin{{document}}\n{SETUP}", self.preamble);
        for &i in figures {
            let latex = self.figures[i].latex.trim();
            let environment = latex
                .strip_prefix("\\begin{")
                .and_then(|t| t.split('}').next());
            let needs_width =
                environment.is_some_and(|name| !BOXES.contains(&name)) || latex.starts_with("\\[");
            let (start, end) = if needs_width {
                ("\\begin{minipage}{\\linewidth}", "\\end{minipage}")
            } else {
                ("", "")
            };
            // The end is on its own line, after a possible comment.
            out += &format!("\\AMCfigure{{{i}}}{{{start}%\n{latex}%\n{end}}}\n");
        }
        out + "\\csname @@end\\endcsname\n\\end{document}\n"
    }

    /// Puts the figures of a PDF file in the source. Those that LaTeX could not draw
    /// become marks that anyone sees.
    pub fn place_figures(&mut self, file: &str, outcomes: &BTreeMap<usize, Outcome>) {
        for (i, figure) in self.figures.iter().enumerate() {
            let code = match outcomes.get(&i).unwrap_or(&Outcome::Failed) {
                Outcome::Drawn(Drawn {
                    page,
                    width,
                    height,
                    depth,
                }) => {
                    let length = |x: &f64| format!("{:.2}pt", x * 72.0 / 72.27);
                    format!(
                        "#latex-figure({}, {page}, {}, {}, {})",
                        string(file),
                        length(width),
                        length(height),
                        length(depth)
                    )
                }
                Outcome::Empty => String::new(),
                Outcome::Failed => format!("#todo({})", string(&figure.latex)),
            };
            if code.starts_with("#todo") {
                for note in self
                    .notes
                    .iter_mut()
                    .filter(|n| is_about(n, figure.line, &figure.latex))
                {
                    note.reason = Reason::Lost;
                }
            }
            let marker = format!("{}{i}{}", FIGURE[0], FIGURE[1]);
            while let Some(at) = self.typst.find(&marker) {
                let end = at + marker.len();
                // What follows would be a part of the code.
                let is_joined =
                    !code.is_empty() && self.typst[end..].starts_with(['(', '[', '.', ';']);
                self.typst
                    .replace_range(at..end, &(code.clone() + if is_joined { ";" } else { "" }));
            }
        }
    }
}

fn is_about(note: &Note, line: u32, latex: &str) -> bool {
    note.reason == Reason::Figure && note.line == line && latex.trim().starts_with(&note.latex)
}

/// Reads the results in the log of LaTeX.
pub fn outcomes(log: &str) -> BTreeMap<usize, Outcome> {
    let mut found = BTreeMap::new();
    let mut current = None;
    let mut has_error = false;
    for line in log.lines() {
        if let Some(rest) = line.strip_prefix(MARK) {
            let mut parts = rest.trim().split(':');
            let Some(i) = parts.next().and_then(|i| i.parse::<usize>().ok()) else {
                continue;
            };
            let numbers: Vec<f64> = parts
                .filter_map(|p| p.trim_end_matches("pt").parse().ok())
                .collect();
            match numbers.as_slice() {
                [page, width, height, depth, questions] if current == Some(i) => {
                    let drawn = Drawn {
                        page: *page as u32,
                        width: *width,
                        height: *height,
                        depth: *depth,
                    };
                    // A picture of a question would have no boxes to read.
                    let outcome = if has_error || *questions > 0.0 {
                        Outcome::Failed
                    } else if drawn.page == 0 {
                        Outcome::Empty
                    } else {
                        Outcome::Drawn(drawn)
                    };
                    found.insert(i, outcome);
                    current = None;
                }
                _ => {
                    current = Some(i);
                    found.insert(i, Outcome::Failed);
                    has_error = false;
                }
            }
        } else if line.starts_with("! ") {
            has_error = true;
        }
    }
    found
}

/// Ships each figure on a page of its size, and writes this size in the log.
const SETUP: &str = r"\makeatletter
\newcount\AMC@figurepage
\newbox\AMC@figurebox
\newcount\AMC@figurequestions
\def\AMCmessage#1{\global\AMC@figurequestions=1 }
\ifdefined\pdfpagewidth\else\ifdefined\pagewidth
  \let\pdfpagewidth\pagewidth\let\pdfpageheight\pageheight
\fi\fi
\long\def\AMCfigure#1#2{%
  \typeout{AMCv2-figure:#1}%
  \global\AMC@figurequestions=0
  \begingroup
  \parindent=0pt
  \setbox\AMC@figurebox\hbox{\ignorespaces#2\unskip}%
  \global\setbox\AMC@figurebox\box\AMC@figurebox
  \endgroup
  \dimen0=\ht\AMC@figurebox\advance\dimen0\dp\AMC@figurebox
  \dimen2=\wd\AMC@figurebox
  \count0=0
  \ifdim\dimen0>0pt\ifdim\dimen2>0pt
    \global\advance\AMC@figurepage1
    \count0=\AMC@figurepage
  \fi\fi
  \typeout{AMCv2-figure:#1:\the\count0:\the\dimen2:\the\ht\AMC@figurebox:\the\dp\AMC@figurebox:\the\AMC@figurequestions}%
  \ifnum\count0>0
    \begingroup
    \hoffset=-1in \voffset=-1in
    \ifdefined\pdfpagewidth\pdfpagewidth=\dimen2 \pdfpageheight=\dimen0 \fi
    \shipout\vbox{%
      \ifdefined\pdfoutput\ifnum\pdfoutput=0 \special{papersize=\the\dimen2,\the\dimen0}\fi\fi
      \box\AMC@figurebox}%
    \endgroup
  \fi
}
\makeatother
";
