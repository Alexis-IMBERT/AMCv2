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
        if !self.end_switches(&[kind], Some(switch.clone())) {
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
        if !self.end_switches(ended, Some(switch.clone())) {
            self.apply(vec![switch], out);
        }
    }

    /// Whether this command is a switch, which is then applied.
    pub(super) fn is_switch(&mut self, name: &str, out: &mut Markup) -> bool {
        let is_old = name.len() == 2;
        match name {
            "bf" | "bfseries" => self.font(Weight, "strong", is_old, out),
            "it" | "itshape" | "sl" | "slshape" => self.font(Shape, "emph", is_old, out),
            "em" => {
                let is_emphasized = self.switches.open.iter().any(|(group, switch)| {
                    *group == self.reader.group
                        && matches!(switch, Switch::Function(Shape, name) if name == "emph")
                });
                if is_emphasized {
                    self.end_switches(&[Shape], None);
                } else {
                    self.font(Shape, "emph", false, out);
                }
            }
            "sc" | "scshape" => self.font(Shape, "smallcaps", is_old, out),
            "tt" | "ttfamily" => self.font(Family, "typewriter", is_old, out),
            "rm" | "normalfont" => {
                self.end_switches(&[Family, Weight, Shape], None);
            }
            "rmfamily" => {
                self.end_switches(&[Family], None);
            }
            "mdseries" | "md" => {
                self.end_switches(&[Weight], None);
            }
            "upshape" | "up" => {
                self.end_switches(&[Shape], None);
            }
            "sf" | "sffamily" => {
                self.note(Reason::Changed, &format!("\\{name}"));
                self.end_switches(
                    if is_old {
                        &[Family, Weight, Shape]
                    } else {
                        &[Family]
                    },
                    None,
                );
            }
            "centering" | "center" => {
                self.switch(Switch::Function(Align, "align(center)".into()), out);
            }
            "raggedleft" => self.switch(Switch::Function(Align, "align(right)".into()), out),
            "raggedright" => {
                self.end_switches(&[Align], None);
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
    fn end_switches(&mut self, kinds: &[Kind], next: Option<Switch>) -> bool {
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
            let state = (self.size, self.is_typewriter);
            let function = match &switch {
                Switch::Size(size) => {
                    let relative = size / self.size;
                    self.size = *size;
                    ((relative - 1.).abs() >= 1e-6)
                        .then(|| format!("text(size: {}em)", length::number(relative)))
                }
                Switch::Function(kind, function) => {
                    self.is_typewriter |= *kind == Family;
                    Some(function.clone())
                }
            };
            self.switches.open.push((self.reader.group, switch));
            let mut inside = Markup::default();
            self.apply(others, &mut inside);
            self.rest_into(&mut inside);
            self.switches.open.truncate(index);
            (self.size, self.is_typewriter) = state;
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
