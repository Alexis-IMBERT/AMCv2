#import "amc.typ": *

#show: exam.with(
  paper: "us-letter",
  box: true,
  separate: true,
  seed: 17,
  scoring: (single: "e=0,b=1,m=-0.25", multiple: "formula=NBC/NB\\% 5"),
  copies: 2,
  indent: 1.5em,
)

#element("general")[
  #question("sum", scoring: "b=2", layout: "horizontal",
    good(scoring: "b=3")[Two],
    bad[Three],
    bad[Four],
  )[
    One and one?
  ]
]
#element("general")[
  #question("even", multiple: true,
    good[2],
    bad[3],
    good[4],
  )[
    Even numbers?
  ]
]
#element("general")[
  #question("survey", survey: true, layout: "horizontal",
    bad[Yes],
    bad[No],
  )[
    Was it long?
  ]
]

#no-indent Exam

#numeric("square", 121, digits: 3, sign: false, score-exact: 2)[
  Eleven squared?
]

#insert-group("general")
#question("essay")[
  Explain.
  #open-answer(lines: 2,
    bad(label: "W", scoring: "0")[W],
    good(label: "C", scoring: "2")[C],
  )
]
#answer-sheet-start(to: "odd")
#no-indent#student-code("number", digits: 2)

#no-indent#name-field[#frame[Name]]

#answer-sheet()
