//! The pages of a source while it is written.

use serde::Serialize;
use typst::{
    foundations::{Label, Selector},
    introspection::{Introspector, MetadataElem},
    utils::PicoStr,
};
use typst_layout::PagedDocument;

use crate::{Job, Result, folder, message};

/// Pages, as SVG files, or the mistakes that prevent them.
#[derive(Debug, Default, Serialize)]
pub struct Preview {
    pub pages: Vec<String>,
    pub spots: Vec<Spot>,
    pub mistakes: Vec<Mistake>,
}

/// Where a question starts.
#[derive(Debug, PartialEq, Serialize)]
pub struct Spot {
    pub question: String,
    /// From 0.
    pub page: usize,
    /// Part of the page that is above.
    pub top: f64,
}

#[derive(Debug, Serialize)]
pub struct Mistake {
    /// File and line, if they are known.
    pub place: Option<(String, usize)>,
    pub message: String,
}

/// Results of former compilations that are kept, so that a change is seen at once.
const KEPT: usize = 10;

/// Draws a source, whose text is not that of its file.
pub fn preview(job: &Job, text: String) -> Result<Preview> {
    let folder = folder(job, Some(text))?;
    let result = typst::compile::<PagedDocument>(&folder).output;
    let preview = match result {
        Ok(document) => Preview {
            pages: document
                .pages()
                .iter()
                .map(|page| typst_svg::svg(page, &typst_svg::SvgOptions::default()))
                .collect(),
            spots: spots(&document),
            mistakes: Vec::new(),
        },
        Err(errors) => Preview {
            mistakes: errors
                .iter()
                .map(|error| message(&folder, error))
                .map(|(place, message)| Mistake { place, message })
                .collect(),
            ..Preview::default()
        },
    };
    typst::comemo::evict(KEPT);
    Ok(preview)
}

fn spots(document: &PagedDocument) -> Vec<Spot> {
    let label = Label::new(PicoStr::intern("amc")).expect("the name is not empty");
    let introspector = document.introspector();
    let mut spots: Vec<Spot> = Vec::new();
    for content in introspector.query(&Selector::Label(label)) {
        let Some(metadata) = content.to_packed::<MetadataElem>() else {
            continue;
        };
        // The first thing that the library says about a question.
        let value = serde_json::to_value(&metadata.value).unwrap_or_default();
        let (Some("message"), Some(question)) =
            (value["kind"].as_str(), value["question"].as_str())
        else {
            continue;
        };
        let place = content.location().and_then(|l| introspector.position(l));
        let Some(position) = place else {
            continue;
        };
        if spots.iter().any(|spot| spot.question == question) {
            continue;
        }
        let page = position.page.get() - 1;
        let height = document.pages()[page].frame.size().y;
        spots.push(Spot {
            question: question.to_owned(),
            page,
            top: position.point.y.to_pt() / height.to_pt(),
        });
    }
    spots
}
