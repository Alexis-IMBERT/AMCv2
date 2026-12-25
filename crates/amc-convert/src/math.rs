//! Formulas: from LaTeX to Typst.

use crate::lex::{Tok, Token};
use crate::reader::Reader;

/// Symbols whose names differ, or that need a space around their Typst name.
const SYMBOLS: &str = "
alpha alpha|beta beta|gamma gamma|delta delta|epsilon epsilon.alt|varepsilon epsilon|zeta zeta|eta eta
theta theta|vartheta theta.alt|iota iota|kappa kappa|varkappa kappa.alt|lambda lambda|mu mu|nu nu|xi xi|omicron omicron
pi pi|varpi pi.alt|rho rho|varrho rho.alt|sigma sigma|varsigma sigma.alt|tau tau|upsilon upsilon
phi phi.alt|varphi phi|chi chi|psi psi|omega omega
Gamma Gamma|Delta Delta|Theta Theta|Lambda Lambda|Xi Xi|Pi Pi|Sigma Sigma|Upsilon Upsilon|Phi Phi|Psi Psi|Omega Omega
varGamma italic(Gamma)|varDelta italic(Delta)|varOmega italic(Omega)|varPhi italic(Phi)|varPsi italic(Psi)
pm plus.minus|mp minus.plus|times times|div div|cdot dot|ast ast|star star|circ compose|bullet bullet
cap inter|cup union|sqcap inter.sq|sqcup union.sq|uplus union.plus|setminus without|smallsetminus without
wedge and|land and|vee or|lor or|neg not|lnot not|oplus plus.o|ominus minus.o|otimes times.o|odot dot.o|oslash slash.o
bigoplus plus.o.big|bigotimes times.o.big|bigodot dot.o.big|bigcup union.big|bigcap inter.big|bigvee or.big|bigwedge and.big
biguplus union.plus.big|bigsqcup union.sq.big|sum sum|prod product|coprod product.co|int integral|iint integral.double
iiint integral.triple|oint integral.cont
le lt.eq|leq lt.eq|ge gt.eq|geq gt.eq|leqslant lt.eq.slant|geqslant gt.eq.slant|ll lt.double|gg gt.double
ne eq.not|neq eq.not|equiv equiv|sim tilde.op|simeq tilde.eq|approx approx|cong tilde.equiv|propto prop|doteq eq.dots
triangleq eq.delta|coloneqq colon.eq|lt lt|gt gt|prec prec|succ succ|preceq prec.eq|succeq succ.eq|asymp asymp
in in|notin in.not|ni in.rev|subset subset|supset supset|subseteq subset.eq|supseteq supset.eq|subsetneq subset.neq
supsetneq supset.neq|nsubseteq subset.eq.not|nsubset subset.not|sqsubseteq subset.eq.sq|sqsupseteq supset.eq.sq
emptyset emptyset|varnothing emptyset|forall forall|exists exists|nexists exists.not|partial partial|nabla nabla|infty infinity
perp perp|bot bot|top top|parallel parallel|nparallel parallel.not|mid divides|nmid divides.not|vdash tack.r|dashv tack.l|models tack.r.double|vDash tack.r.double
angle angle|measuredangle angle.arc|triangle triangle.stroked.t|square square.stroked|Box square.stroked|blacksquare square.filled|diamond diamond.stroked.small
to arrow.r|rightarrow arrow.r|leftarrow arrow.l|gets arrow.l|leftrightarrow arrow.l.r|uparrow arrow.t|downarrow arrow.b|updownarrow arrow.t.b
Rightarrow arrow.r.double|Leftarrow arrow.l.double|Leftrightarrow arrow.l.r.double|Uparrow arrow.t.double|Downarrow arrow.b.double
longrightarrow arrow.r.long|longleftarrow arrow.l.long|longleftrightarrow arrow.l.r.long|Longrightarrow arrow.r.double.long
Longleftarrow arrow.l.double.long|Longleftrightarrow arrow.l.r.double.long|implies arrow.r.double.long|impliedby arrow.l.double.long|iff arrow.l.r.double.long
mapsto arrow.r.bar|longmapsto arrow.r.long.bar|hookrightarrow arrow.r.hook|hookleftarrow arrow.l.hook|nearrow arrow.tr|searrow arrow.br|swarrow arrow.bl|nwarrow arrow.tl
twoheadrightarrow arrow.r.twohead|rightharpoonup harpoon.rt|rightleftharpoons harpoons.rtlb|leftrightharpoons harpoons.ltrb|rightleftarrows arrows.rl
ldots dots.h|dots dots.h|dotsc dots.h|dotsb dots.h.c|cdots dots.h.c|vdots dots.v|ddots dots.down
prime prime|hbar planck|ell ell|Re Re|Im Im|aleph aleph|wp weierstrass|imath dotless.i|jmath dotless.j
langle chevron.l|rangle chevron.r|lfloor floor.l|rfloor floor.r|lceil ceil.l|rceil ceil.r|lbrace {|rbrace }|lbrack \\[|rbrack \\]
llbracket bracket.l.stroked|rrbracket bracket.r.stroked|lvert bar.v|rvert bar.v|vert bar.v|lVert bar.v.double|rVert bar.v.double|Vert bar.v.double
clubsuit suit.club.filled|diamondsuit suit.diamond.stroked|heartsuit suit.heart.stroked|spadesuit suit.spade.filled
checkmark checkmark|dagger dagger|ddagger dagger.double|therefore therefore|because because|colon :|S section|P pilcrow|pounds pound|copyright copyright
backslash backslash|degree degree|complement complement|lozenge lozenge.stroked|flat flat|sharp sharp|natural natural
quad quad|qquad wide|sin sin|cos cos|tan tan|cot cot|sec sec|csc csc|arcsin arcsin|arccos arccos|arctan arctan|sinh sinh|cosh cosh|tanh tanh|coth coth
ln ln|log log|lg lg|exp exp|det det|dim dim|ker ker|deg deg|gcd gcd|lim lim|limsup limsup|liminf liminf|max max|min min|sup sup|inf inf|arg arg|hom hom|Pr Pr
";

/// Commands with one argument that are functions in Typst.
const FUNCTIONS: &str = "
sqrt sqrt|overline overline|underline underline|bar macron|hat hat|widehat hat|tilde tilde|widetilde tilde|vec arrow|overrightarrow arrow
dot dot|ddot dot.double|acute acute|grave grave|check caron|breve breve|mathring circle|overleftarrow arrow.l
mathbb bb|mathds bb|Bbb bb|mathcal cal|mathscr scr|mathfrak frak|mathsf sans|mathtt mono|mathit italic|mathnormal italic
boldsymbol bold|bm bold|pmb bold|phantom hide|cancel cancel|boxed #rect
";

fn find(table: &'static str, name: &str) -> Option<&'static str> {
    table
        .split(['|', '\n'])
        .find_map(|entry| entry.strip_prefix(name)?.strip_prefix(' '))
}

/// Typst for the inside of a formula, or the command that has no equivalent.
pub fn convert(
    reader: &mut Reader,
    tokens: Vec<Token>,
    names: &[String],
) -> Result<String, String> {
    let rest = reader.swap(tokens);
    let result = Math {
        reader,
        names,
        nested: 0,
    }
    .sequence(&|_| false);
    reader.restore(rest);
    result
}

/// How many pieces of a formula may contain each other. LaTeX draws the formulas
/// that have more.
const MOST_NESTED: usize = 100;

struct Math<'a> {
    reader: &'a mut Reader,
    /// Variables of the Typst source, with the same names as their macros.
    names: &'a [String],
    /// Pieces that are being read, one inside the other.
    nested: usize,
}

/// A piece of a formula.
#[derive(Default)]
struct Atom {
    text: String,
    /// Several pieces that must be kept together before `_` or `^`.
    is_group: bool,
}

fn atom(text: impl Into<String>) -> Option<Atom> {
    Some(Atom {
        text: text.into(),
        is_group: false,
    })
}

impl Math<'_> {
    /// Reads a part that may contain itself, down to a limit.
    fn within<T>(
        &mut self,
        read: impl FnOnce(&mut Self) -> Result<T, String>,
    ) -> Result<T, String> {
        if self.nested == MOST_NESTED {
            return Err("nested".into());
        }
        self.nested += 1;
        let result = read(self);
        self.nested -= 1;
        result
    }

    fn sequence(&mut self, is_end: &dyn Fn(&Tok) -> bool) -> Result<String, String> {
        self.within(|math| math.pieces(is_end))
    }

    fn pieces(&mut self, is_end: &dyn Fn(&Tok) -> bool) -> Result<String, String> {
        let mut out = String::new();
        while let Some(tok) = self.reader.peek() {
            if is_end(tok) {
                break;
            }
            if self.reader.expand() {
                continue;
            }
            let next = self.reader.peek().cloned();
            // `\over` and the styles take all that is around them.
            if let Some(Tok::Cmd(name)) = next {
                match name.as_str() {
                    "over" | "atop" | "choose" => {
                        self.reader.next();
                        let below = self.sequence(is_end)?;
                        let function = if name == "over" { "frac" } else { "binom" };
                        return Ok(format!(
                            "{function}({}, {})",
                            argument(&out),
                            argument(&below)
                        ));
                    }
                    "displaystyle" | "textstyle" | "scriptstyle" | "bf" | "rm" | "it" | "cal"
                    | "sf" | "tt" => {
                        self.reader.next();
                        let inside = self.sequence(is_end)?;
                        let function = match name.as_str() {
                            "displaystyle" => "display",
                            "textstyle" => "inline",
                            "scriptstyle" => "script",
                            "bf" => {
                                return Ok(join(
                                    &out,
                                    &format!("upright(bold({}))", argument(&inside)),
                                ));
                            }
                            "rm" => "upright",
                            "it" => "italic",
                            "cal" => "cal",
                            "sf" => "sans",
                            _ => "mono",
                        };
                        // A whole formula in display style is more readable this way.
                        return Ok(join(&out, &format!("{function}({})", argument(&inside))));
                    }
                    _ => {}
                }
            }
            if let Some(next) = self.atom()? {
                let text = self.scripts(next)?;
                out = join(&out, &text);
            }
        }
        Ok(out)
    }

    /// The indices and exponents that follow a piece.
    fn scripts(&mut self, base: Atom) -> Result<String, String> {
        let mut limits = "";
        let (mut below, mut above) = (None, None);
        let mut primes = 0;
        loop {
            match self.reader.peek_after_spaces() {
                Some(Tok::Cmd(name)) if name == "limits" || name == "nolimits" => {
                    limits = if name == "limits" {
                        "limits"
                    } else {
                        "scripts"
                    };
                    self.reader.skip_spaces();
                    self.reader.next();
                }
                Some(Tok::Char('_')) if below.is_none() => {
                    self.reader.take_char('_');
                    below = Some(self.argument()?);
                }
                Some(Tok::Char('^')) if above.is_none() => {
                    self.reader.take_char('^');
                    above = Some(self.argument()?);
                }
                Some(Tok::Char('\'')) => {
                    self.reader.take_char('\'');
                    primes += 1;
                }
                _ => break,
            }
        }
        let has_scripts = below.is_some() || above.is_some() || primes > 0;
        if !has_scripts {
            return Ok(base.text);
        }
        let mut text = match (base.text.as_str(), limits) {
            ("", _) => "\"\"".to_owned(),
            (_, "") if base.is_group => {
                let mut text = format!("attach({}", argument(&base.text));
                if let Some(below) = &below {
                    text += &format!(", b: {}", argument(below));
                }
                let mut top = "prime ".repeat(primes);
                top += above.as_deref().unwrap_or_default();
                if !top.is_empty() {
                    text += &format!(", t: {}", argument(top.trim()));
                }
                return Ok(text + ")");
            }
            (_, "") => base.text,
            (_, limits) => format!("{limits}({})", argument(&base.text)),
        };
        text += &"'".repeat(primes);
        for (mark, script) in [('_', below), ('^', above)] {
            let Some(script) = script else { continue };
            text.push(mark);
            let is_simple = script.chars().count() == 1
                && script.chars().all(char::is_alphanumeric)
                || !script.is_empty() && script.chars().all(|c| c.is_ascii_digit())
                || script.len() > 1 && script.chars().all(|c| c.is_ascii_alphabetic());
            if is_simple {
                text += &script;
            } else {
                text += &format!("({})", if script.is_empty() { "\"\"" } else { &script });
            }
        }
        Ok(text)
    }

    /// An argument of a command, converted.
    fn argument(&mut self) -> Result<String, String> {
        let text = self.raw_argument()?;
        Ok(self.as_content(text))
    }

    /// A number is content only in a formula of its own.
    fn as_content(&self, text: String) -> String {
        if self.names.iter().any(|n| text.trim_start_matches('#') == n) {
            format!("#${text}$")
        } else {
            text
        }
    }

    fn raw_argument(&mut self) -> Result<String, String> {
        self.reader.skip_blank();
        while self.reader.peek() != Some(&Tok::Open) && self.reader.expand() {}
        match self.reader.peek() {
            Some(Tok::Open) => {
                self.reader.next();
                let text = self.sequence(&|t| *t == Tok::Close)?;
                self.reader.next();
                Ok(text)
            }
            Some(Tok::Char(c)) if c.is_ascii_digit() => {
                let text = c.to_string();
                self.reader.next();
                Ok(text)
            }
            _ => Ok(self.atom()?.unwrap_or_default().text),
        }
    }

    fn text(&mut self) -> Result<String, String> {
        let tokens = self.reader.argument();
        let mut out = String::new();
        let mut word = String::new();
        let rest = self.reader.swap(tokens);
        while let Some(tok) = self.reader.peek().cloned() {
            if self.reader.expand() {
                continue;
            }
            self.reader.next();
            match tok {
                Tok::Dollar(_) => {
                    let inside = self.sequence(&|t| matches!(t, Tok::Dollar(_)))?;
                    self.reader.next();
                    out = join(&out, &quoted(&word));
                    word.clear();
                    out = join(&out, &inside);
                }
                Tok::Space(_) | Tok::Par => word.push(' '),
                Tok::Char('~') => word.push('\u{a0}'),
                Tok::Char(c) => word.push(c),
                Tok::Open | Tok::Close => {}
                Tok::Cmd(name) => match crate::text::character(&name, self.reader) {
                    Some(c) => word += &c,
                    None if ["bf", "rm", "it", "em", "textrm", "textbf", "textit", "emph"]
                        .contains(&name.as_str()) => {}
                    None => return Err(name),
                },
                _ => {}
            }
        }
        self.reader.restore(rest);
        Ok(join(&out, &quoted(&word)))
    }

    fn atom(&mut self) -> Result<Option<Atom>, String> {
        self.within(Self::one_atom)
    }

    fn one_atom(&mut self) -> Result<Option<Atom>, String> {
        let Some(tok) = self.reader.next() else {
            return Ok(None);
        };
        Ok(match tok {
            Tok::Space(_) | Tok::Par | Tok::Comment(_) => None,
            Tok::Open => {
                let text = self.sequence(&|t| *t == Tok::Close)?;
                self.reader.next();
                let is_group = text.contains(' ');
                match text.as_str() {
                    // A decimal comma.
                    "," => atom("\",\""),
                    _ => Some(Atom { text, is_group }),
                }
            }
            Tok::Close | Tok::Dollar(_) => None,
            Tok::Char(c) if c.is_ascii_digit() => {
                let mut number = c.to_string();
                while let Some(Tok::Char(c)) = self.reader.peek().cloned() {
                    if !c.is_ascii_digit() && c != '.' {
                        break;
                    }
                    number.push(c);
                    self.reader.next();
                }
                let dots = number.len() - number.trim_end_matches('.').len();
                for _ in 0..dots {
                    number.pop();
                    self.reader.push(vec![Token {
                        tok: Tok::Char('.'),
                        line: self.reader.line,
                    }]);
                }
                atom(number)
            }
            Tok::Char('~') => atom("space"),
            Tok::Char('&') => atom("&"),
            Tok::Char(c @ ('_' | '^')) => {
                self.reader.push(vec![Token {
                    tok: Tok::Char(c),
                    line: self.reader.line,
                }]);
                atom("")
            }
            Tok::Char('\'') => atom("'"),
            Tok::Char(c @ ('/' | '#' | '"' | '@' | '`')) => atom(format!("\\{c}")),
            Tok::Char('*') => atom("*"),
            Tok::Char(c) => atom(c.to_string()),
            Tok::Param(_) => None,
            Tok::Verb(text) => atom(quoted(&text)),
            Tok::Raw(name, _) => return Err(format!("begin{{{name}}}")),
            Tok::Cmd(name) => return self.command(&name),
        })
    }

    fn delimiter(&mut self) -> Result<String, String> {
        self.reader.skip_spaces();
        while self.reader.expand() {}
        Ok(match self.reader.next() {
            Some(Tok::Char('.')) | None => String::new(),
            Some(Tok::Char(c @ ('(' | ')' | '[' | ']' | '/'))) => format!("\\{c}"),
            Some(Tok::Char('<')) => "chevron.l".into(),
            Some(Tok::Char('>')) => "chevron.r".into(),
            Some(Tok::Char(c)) => c.to_string(),
            Some(Tok::Cmd(name)) => match name.as_str() {
                "{" => "\\{".into(),
                "}" => "\\}".into(),
                "|" => "bar.v.double".into(),
                _ => find(SYMBOLS, &name).ok_or(name)?.to_owned(),
            },
            Some(_) => String::new(),
        })
    }

    fn command(&mut self, name: &str) -> Result<Option<Atom>, String> {
        if let Some(symbol) = find(SYMBOLS, name) {
            return Ok(atom(symbol));
        }
        if self.names.iter().any(|n| n == name) {
            return Ok(atom(if name.len() > 1 {
                name.to_owned()
            } else {
                format!("#{name}")
            }));
        }
        let function = |name: &str, inside: String| atom(format!("{name}({})", argument(&inside)));
        Ok(match name {
            "sqrt" => match self.reader.optional() {
                Some(index) => {
                    let index = convert(self.reader, index, self.names)?;
                    let inside = self.argument()?;
                    atom(format!("root({}, {})", argument(&index), argument(&inside)))
                }
                None => function("sqrt", self.argument()?),
            },
            "frac" | "dfrac" | "tfrac" | "cfrac" | "binom" | "dbinom" | "tbinom" => {
                let above = self.argument()?;
                let below = self.argument()?;
                let kind = if name.ends_with("frac") {
                    "frac"
                } else {
                    "binom"
                };
                let text = format!("{kind}({}, {})", argument(&above), argument(&below));
                atom(match name.chars().next() {
                    Some('d' | 'c') => format!("display({text})"),
                    Some('t') => format!("inline({text})"),
                    _ => text,
                })
            }
            "text" | "mbox" | "textrm" | "hbox" | "textnormal" | "textup" => atom(self.text()?),
            "textbf" => atom(format!("bold({})", self.text()?)),
            "textit" | "emph" => atom(format!("italic({})", self.text()?)),
            "mathrm" | "mathup" => {
                let inside = self.argument()?;
                let letters = inside.replace(' ', "");
                if letters.chars().count() > 1 && letters.chars().all(char::is_alphanumeric) {
                    atom(quoted(&letters))
                } else {
                    function("upright", inside)
                }
            }
            "mathbf" => atom(format!("upright(bold({}))", argument(&self.argument()?))),
            "operatorname" => {
                let limits = self.reader.take_char('*');
                let inside = self.argument()?.replace(' ', "");
                atom(format!(
                    "op({}{})",
                    quoted(&inside),
                    if limits { ", limits: #true" } else { "" }
                ))
            }
            "mathop" => function("limits", self.argument()?),
            "mathrel" | "mathbin" | "mathord" | "mathopen" | "mathclose" | "mathpunct"
            | "ensuremath" | "smash" | "mathstrut" => {
                let inside = self.argument()?;
                Some(Atom {
                    is_group: inside.contains(' '),
                    text: inside,
                })
            }
            "overbrace" | "underbrace" | "overbracket" | "underbracket" => {
                let inside = self.argument()?;
                let mark = if name.starts_with("over") { '^' } else { '_' };
                let note = if self.reader.take_char(mark) {
                    Some(self.argument()?)
                } else {
                    None
                };
                let note = note.map_or(String::new(), |note| format!(", {}", argument(&note)));
                atom(format!("{name}({}{note})", argument(&inside)))
            }
            "overset" | "stackrel" | "underset" => {
                let mark = if name == "underset" { '_' } else { '^' };
                let note = self.argument()?;
                let base = self.argument()?;
                atom(format!("limits({}){mark}({note})", argument(&base)))
            }
            "xrightarrow" | "xleftarrow" => {
                let below = self
                    .reader
                    .optional()
                    .map(|t| convert(self.reader, t, self.names))
                    .transpose()?;
                let above = self.argument()?;
                let arrow = if name == "xrightarrow" {
                    "arrow.r.long"
                } else {
                    "arrow.l.long"
                };
                let below = below.map_or(String::new(), |t| format!("_({t})"));
                atom(format!("limits(stretch({arrow})){below}^({above})"))
            }
            "left" => {
                let open = self.delimiter()?;
                let inside = self.sequence(&|t| matches!(t, Tok::Cmd(n) if n == "right"))?;
                self.reader.next();
                let close = self.delimiter()?;
                let is_pair = matches!(
                    (open.as_str(), close.as_str()),
                    ("\\(", "\\)") | ("\\[", "\\]") | ("\\{", "\\}")
                );
                atom(if is_pair {
                    format!("{}{inside}{}", &open[1..], &close[1..])
                } else {
                    format!("lr({})", join(&join(&open, &argument(&inside)), &close))
                })
            }
            "middle" => {
                let inside = self.delimiter()?;
                function("mid", inside)
            }
            "big" | "Big" | "bigg" | "Bigg" | "bigl" | "bigr" | "Bigl" | "Bigr" | "biggl"
            | "biggr" | "Biggl" | "Biggr" | "bigm" | "Bigm" => {
                let size = match name.trim_end_matches(['l', 'r', 'm']) {
                    "big" => "1.2em",
                    "Big" => "1.8em",
                    "bigg" => "2.4em",
                    _ => "3em",
                };
                let inside = self.delimiter()?;
                atom(format!("lr({inside}, size: #{size})"))
            }
            "not" => {
                let base = self.atom()?.unwrap_or_default().text;
                atom(match base.as_str() {
                    "=" => "eq.not".into(),
                    "<" => "lt.not".into(),
                    ">" => "gt.not".into(),
                    "in" | "subset" | "supset" | "subset.eq" | "supset.eq" | "equiv" | "exists"
                    | "parallel" | "divides" | "lt.eq" | "gt.eq" | "approx" => {
                        format!("{base}.not")
                    }
                    _ => format!("cancel({})", argument(&base)),
                })
            }
            "pmod" => atom(format!("quad (mod {})", self.argument()?)),
            "bmod" | "mod" => atom("mod"),
            "," | "thinspace" => atom("thin"),
            ":" | ">" | "medspace" => atom("med"),
            ";" | "thickspace" => atom("thick"),
            "!" | "negthinspace" => atom("#h(-1em/6)"),
            " " | "space" | "nobreakspace" => atom("space"),
            "hspace" | "hskip" | "mspace" => {
                self.reader.take_char('*');
                let length = self.reader.argument();
                match crate::length::parse(&crate::lex::source(&length)) {
                    Some(length) => atom(format!("#h({length})")),
                    None => return Err(name.to_owned()),
                }
            }
            "{" => atom("{"),
            "}" => atom("}"),
            "|" => atom("bar.v.double"),
            "%" | "&" | "$" | "#" | "_" => atom(format!("\\{name}")),
            "\\" | "newline" | "cr" => {
                self.reader.take_char('*');
                self.reader.optional();
                atom("\\")
            }
            "relax" | "limits" | "nolimits" | "nonumber" | "notag" | "/" | "-" | "allowbreak"
            | "nobreak" | "strut" | "null" | "protect" => None,
            "label" | "tag" | "vphantom" | "hphantom" | "color" | "renewcommand"
                if name != "renewcommand" =>
            {
                self.reader.argument();
                None
            }
            "textcolor" => {
                let color = self.reader.text_argument();
                let inside = self.argument()?;
                match crate::text::color(&color) {
                    Some(color) => atom(format!("#text(fill: {color}, ${inside}$)")),
                    None => return Err(name.to_owned()),
                }
            }
            "begin" => return self.environment(),
            "num" => atom(crate::text::number(&self.reader.text_argument())),
            "SI" | "qty" => {
                let number = crate::text::number(&self.reader.text_argument());
                let tokens = self.reader.argument();
                let unit = crate::text::unit(&crate::lex::source(&tokens))
                    .ok_or_else(|| name.to_owned())?;
                atom(format!("{number} thin {unit}"))
            }
            "si" | "unit" => {
                let tokens = self.reader.argument();
                atom(
                    crate::text::unit(&crate::lex::source(&tokens))
                        .ok_or_else(|| name.to_owned())?,
                )
            }
            _ => {
                if let Some(typst) = find(FUNCTIONS, name) {
                    let inside = self.argument()?;
                    return Ok(function(typst, inside));
                }
                match crate::text::character(name, self.reader) {
                    Some(text) => atom(quoted(&text)),
                    None => return Err(name.to_owned()),
                }
            }
        })
    }

    fn environment(&mut self) -> Result<Option<Atom>, String> {
        let name = self.reader.text_argument();
        let mut columns = String::new();
        if name == "array" {
            self.reader.optional();
            columns = self.reader.text_argument();
        } else if name.starts_with("alignat") || name == "alignedat" {
            self.reader.argument();
        } else if name.ends_with("aligned") || name.ends_with("matrix") || name.ends_with("matrix*")
        {
            self.reader.optional();
        }
        let body = self.reader.environment_body(&name);
        let rest = self.reader.swap(body);
        let result = self.rows();
        self.reader.restore(rest);
        let rows = result?;
        let matrix = |delimiter: &str| {
            let rows: Vec<_> = rows
                .iter()
                .map(|row| {
                    row.iter()
                        .map(|cell| argument(cell))
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .collect();
            format!("mat({delimiter}{})", rows.join("; "))
        };
        let lines = || {
            rows.iter()
                .map(|row| row.join(" & "))
                .collect::<Vec<_>>()
                .join(" \\\n")
        };
        Ok(atom(match name.trim_end_matches('*') {
            "matrix" | "smallmatrix" => matrix("delim: #none, "),
            "array" => {
                let has_line = columns.contains('|');
                let align = columns.chars().find(|c| "lcr".contains(*c)).unwrap_or('c');
                let align = match align {
                    'l' => "align: #left, ",
                    'r' => "align: #right, ",
                    _ => "",
                };
                if has_line {
                    return Err("begin{array}".into());
                }
                matrix(&format!("delim: #none, {align}"))
            }
            "pmatrix" => matrix(""),
            "bmatrix" => matrix("delim: \"[\", "),
            "Bmatrix" => matrix("delim: \"{\", "),
            "vmatrix" => matrix("delim: \"|\", "),
            "Vmatrix" => matrix("delim: \"||\", "),
            "cases" | "dcases" => {
                let rows: Vec<_> = rows
                    .iter()
                    .map(|row| {
                        row.iter()
                            .map(|c| argument(c))
                            .collect::<Vec<_>>()
                            .join(" & ")
                    })
                    .collect();
                format!("cases({})", rows.join(", "))
            }
            "aligned" | "align" | "split" | "gathered" | "gather" | "alignat" | "alignedat"
            | "multline" | "equation" | "displaymath" | "math" | "flalign" => lines(),
            "eqnarray" => rows
                .iter()
                .map(|row| match row.as_slice() {
                    [left, middle, right, ..] => format!("{left} &{middle} {right}"),
                    row => row.join(" & "),
                })
                .collect::<Vec<_>>()
                .join(" \\\n"),
            _ => return Err(format!("begin{{{name}}}")),
        }))
    }

    fn rows(&mut self) -> Result<Vec<Vec<String>>, String> {
        let mut rows = vec![vec![]];
        loop {
            if matches!(self.reader.peek_after_spaces(), Some(Tok::Cmd(n)) if n == "hline") {
                return Err("hline".into());
            }
            let is_break = |t: &Tok| {
                matches!(t, Tok::Char('&')) || matches!(t, Tok::Cmd(n) if n == "\\" || n == "cr")
            };
            let cell = self.sequence(&is_break)?;
            let cell = self.as_content(cell);
            rows.last_mut().unwrap().push(cell);
            match self.reader.next() {
                None => break,
                Some(Tok::Char('&')) => {}
                Some(_) => {
                    self.reader.take_char('*');
                    self.reader.optional();
                    rows.push(vec![]);
                }
            }
        }
        if rows
            .last()
            .is_some_and(|row| row.iter().all(String::is_empty))
        {
            rows.pop();
        }
        Ok(rows)
    }
}

fn quoted(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Puts two pieces side by side.
fn join(left: &str, right: &str) -> String {
    let no_space = left.is_empty()
        || right.is_empty()
        || left.ends_with('\'') && right.starts_with('(')
        || left.ends_with(['(', '[', '{']) && !left.ends_with('\\')
        || right.starts_with([')', ']', '}', ',', ';', '\''])
        || left.ends_with(|c: char| c.is_alphabetic()) && right.starts_with('(') && !is_name(left);
    if no_space {
        format!("{left}{right}")
    } else {
        format!("{left} {right}")
    }
}

/// Whether this ends with a name of several letters, that parentheses would call.
fn is_name(text: &str) -> bool {
    text.chars()
        .rev()
        .take_while(|c| c.is_alphanumeric() || *c == '.')
        .count()
        > 1
}

/// A formula as an argument of a function: its commas and lone parentheses are
/// escaped.
fn argument(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut open = vec![];
    let mut escaped = vec![];
    let mut in_text = false;
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '\\' => i += 1,
            '"' => in_text = !in_text,
            _ if in_text => {}
            c @ ('(' | '[' | '{') => open.push((i, c)),
            c @ (')' | ']' | '}') => match open.last() {
                Some((_, o)) if matches!((o, c), ('(', ')') | ('[', ']') | ('{', '}')) => {
                    open.pop();
                }
                _ => escaped.push(i),
            },
            ',' | ';' if open.is_empty() => escaped.push(i),
            _ => {}
        }
        i += 1;
    }
    escaped.extend(open.iter().map(|(i, _)| *i));
    let mut out = String::new();
    for (i, c) in chars.iter().enumerate() {
        if escaped.contains(&i) {
            out.push('\\');
        }
        out.push(*c);
    }
    if out.is_empty() { "\"\"".into() } else { out }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn math(source: &str) -> String {
        let mut reader = Reader::default();
        convert(&mut reader, crate::lex::tokens(source, 1, &[]), &[]).unwrap()
    }

    #[test]
    fn usual_formulas() {
        for (latex, typst) in [
            ("x^2+y_{ij}", "x^2 + y_(i j)"),
            ("\\frac{a+b}{2}", "frac(a + b, 2)"),
            ("\\sum_{i=1}^{n} i", "sum_(i = 1)^n i"),
            ("f(x)=\\sin(x)", "f(x) = sin (x)"),
            ("a/b", "a \\/ b"),
            ("\\sqrt[3]{x}", "root(3, x)"),
            ("\\mathbb{R}", "bb(R)"),
            ("\\left(\\frac12\\right)", "(frac(1, 2))"),
            ("\\left[0,1\\right[", "lr(\\[0\\, 1 \\[)"),
            ("1{,}5", "1 \",\" 5"),
            ("f'(x)", "f'(x)"),
            ("{ab}^2", "attach(a b, t: 2)"),
            (
                "\\begin{pmatrix}1&2\\\\3&4\\end{pmatrix}",
                "mat(1, 2; 3, 4)",
            ),
            ("\\text{si } x>0", "\"si \" x > 0"),
            ("{a \\over b}", "frac(a, b)"),
            ("\\not\\in", "in.not"),
            ("x^{n+1}_0", "x_0^(n + 1)"),
        ] {
            assert_eq!(math(latex), typst, "{latex}");
        }
    }

    #[test]
    fn an_unknown_command_is_named() {
        let mut reader = Reader::default();
        let result = convert(&mut reader, crate::lex::tokens("\\ce{H2O}", 1, &[]), &[]);
        assert_eq!(result, Err("ce".into()));
    }
}
