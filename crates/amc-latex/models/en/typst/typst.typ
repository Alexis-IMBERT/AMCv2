#import "amc.typ": *

// Settings: number of copies, language, default scoring.
#show: exam.with(
  copies: 10,
  lang: "en",
  scoring: (single: "b=1,m=-0.5", multiple: "haut=2"),
)

// The questions, in a group.
#element("geography")[
  #question("capital",
    good[Paris],
    bad[Lyon],
    bad[Marseille],
  )[What is the capital of France?]
]

#element("geography")[
  #question("rhone", multiple: true, layout: "horizontal",
    good[Lyon],
    bad[Nantes],
    good[Valence],
  )[Which cities are on the Rhône?]
]

// The header of each copy.
*Geography* #h(1fr) *Test*

#v(0.5em)
#name-field(frame(width: 50%)[First name and last name: #v(1em) #name-dots])

#v(0.5em)
#emph[
  Duration: 10 minutes. No documents allowed. Questions with the sign
  #multiple-symbol may have zero, one or several correct answers.
]
#v(1em)

// The questions of the group, in another order for each copy.
#shuffle-group("geography")
#insert-group("geography")

#numeric("height", 4806, digits: 4, sign: false, approx: 10)[
  How high is Mont Blanc, in metres?
]

#open("relief", scores: (0, 1, 2), lines: 4)[Describe the Jura mountains.]
