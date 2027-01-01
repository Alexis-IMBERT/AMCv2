//! Commands such as `\bf` or `\small`, that change all that is left in their
//! group, or what is before another one of the same kind.

use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Size,
    Color,
    Align,
    Family,
    Weight,
    Shape,
}
use Kind::{Align, Color, Family, Shape, Size, Weight};

#[derive(Debug, Clone)]
pub(super) enum Switch {
    /// Compared to the text of the document.
    Size(f64),
    Function(Kind, String),
}

impl Switch {
    fn kind(&self) -> Kind {
        match self {
            Self::Size(_) => Size,
            Self::Function(kind, _) => *kind,
        }
    }
}

/// The switches that apply to what is being read.
#[derive(Debug, Default)]
pub(super) struct Switches {
    /// With the group of each one. The last one is inside the others.
    open: Vec<(usize, Switch)>,
    /// The one that must end now, with those inside it.
    ending: Option<usize>,
    /// Those that come after it.
    next: Vec<Switch>,
}

impl Switches {
    pub fn is_ending(&self) -> bool {
        self.ending.is_some()
    }
}

impl Converter<'_> {
    /// Applies a switch, up to the end of the group or to one that replaces it.
    pub(super) fn switch(&mut self, switch: Switch, out: &mut Markup) {
        let kind = switch.kind();
        if !self.end_switches(&[kind], vec![switch.clone()]) {
            self.apply(vec![switch], out);
        }
    }

    /// A font: the old commands, such as `\bf`, also end the other switches.
    fn font(&mut self, kind: Kind, function: &str, is_old: bool, out: &mut Markup) {
        let switch = Switch::Function(kind, function.into());
        let ended: &[Kind] = if is_old {
            &[Family, Weight, Shape]
        } else {
            &[kind]
        };
        if !self.end_switches(ended, vec![switch.clone()]) {
            self.apply(vec![switch], out);
        }
    }

    /// Goes back to the font of the text, also where another group has changed it.
    fn plain(&mut self, kinds: &[Kind], out: &mut Markup) {
        let next: Vec<_> = [(Weight, "medium"), (Shape, "upright")]
            .into_iter()
            .filter(|(kind, _)| kinds.contains(kind))
            .map(|(kind, name)| Switch::Function(kind, name.into()))
            .collect();
        if !self.end_switches(kinds, next.clone()) {
            self.apply(next, out);
        }
    }

    /// The Typst function that gives this weight or shape to the text, if it does
    /// not have it already: in Typst, two emphases cancel each other.
    pub(super) fn restyle(&mut self, kind: Kind, name: &str) -> Option<String> {
        match (kind, name) {
            (Weight, _) => {
                let is_bold = name == "strong";
                let function = if is_bold {
                    "strong"
                } else {
                    "strong(delta: -300)"
                };
                (std::mem::replace(&mut self.is_bold, is_bold) != is_bold).then(|| function.into())
            }
            (Shape, "emph" | "upright") => {
                let is_italic = name == "emph";
                (std::mem::replace(&mut self.is_italic, is_italic) != is_italic)
                    .then(|| "emph".into())
            }
            _ => Some(name.into()),
        }
    }

    /// `\textbf{…}` and the like.
    pub(super) fn styled(&mut self, styles: &[(Kind, &str)], out: &mut Markup) {
        let state = (self.is_bold, self.is_italic);
        let functions: Vec<_> = styles
            .iter()
            .filter_map(|(kind, name)| self.restyle(*kind, name))
            .collect();
        let mut inside = self.argument();
        (self.is_bold, self.is_italic) = state;
        for function in functions {
            let mut outside = Markup::default();
            self.wrapped(&inside, &function, &mut outside);
            inside = outside.out;
        }
        out.markup(&inside);
    }

    /// A switch before the sheets is for the whole document: it cannot be around
    /// them, which are not in the text.
    fn document_switch(&mut self, name: &str, out: &Markup) -> bool {
        let is_old = name.len() == 2;
        let fonts = &[Family, Weight, Shape];
        // What it changes, and what it sets.
        let (kinds, rule): (&[Kind], _) = match name {
            "bf" | "bfseries" => (&[Weight], Some("text(weight: \"bold\")".into())),
            "it" | "itshape" | "sl" | "slshape" | "em" => {
                let rule =
                    (name != "em" || !self.is_italic).then(|| "text(style: \"italic\")".to_owned());
                (&[Shape], rule)
            }
            "sc" | "scshape" => (&[Shape], Some("text(features: (\"smcp\",))".into())),
            "tt" | "ttfamily" => {
                let rule = "text(font: \"DejaVu Sans Mono\", size: 0.872em)";
                (&[Family], Some(rule.into()))
            }
            "sf" | "sffamily" => {
                self.note(Reason::Changed, &format!("\\{name}"));
                (&[Family], None)
            }
            "rm" | "normalfont" => (fonts, None),
            "rmfamily" => (&[Family], None),
            "mdseries" | "md" => (&[Weight], None),
            "upshape" | "up" => (&[Shape], None),
            "centering" | "center" => (&[Align], Some("align(center)".into())),
            "raggedleft" => (&[Align], Some("align(right)".into())),
            "raggedright" => (&[Align], None),
            "color" => {
                let color = self.color_argument();
                (&[Color], Some(format!("text(fill: {color})")))
            }
            _ => return false,
        };
        let former = self.document_rules.clone();
        let ended = if is_old { fonts } else { kinds };
        self.document_rules
            .retain(|(kind, _)| !ended.contains(kind));
        if let (Some(rule), [kind]) = (rule, kinds) {
            self.document_rules.push((*kind, rule));
        }
        if former != self.document_rules && definitions(&out.out).1.is_some() {
            // The text before it changes too.
            self.note(Reason::Option, &format!("\\{name}"));
        }
        let has = |rule: &str| self.document_rules.iter().any(|(_, r)| r.contains(rule));
        (self.is_bold, self.is_italic) = (has("weight"), has("style"));
        self.is_typewriter = has("font");
        true
    }

    /// Whether this command is a switch, which is then applied.
    pub(super) fn is_switch(&mut self, name: &str, out: &mut Markup) -> bool {
        if self.depth == 0 && !self.has_exam {
            return self.document_switch(name, out);
        }
        let is_old = name.len() == 2;
        match name {
            "bf" | "bfseries" => self.font(Weight, "strong", is_old, out),
            "it" | "itshape" | "sl" | "slshape" => self.font(Shape, "emph", is_old, out),
            "em" => {
                let shape = if self.is_italic { "upright" } else { "emph" };
                self.font(Shape, shape, false, out);
            }
            "sc" | "scshape" => self.font(Shape, "smallcaps", is_old, out),
            "tt" | "ttfamily" => self.font(Family, "typewriter", is_old, out),
            "rm" | "normalfont" => self.plain(&[Family, Weight, Shape], out),
            "rmfamily" => self.plain(&[Family], out),
            "mdseries" | "md" => self.plain(&[Weight], out),
            "upshape" | "up" => self.plain(&[Shape], out),
            "sf" | "sffamily" => {
                self.note(Reason::Changed, &format!("\\{name}"));
                let kinds: &[Kind] = if is_old {
                    &[Family, Weight, Shape]
                } else {
                    &[Family]
                };
                self.plain(kinds, out);
            }
            "centering" | "center" => {
                self.switch(Switch::Function(Align, "align(center)".into()), out);
            }
            "raggedleft" => self.switch(Switch::Function(Align, "align(right)".into()), out),
            "raggedright" => {
                self.end_switches(&[Align], vec![]);
            }
            "color" => {
                let color = self.color_argument();
                let function = format!("text(fill: {color})");
                self.switch(Switch::Function(Color, function), out);
            }
            _ => return false,
        }
        true
    }

    /// Ends the switches of these kinds in the current group. The others that were
    /// inside go on after, then `next`. False if there is none.
    fn end_switches(&mut self, kinds: &[Kind], next: Vec<Switch>) -> bool {
        let group = self.reader.group;
        let is_ended =
            |(of, switch): &(usize, Switch)| *of == group && kinds.contains(&switch.kind());
        let Some(first) = self.switches.open.iter().position(is_ended) else {
            return false;
        };
        let inside = self.switches.open[first..].iter();
        self.switches.next = inside
            .filter(|open| !is_ended(open))
            .map(|(_, switch)| switch.clone())
            .chain(next)
            .collect();
        self.switches.ending = Some(first);
        true
    }

    /// Applies switches, the first one around the others.
    ///
    /// They follow each other instead of going into each other: Typst has a limit.
    fn apply(&mut self, mut switches: Vec<Switch>, out: &mut Markup) {
        while !switches.is_empty() {
            let others = switches.split_off(1);
            let Some(switch) = switches.pop() else {
                return;
            };
            let index = self.switches.open.len();
            let state = (self.size, self.is_typewriter, self.is_bold, self.is_italic);
            let function = match &switch {
                Switch::Size(size) => {
                    let relative = size / self.size;
                    self.size = *size;
                    ((relative - 1.).abs() >= 1e-6)
                        .then(|| format!("text(size: {}em)", length::number(relative)))
                }
                Switch::Function(kind, function) => {
                    self.is_typewriter |= *kind == Family;
                    self.restyle(*kind, function)
                }
            };
            self.switches.open.push((self.reader.group, switch));
            let mut inside = Markup::default();
            self.apply(others, &mut inside);
            self.rest_into(&mut inside);
            self.switches.open.truncate(index);
            (self.size, self.is_typewriter, self.is_bold, self.is_italic) = state;
            match function {
                Some(function) => self.wrapped(&inside.out, &function, out),
                None => out.markup(&inside.out),
            }
            if self.switches.ending == Some(index) {
                self.switches.ending = None;
                switches = std::mem::take(&mut self.switches.next);
            }
        }
    }
}

/// Whether a command only changes the letters that follow.
pub(super) fn is_font(name: &str) -> bool {
    SIZES.iter().any(|(size, _)| *size == name)
        || matches!(
            name,
            "bf" | "bfseries"
                | "it"
                | "itshape"
                | "sl"
                | "slshape"
                | "em"
                | "sc"
                | "scshape"
                | "tt"
                | "ttfamily"
                | "rm"
                | "rmfamily"
                | "normalfont"
                | "mdseries"
                | "md"
                | "upshape"
                | "up"
                | "sf"
                | "sffamily"
        )
}
