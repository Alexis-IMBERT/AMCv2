#import "amc.typ": *

// Réglages : nombre de copies, langue, barème par défaut.
#show: exam.with(
  copies: 10,
  lang: "fr",
  scoring: (single: "b=1,m=-0.5", multiple: "haut=2"),
)

// Les questions, rangées dans un groupe.
#element("géographie")[
  #question("capitale",
    good[Paris],
    bad[Lyon],
    bad[Marseille],
  )[Quelle est la capitale de la France ?]
]

#element("géographie")[
  #question("rhône", multiple: true, layout: "horizontal",
    good[Lyon],
    bad[Nantes],
    good[Valence],
  )[Quelles villes sont au bord du Rhône ?]
]

// L'en-tête de chaque copie.
*Géographie* #h(1fr) *Contrôle*

#v(0.5em)
#name-field(frame(width: 50%)[Nom et prénom : #v(1em) #name-dots])

#v(0.5em)
#emph[
  Durée : 10 minutes. Aucun document n'est autorisé. Les questions avec le
  symbole #multiple-symbol peuvent avoir zéro, une ou plusieurs bonnes réponses.
]
#v(1em)

// Les questions du groupe, dans un ordre différent pour chaque copie.
#shuffle-group("géographie")
#insert-group("géographie")

#numeric("altitude", 4806, digits: 4, sign: false, approx: 10)[
  Quelle est l'altitude du mont Blanc, en mètres ?
]

#open("relief", scores: (0, 1, 2), lines: 4)[Décrire le relief du Jura.]
