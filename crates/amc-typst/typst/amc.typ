// Multiple choice subjects for AMCv2.
//
// The questions, the groups and the answer sheet are values in the content of the
// exam. `exam` reads them all first, and draws lots for all the sheets as the LaTeX
// package of AMC does. Then it draws each sheet. The boxes write their places in
// metadata, labelled <amc>, that AMCv2 reads.

// ---------------------------------------------------------------------------
// Lengths

// A point of TeX.
#let _pt = 72 / 72.27 * 1pt
// Height of an x, for a font of 1pt.
#let _ex = 0.430554
// Distance between the lines for the three sizes of LaTeX documents.
#let _line-height = ("10": 12, "11": 13.6, "12": 14.5)

// ---------------------------------------------------------------------------
// Texts

// "question 1", "questions 1 and 2", "questions 1 to 3".
#let _references = (
  en: ("question", "questions", "and", "to"),
  fr: ("question", "questions", "et", "à"),
  de: ("Frage", "Fragen", "und", "bis"),
  es: ("pregunta", "preguntas", "y", "a"),
  ca: ("pregunta", "preguntes", "i", "a"),
  it: ("domanda", "domande", "e", "a"),
  nl: ("vraag", "vragen", "en", "tot"),
  no: ("oppgave", "oppgave", "og", "til"),
  pt: ("questão", "questões", "e", "a"),
  ja: ("問", "問", "、", "～"),
)

#let _texts = (
  en: (
    question: n => [*Question #n*], sheet-question: n => [*Question #n:*],
    solution: "Corrected", catalog: "Catalog", explanation: [_*Explanation:*_ ],
    none-correct: [None of these answers are correct.], name: [Name and surname:],
  ),
  fr: (
    question: n => [*Question #n*], sheet-question: n => [*Question #n :*],
    solution: "Correction", catalog: "Catalogue", explanation: [_*Explication :*_ ],
    none-correct: [Aucune de ces réponses n'est correcte.], name: [Nom et prénom :],
  ),
  de: (
    question: n => [*Frage #n*], sheet-question: n => [*Frage #n :*],
    solution: "Korrektur", catalog: "Katalog", explanation: [_*Erklärung :*_ ],
    none-correct: [Keine dieser Antworten ist korrekt.], name: [Vor- und Nachname:],
  ),
  es: (
    question: n => [*Pregunta #n*], sheet-question: n => [*Pregunta #n :*],
    solution: "Corrección", catalog: "Catálogo", explanation: [_*Explanation:*_ ],
    none-correct: [Ninguna de estas preguntas son correctas.], name: [Nombre y apellidos:],
  ),
  it: (
    question: n => [*Domanda #n*], sheet-question: n => [*Domanda #n:*],
    solution: "Correzione", catalog: "Catalogo", explanation: [_*Explanation:*_ ],
    none-correct: [Nessuna risposta è giusta.], name: [Nome e cognome:],
  ),
  ca: (
    question: n => [*Pregunta #n*], sheet-question: n => [*Pregunta #n :*],
    solution: "Correcció", catalog: "Catàleg", explanation: [_*Explicació :*_ ],
    none-correct: [Cap de les respostes és correcte.], name: [Nom i cognoms:],
  ),
  nl: (
    question: n => [*Vraag #n*], sheet-question: n => [*Vraag #n :*],
    solution: "Correctie", catalog: "Catalogus", explanation: [_*Explanation:*_ ],
    none-correct: [Geen van de antwoorden is juist.], name: [Achternaam en voornaam:],
  ),
  no: (
    question: n => [*Oppgave #n*], sheet-question: n => [*Oppgave #n :*],
    solution: "Rettet", catalog: "Katalog", explanation: [_*Explanation:*_ ],
    none-correct: [Ingen svar er riktige.], name: [Etternavn og fornavn:],
  ),
  pt: (
    question: n => [*Questão #n*], sheet-question: n => [*Questão #n:*],
    solution: "Corrigido", catalog: "Catálogo", explanation: [_*Justifique:*_ ],
    none-correct: [Nenhuma das respostas apresentadas está correta.], name: [Nome e apelido:],
  ),
  ja: (
    question: n => [*問#n*], sheet-question: n => [*問#n:*],
    solution: "模範解答", catalog: "問題カタログ", explanation: [_*解説:*_ ],
    none-correct: [該当なし。], name: [名前:],
  ),
)

// ---------------------------------------------------------------------------
// What the source writes

// Something that `exam` reads before it draws the sheets.
#let _item(..data) = [#metadata(data.named())<amc-item>]
#let _emit(..data) = [#metadata(data.named())<amc>]
#let _message(text) = _emit(kind: "message", text: text.replace("\u{2212}", "-"))

/// Answers. `label` replaces the letter of the box, `scoring` is that of this
/// answer.
#let good(body, scoring: none, label: none) = (good: true, body: body, scoring: scoring, label: label)
#let bad(body, scoring: none, label: none) = (good: false, body: body, scoring: scoring, label: label)

/// The answers of a question, where they must be in its text.
///
/// - layout: "list", "horizontal", or a function that receives the box and the text
/// - columns: number of columns, read from left to right, or from top to bottom if
///   `down` is true
/// - boxed: whether the answers are not cut between two pages, or two columns, and
///   are closer to each other
/// - last: answers that stay at the end, in their order
#let choices(
  ..answers, shuffle: true, layout: "list", columns: 1, down: false, last: (), boxed: auto,
) = _item(
  kind: "choices", answers: answers.pos(), last: last, shuffle: shuffle, layout: layout,
  columns: columns, down: down, boxed: boxed,
)

#let _one-line(name) = {
  assert("\n" not in name and "\r" not in name, message: "the name of a question must be on one line")
  name
}

/// A question. Its answers come after its text, unless the text has `choices`,
/// `open-answer` or `numeric-answer`.
///
/// - multiple: whether several answers may be correct
/// - symbol: mark of the multiple questions, `auto` for that of the exam
/// - survey: the question gives no point
/// - scoring: strategy of AMC, such as "b=2,m=-1"
/// - explanation: shown with the correct answers
#let question(
  name, ..answers, body,
  multiple: false, symbol: auto, survey: false, scoring: none, explanation: none,
  shuffle: true, layout: "list", columns: 1, down: false, last: (), numbered: true,
  complete: auto, scan: true, retick: false, annotate: true, boxed: auto,
) = _item(
  kind: "question", name: _one-line(name), multiple: multiple, symbol: symbol, survey: survey,
  scoring: scoring, numbered: numbered, explanation: explanation, complete: complete,
  scan: scan, retick: retick, annotate: annotate,
  body: body + if answers.pos().len() + last.len() > 0 {
    choices(
      ..answers, shuffle: shuffle, layout: layout, columns: columns, down: down, last: last, boxed: boxed,
    )
  },
)

// ---------------------------------------------------------------------------
// Layout, with the sizes of LaTeX

// LaTeX puts a high box right under the letters of the line above, and most lines
// have letters that go below them.
#let _box-raise = 0.07em

/// Space below a line of text.
#let line-depth = 0.36em

// Baselines of the boxes: from their bottom, or at their middle.
#let _raised(depth) = (at: bottom, shift: depth)
#let _centred = _raised(50% - 0.25em)

// Whether some content starts, or ends, with a box rather than a line of text.
#let _boxed-end(body, of) = {
  let within = child => _boxed-end(child, of)
  if body == none or type(body) != content { return false }
  let fields = body.fields()
  if body.func() == std.box { return true }
  if body.func() == metadata {
    let item = body.value
    return type(item) == dictionary and item.at("kind", default: none) == "zone" and within(item.body)
  }
  if "children" in fields {
    let children = body.children.filter(it => it not in ([ ], parbreak()) and it.func() != std.h)
    if children.len() == 0 { return false }
    return within(children.at(of))
  }
  within(fields.at("body", default: fields.at("child", default: none)))
}

/// A paragraph of a given width in a line. It is centred on this line, unless
/// `align` puts its top or its bottom there.
#let minipage(width, align: horizon, frame: false, body) = {
  let inset = if frame { 3 * _pt } else { 0pt }
  // LaTeX puts a high box closer to the line above it, and measures its text
  // without the space around its first and last lines.
  let raise = _box-raise
  let above = if _boxed-end(body, 0) { raise } else { -0.13em }
  let below = if _boxed-end(body, -1) { 0pt } else { -0.3em }
  std.box(
    width: width + 2 * inset,
    baseline: if align == top { 0pt } else if align == bottom { _raised(0.1em + inset) } else {
      _raised(50% + raise / 2 - 0.25em)
    },
    pad(top: -raise, block(
      width: 100%, stroke: if frame { 0.4 * _pt }, inset: inset,
      pad(top: above, bottom: below, {
        set par(first-line-indent: 0pt, justify: true)
        std.align(start, body)
      }),
    )),
  )
}

/// Text in a frame.
#let frame(width: auto, stroke: 0.4 * _pt, fill: none, inset: 3 * _pt, body) = std.box(
  width: width, stroke: stroke, fill: fill, inset: (x: inset, y: calc.max(0pt, inset - 2 * _pt)),
  { set par(first-line-indent: 0pt); if width == auto { body } else { std.align(center, body) } },
)

/// A line across the page, close to the letters above and below it.
#let separator = {
  v(-0.1em)
  std.line(length: 100%, stroke: 0.4pt)
  v(-0.1em)
}

/// Lines with a space above and below.
#let centered(to: center, space: 0.8em, body) = block(width: 100%, above: space, below: space, {
  set par(first-line-indent: 0pt, justify: false)
  set text(hyphenate: false)
  std.align(to, body)
})

// The indent of the paragraphs here, in a context.
#let _first-indent() = {
  let indent = par.first-line-indent
  if type(indent) == dictionary { indent.amount } else { indent }
}

/// A paragraph that starts at the margin.
#let no-indent = context {
  let indent = _first-indent()
  if indent != 0pt { std.h(-indent) }
}

/// The date of today, in the language of the exam.
#let today = context {
  let months = (
    fr: "janvier février mars avril mai juin juillet août septembre octobre novembre décembre",
    de: "Januar Februar März April Mai Juni Juli August September Oktober November Dezember",
    es: "enero febrero marzo abril mayo junio julio agosto septiembre octubre noviembre diciembre",
    it: "gennaio febbraio marzo aprile maggio giugno luglio agosto settembre ottobre novembre dicembre",
    pt: "janeiro fevereiro março abril maio junho julho agosto setembro outubro novembro dezembro",
  )
  let now = datetime.today()
  if text.lang not in months { return now.display("[month repr:long] [day padding:none], [year]") }
  let month = months.at(text.lang).split(" ").at(now.month() - 1)
  let of = if text.lang in ("es", "pt") { " de " } else if text.lang == "de" { ". " } else { " " }
  let year = if text.lang in ("es", "pt") { " de " } else { " " }
  let day = if now.day() == 1 and text.lang == "fr" { "1er" } else { str(now.day()) }
  day + of + month + year + str(now.year())
}

#let typewriter(body) = text(font: "DejaVu Sans Mono", size: 0.872em, body)

/// A table in a line, or alone.
///
/// - width: that of the table
/// - stretch: how much higher than the text the rows are
/// - skips: spaces below the rows
/// - flush: whether there is no space before the first column and after the last one
#let tabular(width: auto, stretch: 1, skips: (), flush: false, ..arguments) = {
  let more = 1.2em * (stretch - 1)
  let inset(_, y) = (x: 6 * _pt, top: 0.7 * more, bottom: 0.3 * more + skips.at(y, default: 0pt))
  std.box(width: width, baseline: _centred, pad(x: if flush { -6 * _pt } else { 0pt }, table(
    inset: inset, align: left, ..arguments.named(), ..arguments.pos(),
  )))
}

/// A picture on the line. `scale` is that of its own size.
#let picture(file, scale: 1, ..options) = {
  let shown = image(file, ..options)
  if scale == 1 { std.box(shown) } else {
    context std.box(image(file, ..options, width: measure(shown).width * scale))
  }
}

/// Something that must be written again. It is visible, so that nobody forgets it.
#let todo(source) = std.box(
  fill: rgb("#ffe0e0"), stroke: 0.5pt + red, inset: 3pt, text(fill: red, raw(source)),
)

/// A passage that LaTeX has drawn.
#let latex-figure(file, page, width, height, depth) = std.box(
  baseline: _raised(depth), image(file, page: page, width: width, height: height + depth),
)

/// Columns of the same height.
#let balanced(count, body, gutter: 10 * _pt) = _item(kind: "balanced", count: count, gutter: gutter, body: body)

/// A label for a question, and what shows its number or its page.
#let mark(name) = _item(kind: "mark", name: name)
#let mark-number(..names) = _item(kind: "mark-number", names: names.pos())
/// The same with the word "question", and "1 to 3" for several numbers in a row.
#let mark-title(..names) = _item(kind: "mark-title", names: names.pos())
#let mark-page(..names) = _item(kind: "mark-page", names: names.pos())

/// Goes to a new sheet of paper.
#let next-sheet-of-paper() = _item(kind: "next-paper")
/// Adds empty pages, so that each subject has at least `count` ones.
#let add-pages(count) = _item(kind: "add-pages", count: count)

/// The mark of the multiple questions.
#let multiple-symbol = _item(kind: "symbol")
/// "Name and surname:", in the language of the exam.
#let name-label = _item(kind: "name-label")

/// The place for a written answer, with the boxes for the teacher.
///
/// - lines: number of lines, `line-height` apart
/// - in-line: a single line, with the boxes at its end
/// - scan, retick, annotate: as in AMC
#let open-answer(..arguments) = _item(
  kind: "open", answers: arguments.pos(), options: arguments.named(),
)

/// A question with a written answer. The teacher ticks one of the `scores`.
#let open(name, scores: (0, 1), lines: 1, body, scoring: none, ..options) = question(
  name, scoring: scoring,
  body + open-answer(
    lines: lines,
    ..scores.map(score => {
      let answer = if score == calc.max(..scores) { good } else { bad }
      answer([], label: str(score), scoring: str(score))
    }),
    ..options,
  ),
)

/// Boxes for the digits of a number. See `numeric` for the options.
#let numeric-answer(target, ..options) = _item(kind: "numeric", target: target, options: options.named())

/// A question whose answer is a number, given as a number or a text.
///
/// Its options are those of AMC: digits, decimals, sign, exponent, base,
/// significant, strict, exact, approx, score-exact, score-approx, score-wrong…
#let numeric(name, target, body, scoring: none, explanation: none, ..options) = question(
  name, scoring: scoring, explanation: explanation, multiple: true, symbol: none,
  body + numeric-answer(target, ..options),
)

/// Answers whose boxes are only on the answer sheet, or in a line.
#let box-only(..answers, help: none, ordered: false) = _item(
  kind: "box-only", answers: answers.pos(), help: help, shuffle: not ordered,
)

/// Intervals from `from` to `to`, `step` wide. The one with `value` is correct.
#let intervals(value, from, to, step, format: (a, b) => [\[#a,#h(1em / 6)#b\[]) = {
  let answers = ()
  let a = from
  while a < to {
    // Without the rounding errors of the sums, such as 0.30000000000000004.
    let b = calc.round(a + step, digits: 12)
    answers.push((if a <= value and value < b { good } else { bad })(format(a, b)))
    a = b
  }
  answers
}

/// A question that is marked elsewhere, with its maximal score.
#let external-question(name, maximum) = _item(kind: "external", name: name, maximum: maximum)

// Numbers drawn at random for an element, always the same ones for a sheet. An
// element whose body is a function receives this one: `random(1)` is the first
// number, between 0 and 1, and `random(2, 5, 9)` the second one, an integer from 5
// to 9.
#let _generator(seed, copy, place) = {
  let start = calc.rem(seed, 65536) * 65536 + copy
  for code in place.codepoints().map(str.to-unicode) { start = calc.rem(start * 257 + code, 2147483647) }
  (index, ..bounds) => {
    let value = calc.rem(start + index * 7919, 2147483646) + 1
    for _ in range(3) { value = calc.rem(value * 48271, 2147483647) }
    let bounds = bounds.pos()
    if bounds.len() == 2 {
      let (from, to) = bounds
      from + calc.rem(value, to - from + 1)
    } else {
      value / 2147483647
    }
  }
}

/// Truncates or rounds a number to some decimals.
#let truncated(value, digits) = {
  let shown = calc.trunc(value * calc.pow(10, digits)) / calc.pow(10, digits)
  if digits == 0 { int(shown) } else { shown }
}
#let rounded(value, digits) = {
  let shown = calc.round(value, digits: digits)
  if digits == 0 { int(shown) } else { shown }
}

/// Adds an element to a group. Its body may be a function that receives random
/// numbers.
#let element(group, body) = _item(kind: "element", group: group, body: body)
/// A part that is printed once, before the sheets, whose questions are on the answer
/// sheet of each student.
#let common-subject(body) = _item(kind: "common", body: body)
/// A text that is printed once, at the start of the first sheet.
#let before-sheets(body) = _item(kind: "before", body: body)
/// A text that is printed once, after all the sheets, such as notes for the teacher.
#let after-sheets(body) = _item(kind: "after", body: body)
/// Shuffles a group.
#let shuffle-group(group, from: 1, to: none) = _item(kind: "shuffle", group: group, from: from, to: to)
/// Mode of a group, or of the next new ones: "fixed", "cyclic", "with-replacement",
/// "without-replacement".
#let group-mode(mode, group: none) = _item(kind: "mode", group: group, mode: mode)
/// Shows `count` elements of a group, from that after `from`.
#let insert-group(group, count: none, from: none) = _item(
  kind: "insert", group: group, count: count, from: from,
)
/// Adds elements of a group to another one.
#let copy-group(group, to, count: none, from: none) = _item(
  kind: "copy", group: group, to: to, count: count, from: from,
)
#let clear-group(group) = _item(kind: "clear", group: group)

/// Shows elements in a random order. The name is that of a group.
#let shuffled(name, ..elements, count: none) = {
  for body in elements.pos() { element(name, body) }
  shuffle-group(name)
  insert-group(name, count: count, from: 0)
}

/// Number of the next question.
#let number-from(number) = _item(kind: "number", number: number)
/// Seed of the next draws.
#let random-seed(seed) = _item(kind: "seed", seed: seed)

/// Titles that are also on the answer sheet.
#let exam-section(body, level: 1, numbered: false) = _item(
  kind: "section", body: body, level: level, numbered: numbered,
)

/// Starts the answer sheet, on a new page: `to: "odd"` for a new sheet of paper.
#let answer-sheet-start(to: "odd") = _item(kind: "sheet-start", to: to)

/// The boxes of all the questions, when the answer sheet is separate.
///
/// - only: kinds of questions, among "plain", "numeric", "open", "box" and "section"
/// - except: kinds of questions that are not there
#let answer-sheet(only: none, except: (), table: none, keep: false) = _item(
  kind: "sheet", only: only, except: except, table: table, keep: keep,
)

/// Boxes for the number of the student.
#let student-code(name, digits: 1, vertical: true, characters: "0123456789", top: false, multi: false) = _item(
  kind: "code", name: name, digits: digits, vertical: vertical, characters: characters, top: top,
  multi: multi,
)

/// Where the students write their names: this part of the scans is shown to the
/// teacher.
#let name-field(body, id: "id", baseline: (at: bottom, shift: 50% - 0.25em)) = _item(
  kind: "zone", name: "__zone:" + id + ":__n", body: body, baseline: baseline,
)
#let student-name(body) = name-field(body)
/// A line of dots to write on.
#let name-dots = box(width: 1fr, repeat(gap: 0.166em)[.])
#let name-line = box(width: 1fr, line(length: 100%, stroke: 0.4pt))

/// Who receives the current sheet, for a subject that has one for each student.
#let association(id, file: "") = _item(kind: "association", id: id, file: file)

/// Content that is only shown with the correct answers, or only without them.
#let solution-only(body) = _item(kind: "solution-only", body: body)
#let subject-only(body) = _item(kind: "subject-only", body: body)

/// A strategy out of the questions, for scores that are computed from several ones.
#let scoring-message(scoring) = _item(kind: "scoring", scoring: scoring)

/// Content that draws random numbers, as `randomized(random => [...])`.
#let randomized(body) = _item(kind: "randomized", body: body)

/// Content for the sheets whose numbers are from `from` to `to`.
#let only-sheets(from: 1, to: none, body) = _item(kind: "sheets", from: from, to: to, body: body)

/// Content for the sheets with an odd number, and for the others: the two sides of
/// a sheet of paper, or two rows of students.
#let by-parity(odd: none, even: none) = _item(kind: "parity", odd: odd, even: even)

// ---------------------------------------------------------------------------
// Draws, as in the LaTeX package

#let _next(register) = {
  let bit = calc.rem(register, 2)
  if register >= 2097152 { bit = 1 - bit }
  calc.quo(register, 2) + bit * 2097152
}

// A number below `limit`, and the next state.
#let _random(register, limit) = {
  let value = 0
  let i = 0
  while i < 20 {
    register = _next(register)
    value = 2 * value + 1 - calc.rem(register, 2)
    i += 1
  }
  (calc.rem(value, limit), register)
}

// Shuffles the values from `start` to `end`, excluded.
#let _shuffle(register, values, start: 0, end: none) = {
  let last = if end == none { values.len() } else { end } - 1
  while last > start {
    let (j, next) = _random(register, last - start + 1)
    register = next
    j += start
    let value = values.at(last)
    values.at(last) = values.at(j)
    values.at(j) = value
    last -= 1
  }
  (values, register)
}

// ---------------------------------------------------------------------------
// Reading of the exam

// All the items, in their order.
#let _walk(value) = {
  let kind = type(value)
  if kind == content {
    if value.func() == metadata {
      if value.at("label", default: none) == <amc-item> { (value.value,) } else { () }
    } else {
      value.fields().values().map(_walk).join(default: ())
    }
  } else if kind == array {
    value.map(_walk).join(default: ())
  } else {
    ()
  }
}

#let _new-group(mode) = (elements: (), position: 0, mode: mode)

// Chooses elements of a group. Returns them, the group and the state.
#let _take(conf, register, group, count, from) = {
  let total = group.elements.len()
  let size = if conf.full-groups or count == none or count < 0 { total } else { count }
  let current = group.position
  let shuffle(register, elements, ..range) = {
    if conf.shuffle-groups { _shuffle(register, elements, ..range) } else { (elements, register) }
  }
  if group.mode == "fixed" or group.mode == "with-replacement" {
    group.position = if from == none { 0 } else { from }
    if group.mode == "with-replacement" {
      (group.elements, register) = shuffle(register, group.elements)
    }
  } else {
    if from != none { group.position = from }
    if group.mode == "without-replacement" {
      if current == total { current = 0 }
      if current == 0 {
        (group.elements, register) = shuffle(register, group.elements)
      } else if current > total - size {
        (group.elements, register) = shuffle(register, group.elements, end: current)
        if current < total {
          (group.elements, register) = shuffle(register, group.elements, start: current)
        }
      }
    }
  }
  let taken = ()
  if total > 0 {
    // At least one, as in the LaTeX package.
    let left = calc.max(size, 1)
    while left > 0 {
      group.position += 1
      if group.position > total { group.position = 1 }
      taken.push(group.elements.at(group.position - 1))
      left -= 1
    }
  }
  (taken, group, register)
}

// Answers in the order where they are drawn, with their numbers.
#let _order(conf, state, question, item, first) = {
  let answers = item.answers.enumerate(start: first).map(((i, a)) => a + (index: i))
  let shuffle = item.shuffle and conf.shuffle
  let extra = item.at("last", default: ()).enumerate(start: first + answers.len()).map(((i, a)) => a + (index: i))
  let declared = answers + extra
  if shuffle {
    (answers, state.random) = _shuffle(state.random, answers)
    answers = answers.rev()
  }
  answers += extra
  let is-complete = if question.complete == auto { conf.complete-multiple } else { question.complete }
  if is-complete and question.multiple and item.kind == "choices" {
    let is-correct = not conf.postcorrect and not declared.any(a => a.good)
    let none-correct = (
      good: is-correct, body: emph(conf.texts.none-correct), scoring: none, label: none, index: 0,
    )
    answers.push(none-correct)
    declared.push(none-correct)
  }
  ((declared: declared, shown: answers), state)
}

// Draws lots for the items of a sheet. `state` has what stays from a sheet to the
// next one, `plan` what this sheet needs.
#let _plan(conf, state, plan, items, path) = {
  for item in items {
    let kind = item.kind
    if kind == "question" {
      let name = item.name
      assert(name not in plan.questions, message: "the question " + name + " is used twice on a sheet")
      if item.numbered { state.number += 1 }
      let blocks = ()
      let first = 1
      let category = "plain"
      for inner in _walk(item.body) {
        let block = none
        if inner.kind == "choices" {
          (block, state) = _order(conf, state, item, inner, first)
          first += inner.answers.len() + inner.last.len()
          plan.most = calc.max(plan.most, first - 1)
        } else if inner.kind in ("open", "numeric", "box-only") {
          block = inner
          category = if inner.kind == "box-only" { "box" } else { inner.kind }
          if not conf.separate and inner.kind != "numeric" {
            (block, state) = _order(conf, state, item, inner + (shuffle: inner.at("shuffle", default: false)), first)
          }
        }
        if inner.kind == "mark" { plan.marks.insert(inner.name, state.number) }
        if block != none { blocks.push(block) }
      }
      let entry = (number: state.number, blocks: blocks, category: category, item: item)
      plan.questions.insert(name, entry)
      plan.memory.push((kind: "question", name: name, category: category))
    } else if kind == "section" {
      plan.memory.push(item + (category: "section"))
    } else if kind == "element" {
      // The sources define the groups once, before the sheets.
      if state.first or item.group in plan.cleared {
        let group = state.groups.at(item.group, default: _new-group(state.mode))
        group.elements.push(item.body)
        state.groups.insert(item.group, group)
      }
    } else if kind == "mode" {
      if item.group == none { state.mode = item.mode } else {
        let group = state.groups.at(item.group, default: _new-group(state.mode))
        group.mode = item.mode
        state.groups.insert(item.group, group)
      }
    } else if kind == "clear" {
      let group = state.groups.at(item.group, default: _new-group(state.mode))
      state.groups.insert(item.group, _new-group(group.mode))
      plan.cleared.push(item.group)
    } else if kind == "shuffle" {
      let group = state.groups.at(item.group, default: _new-group(state.mode))
      if conf.shuffle-groups {
        (group.elements, state.random) = _shuffle(
          state.random, group.elements, start: item.from - 1, end: item.to,
        )
      }
      state.groups.insert(item.group, group)
    } else if kind in ("insert", "copy", "randomized") {
      let taken = ()
      if kind == "randomized" { taken.push(item.body) } else if item.count != 0 {
        let group = state.groups.at(item.group, default: none)
        assert(group != none, message: "the group " + item.group + " does not exist")
        (taken, group, state.random) = _take(conf, state.random, group, item.count, item.from)
        state.groups.insert(item.group, group)
      }
      if kind == "copy" {
        let target = state.groups.at(item.to, default: _new-group(state.mode))
        target.elements += taken
        state.groups.insert(item.to, target)
      } else {
        let key = path + "/" + str(plan.inserted.at(path, default: 0))
        taken = taken.enumerate().map(((i, body)) => {
          if type(body) == function { body(_generator(state.seed, plan.copy, key + "/" + str(i))) } else { body }
        })
        plan.inserted.insert(path, plan.inserted.at(path, default: 0) + 1)
        plan.inserts.insert(key, taken)
        (plan, state) = _plan(conf, state, plan, taken.map(_walk).join(default: ()), key)
      }
    } else if kind == "number" {
      state.number = item.number - 1
    } else if kind == "seed" {
      state.random = item.seed
    } else if kind == "sheet" {
      if conf.separate {
        for entry in plan.memory.filter(e => e.kind == "question") {
          let q = plan.questions.at(entry.name)
          let first = 1
          for (i, block) in q.blocks.enumerate() {
            if "kind" in block and block.kind in ("open", "box-only") {
              (block, state) = _order(conf, state, q.item, block + (shuffle: block.at("shuffle", default: false)), first)
              plan.questions.at(entry.name).blocks.at(i) = block
            }
          }
        }
      }
      plan.sheets.push(plan.memory)
    } else if kind == "code" and item.multi {
      plan.multi = item.name
    } else if kind == "mark" {
      // In the text of an element.
      plan.marks.insert(item.name, state.number)
    } else if kind == "sheets" {
      if item.from <= plan.copy and (item.to == none or plan.copy <= item.to) {
        (plan, state) = _plan(conf, state, plan, _walk(item.body), path)
      }
    } else if kind == "before" {
      if plan.copy == conf.first-copy { (plan, state) = _plan(conf, state, plan, _walk(item.body), path) }
    } else if kind == "parity" {
      let body = if calc.odd(plan.copy) { item.odd } else { item.even }
      (plan, state) = _plan(conf, state, plan, _walk(body), path)
    } else if kind in ("solution-only", "subject-only") {
      if conf.shows-solution == (kind == "solution-only") {
        (plan, state) = _plan(conf, state, plan, _walk(item.body), path)
      }
    } else if kind in ("zone", "balanced") {
      (plan, state) = _plan(conf, state, plan, _walk(item.body), path)
    }
  }
  (plan, state)
}

// ---------------------------------------------------------------------------
// Boxes

#let _tight(body) = text(top-edge: "bounds", bottom-edge: "bounds", body)

// A box, alone. `place-data` says what it is for.
#let _draw-box(style, letter, is-filled, place-data) = {
  let (width, height, rule) = style
  let paint = if is-filled { black } else { style.color }
  let fill = if is-filled and not style.cross { paint } else { white }
  box(width: width + 2 * rule, height: height + 2 * rule, {
    if place-data != none {
      place(top + left, dx: rule, dy: rule, _emit(
        kind: "box", width: width.pt(), height: height.pt(), shape: style.shape, ..place-data,
      ))
    }
    let frame = (width: width + rule, height: height + rule, stroke: rule + paint, fill: fill)
    place(top + left, dx: rule / 2, dy: rule / 2, if style.shape == "oval" {
      rect(radius: calc.min(width, height) / 2, ..frame)
    } else if style.shape != "none" {
      rect(..frame)
    })
    if letter not in (none, "", []) {
      place(center + horizon, text(fill: if is-filled and not style.cross { fill } else { paint }, _tight(letter)))
    }
    if is-filled and style.cross {
      place(center + horizon, _tight(style.cross-character))
    }
  })
}

// A box in a line of text. It only makes the line higher if it must.
#let _inline-box(conf, style, letter, is-filled, place-data) = {
  let body = _draw-box(style, letter, is-filled, place-data)
  let total = style.height + 2 * style.rule
  let above = total - style.down
  if above <= conf.above + 2 * _pt {
    box(width: style.width + 2 * style.rule, height: 0pt, place(top + left, dy: -above, body))
  } else {
    box(baseline: _raised(style.down), body)
  }
}

#let _letter(conf, position) = if conf.letters == none { "" } else { numbering(conf.letters, position) }

// The box of an answer on a page of the subject or of the answer sheet.
#let _answer-box(cx, name, answer, position, in-sheet: false, outside: false, style: (:)) = {
  let conf = cx.conf
  let letter = if answer.label == none { _letter(conf, position) } else { answer.label }
  let style = conf.box-style + style
  let filled = conf.shows-solution and answer.good
  let role = if conf.separate and not in-sheet { "casequestion" } else { "case" }
  let is-inside = if conf.separate { not (in-sheet and conf.outside-box) } else { conf.inside-box }
  let shows-outside = outside and not is-inside or conf.separate and in-sheet and conf.outside-box
  // Without a separate sheet, the letters are not used if they are not shown.
  let char = if conf.separate or conf.inside-box or outside { letter } else { "" }
  if type(char) == content { char = char.at("text", default: "") }
  let place-data = (name: role, question: name, answer: answer.index, char: char)
  let shown(format) = if format == auto { letter } else { format(letter) }
  _inline-box(conf, style, if is-inside { shown(conf.letter-format) }, filled, place-data)
  if shows-outside [#sym.wj#h(conf.box-style.outside-space)#shown(conf.outside-format)]
}

// ---------------------------------------------------------------------------
// Answers

// Lines with boxes, without the space that is above and below usual lines.
#let _fit(conf, style, body) = pad(
  top: style.height + 2 * style.rule - style.down - conf.above, bottom: style.down - conf.below, body,
)

#let _answer-messages(block) = for answer in block.declared {
  _message("REP=" + str(answer.index) + ":" + if answer.good { "B" } else { "M" })
  if answer.scoring != none { _message("B=" + answer.scoring) }
}

// Puts pieces in columns whose highest one is as low as it can be.
#let _balance(pieces, heights, count, gap: 0pt) = {
  let fill-columns(limit) = {
    let columns = ((),)
    let used = 0pt
    for (piece, height) in pieces.zip(heights) {
      let next = if columns.last() == () { height } else { used + gap + height }
      if columns.last() != () and next > limit + 0.01pt {
        columns.push(())
        next = height
      }
      columns.last().push(piece)
      used = next
    }
    columns
  }
  let low = calc.max(0pt, ..heights)
  let high = heights.sum(default: 0pt) + gap * pieces.len()
  for _ in range(20) {
    let middle = (low + high) / 2
    if fill-columns(middle).len() <= count { high = middle } else { low = middle }
  }
  (fill-columns(high), high)
}

// Answers one below the other, in columns or in a line.
#let _list-choices(conf, boxes, item) = {
  let space = conf.spacing
  let style = conf.box-style
  let is-boxed = if item.boxed == auto { conf.boxed-answers } else { item.boxed }
  // Where the text is small, the boxes decide of the height of the lines.
  let line = 1.2 * text.size
  let height = style.height + 2 * style.rule
  let more = if height > line { height + 1 * _pt - line } else { 0pt }
  let entry((square, body)) = block(width: 100%, breakable: not is-boxed, inset: (left: conf.indent, y: more / 2), {
    box(width: 0pt, place(top + left, dx: -conf.label-space - style.width - 2 * style.rule, square))
    sym.wj
    body
  })
  // The French lists do not change these ones.
  let list-space = if item.layout == "horizontal" { conf.size } else if is-boxed { 0pt } else { conf.list-space }
  let is-balanced = item.columns > 1 and item.down
  v(if is-balanced { 1.1 * conf.size } else { list-space }, weak: list-space > 0pt)
  let gap = if is-boxed { space.boxed-answer } else { conf.item-space + space.answer }
  if item.layout == "horizontal" {
    align(center, par(justify: false, boxes.map(((square, body)) => std.box[#square#h(space.after-box)#body]).join(h(space.between-answers, weak: true))))
  } else if item.columns == 1 {
    grid(columns: 100%, row-gutter: gap, ..boxes.map(entry))
  } else {
    let shared = (columns: (1fr,) * item.columns, column-gutter: space.columns)
    if item.down {
      std.layout(size => {
        let width = (size.width - space.columns * (item.columns - 1)) / item.columns
        let heights = boxes.map(b => measure(block(width: width, entry(b))).height)
        let (columns, _) = _balance(boxes, heights, item.columns, gap: gap)
        grid(..shared, ..columns.map(boxes => grid(columns: 100%, row-gutter: gap, ..boxes.map(entry))))
      })
    } else {
      grid(..shared, row-gutter: gap, ..boxes.map(entry))
    }
  }
  if not conf.box {
    v(if item.layout == "horizontal" { 0.8 * conf.size } else { list-space })
  } else if item.layout == "horizontal" { v(0.16 * conf.size) }
}

#let _draw-choices(cx, name, drawn, item) = {
  let conf = cx.conf
  let boxes = drawn.shown.enumerate(start: 1).map(((i, answer)) => (
    _answer-box(cx, name, answer, i), answer.body,
  ))
  _answer-messages(drawn)
  let layout = if item.layout == "custom" { conf.answer-format } else { item.layout }
  if type(layout) == function {
    boxes.map(((square, body)) => layout(square, body)).join()
  } else {
    context _list-choices(conf, boxes, item)
  }
}

#let _open-options = (
  lines: 1, in-line: false, line-height: 1cm, dots: true, scan: true, retick: true, annotate: false,
  width: 95%, content: none, reserved: none, label: none, solution: none, before: none,
  space: 0.5em, background: luma(75%), foreground: none, margin: 3 * _pt,
  frame: white, frame-width: 1 * _pt, border: black, border-width: 1 * _pt,
)

#let _draw-open(cx, name, drawn, item, in-sheet: false) = {
  let conf = cx.conf
  let options = _open-options + conf.open + item.options
  _answer-messages(drawn)
  let flag(command) = if cx.positions {
    _emit(kind: "position", command: command, arguments: ((copy: cx.copy, question: name),))
  }
  if not options.scan { flag("dontscan") }
  if options.retick { flag("retick") }
  if not options.annotate { flag("dontannotate") }
  let style = if options.foreground == none { (:) } else { (color: options.foreground) }
  let is-outside = not conf.separate and not conf.inside-box
  let has-text = is-outside or conf.separate and options.label != none or options.reserved != none
  // Without a text, the line has the height of the boxes.
  let cx = if has-text { cx } else { cx + (conf: conf + (above: -conf.above)) }
  let boxes = drawn.shown.enumerate(start: 1).map(((i, answer)) => {
    let square = _answer-box(cx, name, answer, i, in-sheet: in-sheet, style: style)
    square
    // The letter is in the box, or the text of the answer after it.
    if is-outside {
      let text = if answer.body in ([], none) { answer.label } else { answer.body }
      if text != none { [#sym.wj#h(0.1em)#text] }
    }
  })
  let is-line = options.in-line
  let frame = box(
    fill: options.background, stroke: options.frame-width + options.frame,
    inset: options.margin, baseline: _raised(conf.box-style.down + options.margin),
    (if has-text { _fit.with(conf, conf.box-style) } else { body => body })({
      if conf.separate and options.label != none {
        (if options.label == auto { name } else { options.label }) + h(options.space)
      }
      boxes.join(h(options.space))
      if options.reserved != none { h(options.space) + options.reserved }
    }),
  )
  let solution = if conf.shows-solution and options.solution != none { options.solution }
  if is-line {
    if solution != none { solution }
    if options.before != none { options.before + h(1fr) } else { name-dots }
    frame
  } else {
    [#h(1fr)#frame]
    let content = if options.content != none { options.content } else {
      // The frame is around the letters.
      pad(top: -0.73 * conf.size, bottom: -0.34 * conf.size, for i in range(options.lines) {
        v(options.line-height)
        block(inset: (x: 0.5em), width: 100%, {
          if i == 0 and solution != none { box(width: 0pt, box(width: 100cm, solution)) }
          if options.dots { name-dots } else { sym.zws }
        })
      })
    }
    v(0.33 * conf.size)
    align(right, block(width: options.width + 6 * _pt + options.border-width + 0.333 * conf.size, stroke: options.border-width + options.border, inset: 3 * _pt, content))
    v(conf.spacing.after-open + 0.3 * conf.size)
  }
}

// ---------------------------------------------------------------------------
// Numbers

#let _numeric-options = (
  digits: 3, decimals: 0, base: 10, exponent: 0, sign: true, plus-sign: true, exponent-sign: true,
  significant: false, strict: false, compute-score: true, ignore-blank: false, no-zero: false,
  exact: 0, approx: 0, score-exact: 2, score-approx: 1, score-wrong: 0, keep-as: none,
  also-correct: none, vertical: false, exponent-vertical: false, reverse: false, digit-columns: 1,
  head: false, head-texts: (), head-unit: 0,
  sign-text: none, point: text(baseline: -0.43em)[*.*], exponent-text: [$times 10$^],
  hspace: 0.5em, vspace: 0.43em, border: luma(75%), border-width: 1mm, background: white,
  array-border: luma(80%), array-width: 0.5mm, goto: none,
)

// The number as `digits` × 10^`exponent`, with its sign. It is read as a text, as a
// binary fraction is not exact.
#let _parts(value) = {
  let text = if type(value) == str { value } else { str(value) }
  text = text.replace("−", "-").replace(" ", "").replace(",", ".").replace("E", "e")
  let sign = if text.starts-with("-") { -1 } else { 1 }
  text = text.trim(regex("[-+]"), at: start, repeat: false)
  let (number, exponent) = if "e" in text { text.split("e") } else { (text, "0") }
  exponent = int(exponent.trim("+", at: start))
  let (whole, fraction) = if "." in number { number.split(".") } else { (number, "") }
  assert(
    (whole + fraction).match(regex("^[0-9]+$")) != none, message: "this is not a number: " + repr(value),
  )
  let digits = (whole + fraction).trim("0", at: start)
  exponent -= fraction.len()
  while digits.ends-with("0") {
    digits = digits.slice(0, -1)
    exponent += 1
  }
  if digits == "" { (sign: 0, digits: "", exponent: 0) } else { (sign: sign, digits: digits, exponent: exponent) }
}

// The digits, with a point moved by `shift` places, rounded as in LaTeX: to the
// even number when both are as close.
#let _rounded(parts, shift) = {
  let cut = -(parts.exponent + shift)
  if parts.digits == "" { 0 } else if cut <= 0 {
    int(parts.digits + "0" * -cut)
  } else {
    let digits = "0" * calc.max(0, cut + 1 - parts.digits.len()) + parts.digits
    let kept = int(digits.slice(0, digits.len() - cut))
    let rest = digits.slice(digits.len() - cut)
    let is-half = rest.trim("0", at: end) == "5"
    if is-half { kept + calc.rem(kept, 2) } else if int(rest.first()) >= 5 { kept + 1 } else { kept }
  }
}

#let _digits(value, count, base) = {
  let digits = ()
  for _ in range(count) {
    digits.insert(0, calc.rem(value, base))
    value = calc.quo(value, base)
  }
  assert(value == 0, message: "a number has too many digits for its boxes")
  digits
}

// Value written in the boxes, for a target.
#let _target(target, options) = {
  let (digits, decimals, base, exponent) = options
  if target == none {
    return (value: 0, sign: 0, digits: (none,) * digits, exponent: 0, exponent-sign: 0, exponent-digits: (none,) * exponent)
  }
  let parts = _parts(target)
  let size = parts.digits.len() + parts.exponent - 1
  let power = 0
  let value = if options.significant {
    let value = _rounded(parts, digits - 1 - size)
    if value >= calc.pow(10, digits) { calc.quo(value, 10) } else { value }
  } else if exponent > 0 {
    let before = calc.max(digits - decimals - 1, 0)
    power = if parts.sign == 0 { 0 } else { size - before }
    let value = _rounded(parts, decimals - power)
    if value >= calc.pow(10, digits) {
      power += 1
      _rounded(parts, decimals - power)
    } else { value }
  } else if base == 10 {
    _rounded(parts, decimals)
  } else {
    calc.round(calc.abs(float(target)) * calc.pow(base, decimals))
  }
  (
    value: value * parts.sign,
    sign: if value == 0 { 0 } else { parts.sign },
    digits: _digits(int(value), digits, base),
    exponent: power,
    exponent-sign: if power < 0 { -1 } else if power > 0 { 1 } else { 0 },
    exponent-digits: _digits(calc.abs(power), exponent, base),
  )
}

// The formula that computes a number from its digits.
#let _integer-scoring(options, name, count, decimals, signed) = {
  let messages = ()
  let formula = ""
  let base = str(options.base)
  let blank = if options.ignore-blank { "" } else { "0" }
  for i in range(count, 0, step: -1) {
    let digit = name + numbering("A", i)
    messages.push(if options.strict { "requires." + digit + "=1" } else { "default." + digit + "=" + blank })
    if i != count {
      if options.ignore-blank {
        formula += " . " + if i == decimals { "\".\" . " }
      } else {
        formula = "(" + formula + ")*" + base + "+"
      }
    }
    formula += digit
  }
  if options.ignore-blank {
    formula = "(0+(" + formula + "))"
    if options.decimals > 0 { formula += "*(" + base + "**" + str(decimals) + ")" }
  } else {
    formula = "(" + formula + ")"
  }
  if signed {
    messages.push((if options.strict { "requires" } else { "default" }) + ".sign" + name + "=1")
    formula += "*(sign" + name + ")"
  }
  (messages, formula)
}

#let _numeric-scoring(options, target, goal) = {
  let (exact, approx, base, decimals, exponent) = options
  // As LaTeX writes it: 1.234000000000000e1.
  let number = if target == none { "()" } else {
    let parts = _parts(target)
    if parts.sign == 0 { "0.000000000000000e0" } else {
      let digits = str(_rounded(parts, 16 - parts.digits.len() - parts.exponent))
      let power = parts.digits.len() + parts.exponent - 1
      if digits.len() > 16 { power += 1 }
      let sign = if parts.sign < 0 { "-" } else { "" }
      sign + digits.first() + "." + digits.slice(1, 16) + "e" + str(power).replace("−", "-")
    }
  }
  let score(value) = str(value)
  let lines = (
    "numval=" + number + ",numex=" + str(exact) + ",numapp=" + str(approx)
      + ",numsex=" + score(options.score-exact) + ",numsapp=" + score(options.score-approx),
  )
  if options.compute-score {
    let otherwise = if approx == 0 { score(options.score-wrong) } else {
      "(Vdifference<=" + str(approx) + "?" + score(options.score-approx) + ":" + score(options.score-wrong) + ")"
    }
    lines.push("haut=,mz=,d=undef,p=undef,formula=(Vdifference<=" + str(exact) + "?" + score(options.score-exact) + ":" + otherwise + ")")
  }
  let (messages, compute) = _integer-scoring(options, "digit", options.digits, decimals, options.sign)
  lines += messages
  let base = str(base)
  if exponent > 0 {
    let (messages, compute) = _integer-scoring(options, "expo", exponent, 0, options.exponent-sign)
    lines += messages
    lines.push("set.intE=" + compute)
  }
  let text(number) = str(number).replace("−", "-")
  lines.push("set.intV=" + text(int(goal.value)) + ",set.intXX=" + compute)
  if exponent > 0 {
    lines.push("set.intX=intXX*" + base + "**(intE-(" + text(goal.exponent) + "))")
    lines.push("set.valueX=intXX*" + base + "**(intE-" + str(decimals) + ")")
  } else {
    lines.push("set.intX=intXX")
    lines.push("set.valueX=intXX*" + base + "**(-" + str(decimals) + ")")
  }
  if options.keep-as != none { lines.push("setglobal." + options.keep-as + "=valueX") }
  let difference = "abs((intV)-(intX))"
  let other = if options.also-correct != none {
    let list = options.also-correct
    if type(list) == array { list = "[" + list.map(v => "\"" + str(v) + "\"").join(",") + "]" }
    "amcvdifference(" + list + ",valueX," + str(decimals) + "," + str(exponent) + ")"
  }
  lines.push(if target == none {
    if options.significant or other == none { "set.Vdifference=0" } else { "\"set.Vdifference=" + other + "\"" }
  } else if options.significant {
    "set.Vdifference=\"min(" + difference + ",abs(" + base + "*(intV)-(intX)),abs((intV)-" + base + "*(intX)))\""
  } else if other == none {
    "set.Vdifference=" + difference
  } else {
    "\"set.Vdifference=min(" + other + "," + difference + ")\""
  })
  lines
}

// All the boxes of a number, with the strategy of each one.
#let _draw-numeric(cx, name, item, sheet-indent: none) = {
  let in-sheet = sheet-indent != none
  let conf = cx.conf
  let options = _numeric-options + conf.numeric + item.options
  let goal = _target(item.target, options)
  for line in _numeric-scoring(options, item.target, goal) { _message("B=" + line) }
  let style = conf.box-style
  // The boxes have numbers in the order where they are drawn.
  let count = 0
  let boxes = ()
  let char-box(char, shown, is-good, variable) = (
    char: char, shown: shown, good: is-good, variable: variable,
  )
  let signs(sign, name) = {
    let chosen = if sign == 0 and options.strict { 1 } else { sign }
    if options.plus-sign { (char-box("$+$", $+$, chosen == 1, "sign" + name + "=1"),) }
    (char-box("$-$", $-$, chosen == -1, "sign" + name + "=-1"),)
  }
  let values = range(if options.no-zero { 1 } else { 0 }, options.base)
  let digit-boxes(value, variable) = {
    let columns = options.digit-columns
    // Columns are read from top to bottom, but the boxes have numbers by row.
    let rows = calc.ceil(values.len() / columns)
    let order = if columns == 1 {
      if options.vertical and options.reverse { values.rev() } else { values }
    } else {
      range(rows).map(r => range(columns).map(c => values.at(r + c * rows, default: none))).flatten()
    }
    order.map(digit => {
      if digit == none { return none }
      let char = if digit < 10 { str(digit) } else { numbering("A", digit - 9) }
      char-box(char, char, value == digit, variable + "=" + str(digit))
    })
  }
  // Each part is a sign and digits, with the numbers of their boxes.
  let number-part(part, count) = {
    let (is-signed, sign, digits, variable, decimals) = part
    let groups = ()
    if is-signed { groups.push(signs(sign, variable)) }
    for (i, digit) in digits.enumerate() {
      groups.push(digit-boxes(digit, variable + numbering("A", digits.len() - i)))
    }
    let index = count
    let drawn = ()
    for group in groups {
      let squares = ()
      for square in group {
        // The last places of an array may be empty.
        if square != none {
          index += 1
          square.index = index
        }
        squares.push(square)
      }
      drawn.push(squares)
    }
    (drawn, index)
  }
  let parts = ((options.sign, goal.sign, goal.digits, "digit", options.decimals),)
  if options.exponent > 0 {
    parts.push((options.exponent-sign, goal.exponent-sign, goal.exponent-digits, "expo", 0))
  }
  let role = if conf.separate and not in-sheet { "casequestion" } else { "case" }
  let shows-outside = if conf.separate { conf.outside-box } else { not conf.inside-box }
  let square(cell) = if cell != none {
    _inline-box(conf, style, if not shows-outside { cell.shown }, conf.shows-solution and cell.good, (
      name: role, question: name, answer: cell.index, char: cell.char,
    ))
    // The line is as high as a line of text.
    if shows-outside [#sym.wj#h(0.1em)#cell.shown] else { sym.zws }
  }
  // It is never cut, even if it goes into the margin.
  let line(cells) = context {
    let line = cells.map(square).join(h(options.hspace))
    block(width: measure(line).width, line)
  }
  let column(cells) = grid(columns: 1, row-gutter: options.vspace, ..cells.map(square))
  let framed(body) = box(
    stroke: options.array-width + options.array-border,
    inset: (x: 1 * _pt + options.array-width / 2 - 0.2 * conf.size, y: 1 * _pt + options.array-width / 2),
    fill: options.background, _fit(conf, style, body),
  )
  let table-of(cells) = {
    let columns = options.digit-columns
    framed(grid(
      columns: columns, inset: (x: 4 * _pt, y: 0.055 * conf.size), stroke: (x, y) => if x > 0 { (left: 0.4 * _pt + options.array-border) },
      ..cells.map(square),
    ))
  }
  let draw(part, groups) = {
    let (is-signed, sign, digits, variable, decimals) = part
    let sign-cells = none
    if is-signed {
      sign-cells = {
        if options.sign-text != none { options.sign-text + v(options.vspace) }
        column(groups.remove(0))
      }
      if options.digit-columns > 1 { sign-cells = framed(sign-cells) }
    }
    let columns = options.digit-columns
    let cells = ()
    for (i, group) in groups.enumerate() {
      let left = groups.len() - i
      let content = if columns > 1 { table-of(group) } else if options.vertical { column(group) } else { line(group) }
      if options.vertical and options.head {
        let title = if options.head-texts.len() > 0 {
          let unit = if options.head-unit == 0 { options.decimals + 1 } else { options.head-unit }
          emph(options.head-texts.rev().at(calc.max(left - 1 - options.decimals + unit, 1) - 1, default: []))
        } else { emph("b" + str(left - 1)) }
        content = align(center, title) + v(options.vspace) + content
      }
      if left == decimals and decimals > 0 { cells.push((point: true, body: options.point)) }
      cells.push((point: false, body: content))
    }
    let digits = if options.vertical {
      let row = ()
      for (i, cell) in cells.enumerate() {
        if i > 0 { row.push(h(options.hspace)) }
        row.push(cell.body)
      }
      grid(columns: row.len(), align: bottom, ..row)
    } else {
      let rows = ()
      for (i, cell) in cells.enumerate() {
        rows.push(cell.body)
        if i + 1 < cells.len() { rows.push(v(if cell.point { 0pt } else { options.vspace })) }
      }
      grid(columns: 1, ..rows)
    }
    if sign-cells == none { digits } else {
      grid(
        columns: 3, align: bottom, sign-cells,
        if columns == 1 { h(options.hspace) } else { h(options.hspace) },
        if columns == 1 { grid.cell(stroke: (left: 0.4 * _pt), inset: (left: options.hspace), digits) } else { digits },
      )
    }
  }
  let count = 0
  let drawn = ()
  for part in parts {
    let (groups, last) = number-part(part, count)
    count = last
    for cell in groups.flatten().filter(c => c != none) {
      _message("REP=" + str(cell.index) + ":" + if cell.good { "B" } else { "M" })
      _message("B=set." + cell.variable)
    }
    drawn.push(draw(part, groups))
  }
  let content = if drawn.len() == 1 { drawn.first() } else if options.exponent-vertical {
    grid(columns: 1, row-gutter: options.vspace, drawn.first(), options.exponent-text, drawn.last())
  } else {
    grid(columns: 3, align: bottom, drawn.first(), h(options.hspace) + options.exponent-text + h(options.hspace), drawn.last())
  }
  v(1.5 * _ex * conf.size + 0.09 * conf.size, weak: in-sheet)
  context {
    let is-centered = align.alignment.x == center
    pad(left: if sheet-indent != none { sheet-indent } else if conf.box or is-centered { 0pt } else { conf.paragraph-indent }, block(
      stroke: options.border-width + options.border, fill: options.background,
      inset: 3 * _pt + options.border-width / 2,
      align(left, block(width: measure(content).width, _fit(conf, style, content))),
    ))
  }
  // LaTeX measures what follows from the frame, not from a line of text.
  v(if conf.separate { 0.36em } else {
    conf.spacing.after-numeric + if conf.box { 0.28 * conf.size } else { 0.08 * conf.size }
  })
}

// ---------------------------------------------------------------------------
// Questions

#let _draw-question(cx, item) = {
  let conf = cx.conf
  let name = item.name
  let plan = cx.plan.questions.at(name, default: none)
  assert(plan != none, message: "the question " + name + " was not found before the sheets were drawn: is it in a `context`?")
  _emit(kind: "message", question: name)
  if item.multiple { _message("MULT") }
  if item.survey { _message("INDIC") }
  if item.scoring != none { _message("B=" + item.scoring) }
  if cx.positions and item.numbered {
    _emit(kind: "position", command: "questionnum", arguments: (str(cx.copy), (question: name), str(plan.number)))
  }
  let symbol = if item.multiple {
    if item.symbol == auto { conf.symbol } else { item.symbol }
  }
  if cx.positions {
    let place = ((copy: cx.copy, question: name),)
    if not item.scan { _emit(kind: "position", command: "dontscan", arguments: place) }
    if item.retick { _emit(kind: "position", command: "retick", arguments: place) }
    if not item.annotate { _emit(kind: "position", command: "dontannotate", arguments: place) }
  }
  let draw(item, position) = {
    let drawn = plan.blocks.at(position)
    if item.kind == "choices" {
      _draw-choices(cx, name, drawn, item)
    } else if conf.separate {
      // Its boxes are on the answer sheet.
      _message("QPART")
      conf.notes.at(if item.kind == "box-only" { "box" } else { item.kind }, default: none)
      if not conf.box { v(1.5 * _ex * conf.size) }
    } else if item.kind == "open" {
      _draw-open(cx, name, drawn, item)
    } else if item.kind == "numeric" {
      _draw-numeric(cx, name, item)
    } else {
      _answer-messages(drawn)
      for (i, answer) in drawn.shown.enumerate(start: 1) {
        h(0.3em) + [ ]
        _answer-box(cx, name, answer, i)
        if not conf.inside-box [#sym.wj#h(0.1em)#answer.body]
      }
    }
  }
  let kinds = ("choices", "open", "numeric", "box-only")
  let position = counter("amc-block-" + str(cx.copy) + "-" + name)
  show <amc-item>: it => if it.value.kind not in kinds {
    (cx.draw)(cx, it.value, "")
  } else if plan.blocks.len() == 1 {
    draw(it.value, 0)
  } else {
    context draw(it.value, position.get().first())
    position.step()
  }
  let end(name) = label("amc-end-" + str(cx.copy) + "-" + name)
  let place = body => if conf.box {
    // Except after another question, LaTeX puts it closer to what is above, as any
    // high box: under the letters instead of a whole line.
    context {
      let names = cx.plan.questions.keys()
      let index = names.position(n => n == name)
      let former = if index > 0 { query(end(names.at(index - 1))).at(0, default: none) }
      let is-next = former != none and former.location().position() == here().position()
      block(width: 100%, breakable: false, above: if is-next { conf.question-raise } else { 0pt }, pad(
        top: -conf.question-raise, { set par(first-line-indent: 0pt); body },
      ))
    }
  } else {
    // Without a block, so that the space below its last centred lines is kept.
    parbreak() + body + parbreak()
  }
  place({
    if not conf.box and item.numbered { no-indent }
    let number = if cx.is-catalog {
      if conf.separate [#plan.number ]
      [[#raw(name)]]
    } else { str(plan.number) }
    if item.numbered {
      if conf.question-format == auto {
        (conf.texts.question)(number)
        if symbol != none [ #symbol]
        // With the spaces that LaTeX keeps around it.
        h(1em + if symbol == none { 0.333em } else { 0em })
      } else {
        (conf.question-format)(number, symbol)
      }
    }
    item.body
    if conf.shows-solution and item.explanation != none {
      parbreak()
      conf.texts.explanation + item.explanation
      v(1 * _ex * conf.size)
    }
  })
  v(if conf.box { conf.question-space } else { conf.spacing.loose-question })
  _message("FQ")
  if conf.box [#metadata(none)#end(name)]
}

// The columns of characters of a code.
#let _draw-code(cx, item) = {
  let conf = cx.conf
  let style = conf.box-style
  let shows-outside = if conf.separate { conf.outside-box } else { not conf.inside-box }
  let characters = if type(item.characters) == str { (item.characters,) * item.digits } else { item.characters }
  let name = item.name
  if item.multi {
    // The same code several times on a sheet, for several students.
    let count = counter("amc-code-" + str(cx.copy) + "-" + name)
    return count.step() + context _draw-code(cx, item + (
      multi: false, name: name + "*" + str(count.get().first()),
    ))
  }
  let columns = characters.enumerate().map(((i, list)) => {
    let question = name + "[" + str(characters.len() - i) + "]"
    _emit(kind: "message", question: question)
    _message("INDIC")
    let cells = list.clusters().enumerate(start: 1).map(((index, char)) => {
      _message("REP=" + str(index) + ":M")
      // Without a text, the row has the height of its box.
      let conf = if shows-outside { conf } else { conf + (above: -conf.above) }
      _inline-box(conf, style, if not shows-outside { char }, false, (
        name: "case", question: question, answer: index, char: char,
      ))
      if shows-outside [#sym.wj#h(0.1em)#char]
    })
    if item.vertical {
      grid(columns: 1, row-gutter: conf.spacing.code-row, ..cells)
    } else {
      // On one line, even in a narrow column.
      let row = cells.join(h(conf.spacing.code-column))
      context block(width: measure(row).width, row)
    }
    _message("FQ")
  })
  if item.vertical {
    box(baseline: if item.top { (at: top, shift: -conf.above) } else { _raised(conf.below) }, grid(
      columns: columns.len(), column-gutter: conf.spacing.code-column, ..columns,
    ))
  } else {
    let rows = grid(columns: 1, row-gutter: conf.spacing.code-row, ..columns)
    if item.top { box(baseline: (at: top, shift: -conf.above), rows) } else { rows }
  }
}

// ---------------------------------------------------------------------------
// Answer sheet

// The questions and the titles that an answer sheet shows.
#let _sheet-entries(cx, item) = cx.plan.memory.filter(entry => (
  (item.only == none or entry.category in item.only) and entry.category not in item.except
))

#let _draw-sheet(cx, item) = {
  let conf = cx.conf
  if not conf.separate { return }
  let entries = _sheet-entries(cx, item)
  // One of them, in columns.
  if "entry" in item { entries = (entries.at(item.entry),) }
  let table = if item.table == none { none } else if type(item.table) == dictionary { item.table } else { (:) }
  let space = conf.spacing.sheet-answer
  let answers(name, plan) = {
    let item = plan.item
    let all-choices = ()
    let written = _walk(item.body).filter(i => i.kind in ("choices", "open", "numeric", "box-only"))
    for (inner, block) in written.zip(plan.blocks) {
      if inner.kind == "choices" { all-choices += block.shown }
    }
    all-choices.enumerate(start: 1).map(((i, answer)) => _answer-box(cx, name, answer, i, in-sheet: true))
  }
  let line(entry) = {
    let plan = cx.plan.questions.at(entry.name)
    v(conf.spacing.sheet-question)
    let title = (conf.sheet-format)(str(plan.number))
    context block(width: 100%, breakable: not conf.sheet-box, {
      let indent = _first-indent()
      set par(first-line-indent: 0pt)
      h(indent)
      title
      for square in answers(entry.name, plan) { h(space) + [ ] + square }
      let written = _walk(plan.item.body).filter(i => i.kind in ("choices", "open", "numeric", "box-only"))
      for (inner, drawn) in written.zip(plan.blocks) {
        if inner.kind == "choices" { continue }
        _emit(kind: "message", question: entry.name)
        if inner.kind == "open" {
          _draw-open(cx, entry.name, drawn, inner, in-sheet: true)
        } else if inner.kind == "numeric" {
          _draw-numeric(cx, entry.name, inner, sheet-indent: indent)
        } else {
          _answer-messages(drawn)
          inner.help
          for (i, answer) in drawn.shown.enumerate(start: 1) {
            h(0.3em) + [ ] + _answer-box(cx, entry.name, answer, i, in-sheet: true)
          }
        }
        _message("FQ")
      }
    })
  }
  if table == none {
    for entry in entries {
      if entry.kind == "section" { heading(level: entry.level, numbering: none, entry.body) } else { line(entry) }
    }
    return
  }
  // One line for each question, in columns.
  let most = table.at("answers", default: cx.plan.most)
  let count = table.at("columns", default: 0)
  let rule = table.at("rule", default: 0.5 * _pt)
  let has-letters = table.at("inside", default: false)
  let style = conf.box-style
  let width = style.width + space
  let title-width = table.at("title-width", default: 3em)
  let cx = if has-letters { cx } else {
    cx + (conf: cx.conf + (outside-box: false, letter-format: _ => none))
  }
  let row(title, cells) = grid(
    columns: (title-width,) + (width,) * most, align: (right,) + (center,) * most,
    [*#title*#h(space)], ..cells,
  )
  let rows = entries.filter(e => e.kind == "question").map(entry => {
    let plan = cx.plan.questions.at(entry.name)
    row(table.at("prefix", default: none) + str(plan.number), answers(entry.name, plan))
  })
  let header = if table.at("headers", default: true) {
    (row(table.at("title", default: none), range(1, most + 1).map(i => [*#_letter(conf, i)*])),)
  } else { () }
  layout(size => {
    let gutter = table.at("gutter", default: 0.5em).to-absolute()
    let count = if count > 0 { count } else {
      let row-width = title-width.to-absolute() + most * width.to-absolute() + gutter
      calc.max(1, calc.floor(size.width / row-width))
    }
    let height = calc.ceil(rows.len() / count)
    grid(
      columns: (1fr,) * count, column-gutter: gutter, stroke: (x, y) => if x > 0 and rule > 0pt { (left: rule) },
      ..rows.chunks(height).map(rows => grid(columns: 1, row-gutter: conf.spacing.sheet-question, ..header, ..rows)),
    )
  })
}

// ---------------------------------------------------------------------------
// Pages

#let _circle = 3.6mm

// Digits of a number in base 2, as black and white squares.
#let _binary(value, digits, line) = {
  assert(value < calc.pow(2, digits), message: "there are too many sheets, or too many pages in a sheet")
  let size = 0.32cm
  let rule = 0.2 * _pt
  stack(dir: ltr, ..range(digits).map(i => {
    let is-one = calc.rem(calc.quo(value, calc.pow(2, digits - 1 - i)), 2) == 1
    box(width: size + 2 * rule, height: size + 2 * rule, {
      place(dx: rule, dy: rule, _emit(
        kind: "box", name: "chiffre:" + str(line) + "," + str(i + 1), width: size.pt(), height: size.pt(), shape: "square",
      ))
      place(dx: rule / 2, dy: rule / 2, rect(
        width: size + rule, height: size + rule, stroke: rule, fill: if is-one { black } else { white },
      ))
    })
  }))
}

#let _corner(name) = {
  place(top + left, _emit(kind: "box", name: name, width: _circle.pt(), height: _circle.pt(), shape: "square"))
  circle(radius: _circle / 2, fill: black)
}

// The marks of a page, which let the scans be read.
#let _background(cx, page-width, page-height) = context {
  let conf = cx.conf
  let (left, top, right, bottom) = conf.margin
  let start = query(label("amc-start-" + str(cx.counted)))
  if start.len() == 0 { return }
  let absolute = here().page()
  let page = absolute - start.first().location().page() + 1
  let check = 60 - calc.rem(absolute - 1, 60)
  if not cx.has-marks {
    place(std.top + center, dy: 2.2cm, smallcaps(conf.head))
    if cx.is-catalog { place(std.top + std.left, _emit(kind: "page", copy: cx.copy, page: page, check: check, positions: false)) }
    return
  }
  let has-sheet = query(label("amc-sheet-" + str(cx.copy)))
  let is-before-sheet = has-sheet.len() == 0 or has-sheet.first().location().page() > absolute
  place(std.top + std.left, _emit(kind: "page", copy: cx.copy, page: page, check: check, positions: cx.positions))
  let head = top - conf.head-space
  if conf.auto-marks and conf.separate and is-before-sheet {
    // This page is not scanned.
    place(std.top + std.right, dx: -right, dy: head - 18 * _pt, box(stroke: 0.4 * _pt, inset: 3 * _pt, _tight(raw(str(cx.copy) + ":" + str(page)))))
    return
  }
  let y = head - 25.75pt
  let bottom-y = page-height - bottom + conf.foot-space - _circle
  let x = page-width - right + 5mm - _circle
  place(dx: left - 5mm, dy: y, _corner("positionHG"))
  place(dx: x, dy: y, _corner("positionHD"))
  place(dx: left - 5mm, dy: bottom-y, _corner("positionBG"))
  place(dx: x, dy: bottom-y, _corner("positionBD"))
  // The squares, and the same numbers for a person.
  let middle = left + (page-width - left - right) / 2
  let has-side = conf.id-position == "side"
  let start = middle - if has-side { 4.5cm } else { 2.5cm }
  let code = text(top-edge: "baseline", bottom-edge: "baseline", size: conf.size, raw("+" + str(cx.copy) + "/" + str(page) + "/" + str(check) + "+"))
  place(dx: start, dy: head - 43.69pt - 0.2pt, _binary(cx.copy, 12, 1))
  place(dx: start, dy: head - 43.69pt + 11.75pt, stack(dir: ltr, _binary(page, 6, 2), _binary(check, 6, 3)))
  if has-side {
    place(dx: start + 5cm, dy: head - 43.69pt + 20.8pt, box(width: 4cm, align(std.right, code)))
  } else if conf.id-position == "top" {
    place(dx: start, dy: head - 43.69pt - 6pt, code)
  }
  if conf.footer != none {
    place(std.bottom + center, dy: -(bottom - conf.foot-space) , box(width: page-width - left - right, align(center, conf.footer)))
  }
}

// ---------------------------------------------------------------------------
// Columns

// The parts of a content that must not be cut. `first` is the number of groups that
// were already inserted at this place.
#let _pieces(cx, bodies, path, first) = {
  let position = first
  let pieces = ()
  let current = ()
  let parts = bodies.map(body => if body.func() == [].func() { body.children } else { (body,) })
  for child in parts.intersperse(([#parbreak()],)).flatten() {
    let is-item = child.func() == metadata and child.at("label", default: none) == <amc-item>
    let kind = if is-item { child.value.kind }
    let is-sheet = kind == "sheet" and child.value.table == none and cx.conf.separate
    if child.func() == parbreak or kind in ("question", "insert") or is-sheet {
      pieces.push(current.join())
      current = ()
    }
    if kind == "question" {
      pieces.push(child)
    } else if is-sheet {
      pieces += range(_sheet-entries(cx, child.value).len()).map(i => _item(..child.value, entry: i))
    } else if kind == "insert" {
      let key = path + "/" + str(position)
      position += 1
      current.push(counter("amc-insert-" + str(cx.copy) + path).step())
      let draw-inside(content) = {
        show <amc-item>: it => (cx.draw)(cx, it.value, key)
        content
      }
      pieces += _pieces(cx, cx.plan.inserts.at(key, default: ()), key, 0).map(draw-inside)
    } else if child.func() != parbreak {
      current.push(child)
    }
  }
  pieces.push(current.join())
  pieces.filter(p => p != none and p != [ ])
}

// Columns whose heights are as close as they can be, if they all are on this page.
#let _draw-balanced(cx, item, path, draw) = {
  show <amc-item>: it => draw(cx, it.value, path)
  v(cx.conf.size)
  layout(size => {
    let gutter = item.gutter
    let width = (size.width - gutter * (item.count - 1)) / item.count
    let inserted = counter("amc-insert-" + str(cx.copy) + path).get().first()
    let pieces = _pieces(cx, (item.body,), path, inserted)
    let heights = pieces.map(p => measure(block(width: width, p)).height)
    let (columns, high) = _balance(pieces, heights, item.count)
    if high <= size.height {
      grid(
        columns: (1fr,) * item.count, column-gutter: gutter,
        ..columns.map(pieces => pieces.map(p => block(width: 100%, p)).join()),
      )
    } else {
      std.columns(item.count, gutter: gutter, item.body)
    }
  })
  v(cx.conf.size)
}

// ---------------------------------------------------------------------------
// Sheets

// The number of the page in the current sheet.
#let _page-in-sheet(cx) = {
  let start = query(label("amc-start-" + str(cx.copy)))
  if start.len() == 0 { 1 } else { here().page() - start.first().location().page() + 1 }
}

// Goes to a page with an odd number in the sheet.
#let _new-paper(cx) = {
  let name = label("amc-paper-" + str(cx.copy))
  let count = counter("amc-paper-" + str(cx.copy))
  [#metadata(none)#name]
  context {
    // The page where the text before this ends. The place of this context itself
    // would depend on what it makes.
    let ends = query(name)
    let position = count.get().first()
    let start = query(label("amc-start-" + str(cx.copy)))
    if position >= ends.len() { return pagebreak(weak: true) }
    let end = ends.at(position).location()
    let is-odd = calc.even(end.page() - start.first().location().page())
    let is-new = end.position().y <= cx.conf.text-top + 0.1pt
    // Nothing to do on an empty page with an odd number.
    if is-odd and is-new { return }
    if is-odd { pagebreak() + block(height: 0pt) + pagebreak(weak: true) } else { pagebreak(weak: true) }
  }
  count.step()
}

#let _draw(cx, item, path) = {
  let conf = cx.conf
  let kind = item.kind
  if kind == "question" {
    _draw-question(cx, item)
  } else if kind == "sheets" {
    show <amc-item>: it => _draw(cx, it.value, path)
    if item.from <= cx.copy and (item.to == none or cx.copy <= item.to) { item.body }
  } else if kind == "before" {
    show <amc-item>: it => _draw(cx, it.value, path)
    if cx.copy == conf.first-copy { item.body }
  } else if kind in ("insert", "randomized") {
    let position = counter("amc-insert-" + str(cx.copy) + path)
    context {
      let key = path + "/" + str(position.get().first())
      show <amc-item>: it => _draw(cx, it.value, key)
      cx.plan.inserts.at(key, default: ()).join()
    }
    position.step()
  } else if kind == "code" {
    _draw-code(cx, item)
  } else if kind == "sheet" {
    _draw-sheet(cx, item)
  } else if kind == "sheet-start" {
    if item.to != none { _new-paper(cx) }
    [#metadata(none)#label("amc-sheet-" + str(cx.copy))]
  } else if kind == "section" {
    heading(level: item.level, numbering: if item.numbered { "1.1" }, item.body)
  } else if kind == "zone" {
    let body = item.body
    show <amc-item>: it => _draw(cx, it.value, path)
    let corner = _emit(kind: "box", name: item.name, width: 0, height: 0, shape: "square")
    box(baseline: item.baseline, {
      set par(first-line-indent: 0pt)
      place(top + left, corner) + body + place(bottom + right, corner)
    })
  } else if kind == "external" {
    _emit(kind: "message", question: item.name)
    _message("B=MAX=" + str(item.maximum))
    _message("MULT")
    _message("FQ")
  } else if kind == "association" {
    if cx.positions {
      _emit(kind: "position", command: "association", arguments: (str(cx.copy), item.id, item.file))
    }
  } else if kind in ("solution-only", "subject-only") {
    if conf.shows-solution == (kind == "solution-only") {
      show <amc-item>: it => _draw(cx, it.value, path)
      item.body
    }
  } else if kind == "parity" {
    show <amc-item>: it => _draw(cx, it.value, path)
    if calc.odd(cx.copy) { item.odd } else { item.even }
  } else if kind == "scoring" {
    _message("B=" + item.scoring)
  } else if kind == "balanced" {
    _draw-balanced(cx, item, path, _draw)
  } else if kind == "name-label" {
    conf.texts.name
  } else if kind == "symbol" {
    conf.symbol
  } else if kind == "mark" {
    [#metadata(none)#label("amc-mark-" + str(cx.copy) + "-" + item.name)]
  } else if kind == "mark-number" {
    item.names.map(name => str(cx.plan.marks.at(name, default: "?"))).join(", ")
  } else if kind == "mark-title" {
    let numbers = item.names.map(name => cx.plan.marks.at(name, default: none))
    if none in numbers { return "?" }
    let (one, several, and-word, to-word) = _references.at(text.lang, default: _references.en)
    let runs = ()
    for number in numbers.sorted() {
      if runs.len() > 0 and runs.last().last() == number - 1 { runs.last().push(number) } else { runs.push((number,)) }
    }
    let shown = runs.map(run => if run.len() > 2 { (str(run.first()) + " " + to-word + " " + str(run.last()),) } else { run.map(str) }).flatten()
    (if numbers.len() > 1 { several } else { one }) + "\u{a0}" + shown.join(", ", last: " " + and-word + " ")
  } else if kind == "mark-page" {
    context {
      let start = query(label("amc-start-" + str(cx.copy))).first().location().page()
      item.names.map(name => {
        let found = query(label("amc-mark-" + str(cx.copy) + "-" + name))
        if found.len() > 0 { str(found.first().location().page() - start + 1) } else { "?" }
      }).join(", ")
    }
  } else if kind == "next-paper" {
    _new-paper(cx)
  } else if kind == "add-pages" {
    context {
      let used = _page-in-sheet(cx)
      for _ in range(calc.max(0, item.count - used)) { pagebreak() }
    }
  } else if kind in ("choices", "open", "numeric", "box-only") {
    panic("these answers are not in a question")
  }
}

// The spaces that a subject may change. An x is 0.43em high.
#let _spacing = (
  paragraph: 0pt, answer: 0pt, boxed-answer: 0.5 * _ex * 1em, question: 3 * _ex * 1em, loose-question: 0pt,
  after-open: 7mm, after-numeric: 1.5 * _ex * 1em, between-answers: 3em, after-box: 1em,
  sheet-answer: 0.3em, sheet-question: 1.2 * _ex * 1em, code-column: 0.5em, code-row: 0.5em, columns: 10 * _pt,
)

/// The exam. Use it as `#show: exam.with(copies: 5)`.
///
/// - copies: number of sheets, unless the project gives it
/// - separate: whether the boxes to tick are on an answer sheet
/// - scoring: default strategies, `(single: "b=1", multiple: "mz=1")`
/// - shuffle: whether the answers are shuffled
/// - box: whether each question stays on one page
/// - boxed-answers: whether each answer does (see `choices`)
/// - columns: number of columns of the pages
/// - french-lists: whether the lists and the answers are close to each other, with
///   dashes, as LaTeX does in French; "spaced" is what it does with enumitem or
///   paralist
/// - complete-multiple: adds “None of these answers are correct”
/// - inside-box, outside-box: where the letters of the boxes are
/// - paper: "a3", "a4", "a5", "us-letter", "us-legal", or a width and a height
/// - letters: letters of the boxes, as for `numbering`, or `none`
/// - texts: words of the exam: `none-correct`, `name`, `explanation`, `solution`, `catalog`
/// - spacing: lengths between the answers, the questions… (see `_spacing`)
/// - students: list of dictionaries: `body` is then a function that receives a
///   student, and makes the sheet
/// - groups: elements of the groups, when `body` is a function
/// - body: the sheet, or a function that receives its number and makes it
#let exam(
  body,
  copies: 1, seed: 1515, separate: false, scoring: (:), lang: none,
  shuffle: true, shuffle-groups: true, full-groups: false, group-mode: "fixed",
  box: true, boxed-answers: false, columns: 1, french-lists: false, complete-multiple: false, inside-box: false, outside-box: false, letters: "A",
  postcorrect: false, auto-marks: false, sheet-box: false, symbol: $suit.club.filled$,
  size: 10pt, font: "New Computer Modern", paper: "a4", flipped: false, indent: 0pt,
  margin: (:), head-space: 0.3cm, foot-space: 1cm, id-position: "side", footer: none,
  spacing: (:), box-style: (:), numeric: (:), open: (:), notes: (:),
  texts: (:), question-format: auto, sheet-format: auto, answer-format: (square, body) => [#square #body ],
  letter-format: auto, outside-format: auto,
  students: none, groups: none, students-list: none, students-key: none, variables: (:),
) = {
  let kind = sys.inputs.at("amc-document", default: "subject")
  let is-catalog = kind == "catalog"
  let is-solution = kind == "solution" or is-catalog
  let shows-solution = kind != "subject"
  let positions = kind == "subject" or kind == "individual"
  // A list of students decides alone: nobody must be left out.
  let copies = if students != none { students.len() } else {
    int(sys.inputs.at("amc-copies", default: str(copies)))
  }
  let first-copy = int(sys.inputs.at("amc-first-copy", default: "1"))

  let lang = if lang == none { "en" } else { lang }
  let texts = _texts.at(lang, default: _texts.en) + texts
  let points = calc.round(size.pt())
  let line = _line-height.at(str(points), default: 1.2 * size.pt()) * _pt
  let size = size * 72 / 72.27
  let ex = _ex * size
  let page-margin = if is-solution { (left: 3cm, right: 3cm, top: 2cm + 25 * _pt, bottom: 2cm) } else {
    (left: 3cm, right: 3cm, top: 3.5cm, bottom: 2.5cm) + margin
  }
  let style = (
    shape: "square", width: 2.5 * ex, height: 2.5 * ex, down: 0.4 * ex, rule: 0.5 * _pt, color: black, cross: false,
    cross-character: text(font: "DejaVu Sans Mono", weight: "bold")[X], outside-space: 0.1em,
  )
  if "size" in box-style { style += (width: box-style.size, height: box-style.size) }
  style += box-style
  style = style.pairs().map(((k, v)) => {
    if type(v) == length { v = v.abs + v.em * size }
    ((k): v)
  }).join()
  let absolute(value) = if type(value) == length { value.abs + value.em * size } else { value }
  // LaTeX has narrower margins in columns.
  let left-margin = if columns > 1 { 2 * size } else { 2.5 * size }
  let paragraph-indent = if type(indent) == length { absolute(indent) } else { 0pt }
  // Where the lists start in French.
  let list-indent = if paragraph-indent == 0pt { 1.5 * size } else { paragraph-indent }
  let (item-space, list-space) = if french-lists == true { (0pt, 0pt) } else if french-lists == "spaced" {
    (0.4 * ex, 0.8 * ex)
  } else { (0.4 * size, 0.8 * size) }
  let spacing = (_spacing + spacing).pairs().map(((k, v)) => ((k): absolute(v))).join()
  let conf = (
    separate: separate, shuffle: shuffle and not is-catalog, shuffle-groups: shuffle-groups and not is-catalog,
    full-groups: full-groups or is-catalog, box: box, boxed-answers: boxed-answers, first-copy: first-copy, complete-multiple: complete-multiple,
    inside-box: inside-box, outside-box: outside-box, letters: letters, postcorrect: postcorrect,
    auto-marks: auto-marks, sheet-box: sheet-box, letter-format: letter-format, outside-format: outside-format,
    answer-format: answer-format, notes: notes,
    paragraph-indent: paragraph-indent, symbol: symbol, texts: texts, shows-solution: shows-solution,
    size: size, above: 0.7 * line, below: 0.3 * line,
    indent: if french-lists == true { list-indent + calc.max(size, style.width + 2 * style.rule) + 0.5 * size } else { left-margin },
    label-space: 0.5 * size, item-space: item-space, list-space: list-space,
    question-space: spacing.question + 1 * _pt + 0.915 * size - line, spacing: spacing,
    question-raise: line - 1 * _pt - 0.988 * size,
    margin: page-margin, text-top: page-margin.top + size - 0.7 * line, head-space: head-space, foot-space: foot-space, id-position: id-position,
    footer: footer, head: if is-catalog { texts.catalog } else { texts.solution },
    box-style: style, numeric: numeric, open: open,
    question-format: question-format,
    sheet-format: if sheet-format == auto { texts.sheet-question } else { sheet-format },
  )

  // What AMCv2 reads.
  let yes(value) = if value { "yes" } else { "no" }
  let with(name, value) = _emit(kind: "position", command: "with", arguments: (name + "=" + value,), raw: true)
  with("version", "AMCv2")
  with("codedigit", "squarebrackets")
  with("ensemble", yes(separate))
  with("insidebox", yes(inside-box))
  with("outsidebox", yes(outside-box))
  with("postcorrect", yes(postcorrect))
  with("lang", if lang == "en" { "" } else { upper(lang) })
  with("ncopies", str(copies))
  if students-list != none { with("studentslistfile", students-list) }
  if students-key != none { with("studentslistkey", students-key) }
  _message("VAR:project:pdfform=0")
  for (name, value) in (ensemble: separate, insidebox: inside-box, outsidebox: outside-box, postcorrect: postcorrect) {
    if value { _message("VAR:" + name + "=1") }
  }
  for (name, value) in variables { _message("VAR:" + name + "=" + str(value)) }
  if "single" in scoring { _message("BDS=" + scoring.single) }
  if "multiple" in scoring { _message("BDM=" + scoring.multiple) }
  _message("TOTAL=" + str(copies))

  let (width, height) = if type(paper) == array { paper } else {
    (
      a0: (841mm, 1189mm), a1: (594mm, 841mm), a2: (420mm, 594mm), a3: (297mm, 420mm), a4: (210mm, 297mm),
      a5: (148mm, 210mm), a6: (105mm, 148mm), iso-b4: (250mm, 353mm), iso-b5: (176mm, 250mm),
      us-letter: (8.5in, 11in), us-legal: (8.5in, 14in), us-executive: (7.25in, 10.5in),
    ).at(paper)
  }
  if flipped { (width, height) = (height, width) }

  set text(size: size, font: font, lang: lang, top-edge: 0.7 * line / size * 1em, bottom-edge: -0.3 * line / size * 1em)
  set par(
    leading: 0pt, spacing: spacing.paragraph, justify: true,
    first-line-indent: if type(indent) == length { (amount: indent, all: true) } else { indent },
  )
  set block(spacing: 0pt)
  set list(indent: left-margin - 1.4 * size, body-indent: 0.5em, spacing: 0.8em, marker: ([•], [–], [∗], [·]))
  set enum(indent: left-margin - 1.6 * size, body-indent: 0.5em, spacing: 0.8em)
  show std.list: set block(above: 0.8em, below: 0.8em)
  show enum: set block(above: 0.8em, below: 0.8em)
  let is-close = french-lists == true
  let is-french = french-lists != false
  let french-space = 0.8 * _ex * 1em
  set list(spacing: if is-close { 0pt } else { french-space }, marker: [—]) if is-french
  set list(indent: list-indent) if is-close
  set enum(spacing: french-space) if is-french
  set enum(indent: list-indent + 0.2 * size) if is-close
  // The lists in a list start with its text.
  let nested(it) = {
    set std.list(indent: 0pt) if is-close
    set enum(indent: 0.2 * size) if is-close
    it
  }
  show std.list: nested
  show enum: nested
  show std.list: set block(above: list-space, below: list-space) if is-french
  show enum: set block(above: french-space, below: french-space) if is-french
  show terms: set block(above: 0.8em, below: 0.8em)
  show math.equation.where(block: true): set block(above: 0.7em, below: 0.7em)
  // French has a thin space before these signs.
  show regex("\u{a0}[;!?]"): it => if lang == "fr" [#sym.wj#std.h(0.167em)#sym.wj#it.text.last()] else { it }
  // The sizes, lines and spaces of LaTeX.
  let titles = if calc.round(size / _pt) >= 12 { ((17.28, 22), (14.4, 18)) } else { ((14.4, 18), (12, 14)) }
  let titles = (
    ..titles.zip((3.5, 3.25), (2.3, 1.5)).map((((size, line), ..spaces)) => (size * _pt, line * _pt, ..spaces)),
    (size, line, 3.25, 1.5),
  )
  show heading: it => {
    let (title-size, title-line, above, below) = titles.at(calc.min(it.level, 3) - 1)
    let edge = title-size * (line / size)
    set text(size: title-size)
    let above = above * _ex * size - 0.3 * line - 0.7 * edge + if box {
      // After a question, most of the time: its last line and this one are close.
      line + 0.694 * title-size - 0.994 * size
    } else { title-line }
    set block(above: above, below: below * _ex * size + 0.3 * line - 0.3 * edge)
    it
  }
  // As wide as the typewriter font of LaTeX.
  show raw: set text(size: 1.09em)
  show raw.where(block: true): set block(above: 0.8 * size, below: 0.8 * size)

  let state = (random: seed, seed: seed, groups: (:), mode: group-mode, number: 0, first: true)
  let content-type = std.content
  let items = if type(body) == content-type { _walk(body) }
  if students != none { copies = calc.min(copies, students.len()) }
  if is-solution { copies = 1 }
  let fresh = (
    copy: 0, questions: (:), memory: (), inserts: (:), inserted: (:), sheets: (), cleared: (),
    most: 0, marks: (:), multi: none,
  )
  let common = if items != none { items.find(i => i.kind == "common") }
  let draw-sheet(plan, content) = {
    let copy = plan.copy
    let cx = (
      conf: conf, copy: copy, counted: plan.at("counted", default: copy), plan: plan, positions: positions, is-catalog: is-catalog,
      has-marks: not is-solution, draw: _draw,
    )
    // As in LaTeX, the first line of a page is lower and the last one may go below the
    // margin. LaTeX also tightens the spaces of a page for one more line: here, this
    // line goes a little lower.
    let text-margin = page-margin + (top: conf.text-top, bottom: page-margin.bottom - 1.2 * line)
    set page(width: width, height: height, margin: text-margin, background: _background(cx, width, height), columns: columns)
    set std.columns(gutter: spacing.columns)
    if cx.counted == copy { [#metadata(none)#label("amc-start-" + str(copy))] }
    counter(heading).update(0)
    if copy > 0 and cx.counted == copy {
      _message("ETU=" + str(copy))
      // The marks need the questions of the part that is printed once.
      if common != none { _message("BR=0") }
    }
    show <amc-item>: it => _draw(cx, it.value, "")
    content
    if plan.multi != none { with("multi", plan.multi) }
    pagebreak(weak: true)
  }
  if common != none {
    (fresh, state) = _plan(conf, state, fresh, _walk(common.body), "")
    draw-sheet(fresh, common.body)
  }
  for i in range(copies) {
    let copy = first-copy + i
    let content = if type(body) == content-type { body } else if students == none { body(copy) } else {
      body(students.at(i))
    }
    let plan = fresh + (copy: copy)
    if i == 0 and groups != none { (plan, state) = _plan(conf, state, plan, _walk(groups), "") }
    if common == none { state.number = 0 }
    (plan, state) = _plan(conf, state, plan, if items == none { _walk(content) } else { items }, "")
    state.first = type(body) != content-type
    draw-sheet(plan, content)
  }
  if items != none {
    // On pages that follow those of the last sheet, with the number of a sheet that
    // does not exist: nobody writes on them.
    let last = first-copy + copies - 1
    for item in items.filter(i => i.kind == "after") {
      draw-sheet(fresh + (copy: last + 1, counted: last), item.body)
    }
  }
}
