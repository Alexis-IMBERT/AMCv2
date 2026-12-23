# AMCv2

Réécriture moderne d'[Auto Multiple Choice](https://gitlab.com/auto-multiple-choice/auto-multiple-choice) (AMC) : création de QCM papier, lecture optique des copies et notation automatique.

**État : conception.** Aucune version utilisable n'est encore publiée.

Objectifs de la V1 :

- ouvrir et traiter les projets AMC existants, sans modifier leurs sources ;
- conserver toutes les fonctionnalités d'AMC ;
- fournir une application de bureau pour Linux, macOS et Windows, en français et en anglais.

Typst sera ajouté ensuite comme langage source.

## Documentation

- [Inventaire des fonctionnalités d'AMC](docs/inventaire.md)
- [Architecture proposée](docs/architecture.md)

## Développement

Il faut [Rust](https://rustup.rs) et un compilateur C.

```sh
cargo test --workspace
cargo run -- info /chemin/vers/un/projet-amc     # décrit un projet sans le modifier
cargo run -- upgrade /chemin/vers/un/projet-amc  # met ses bases à niveau, après sauvegarde
cargo run -- mark /chemin/vers/un/projet-amc     # calcule les notes, avec les réglages du projet
cargo run -- import /chemin/vers/un/projet-amc copies.pdf  # lit des scans ou des formulaires (PDF, TIFF, images)
cargo run -- capture /chemin/vers/un/projet-amc copies/*.png  # lit des scans sur place, une page par fichier
cargo run -- associate /chemin/vers/un/projet-amc  # associe les copies aux étudiants
cargo run -- export /chemin/vers/un/projet-amc   # écrit les notes dans un tableur
cargo run -- annotate /chemin/vers/un/projet-amc # écrit les copies annotées en PDF
cargo run -- anonymize /chemin/vers/un/projet-amc # écrit les copies sans le nom, pour un autre correcteur
cargo run -- print /chemin/vers/un/projet-amc --folder sujets   # un PDF par copie du sujet
cargo run -- mail /chemin/vers/un/projet-amc     # montre les courriels qui enverraient ces copies
cargo run -- diagnose /chemin/vers/un/projet-amc page.png resultat.png  # dessine ce qui est reconnu
```

`import` copie les pages dans le dossier `scans` du projet et ne modifie pas les fichiers donnés. `capture` retourne les fichiers scannés à l'envers, comme AMC : travailler sur des copies. Compiler avec `--release` pour lire beaucoup de scans.

## Contribuer

Les messages de commit suivent [Conventional Commits](https://www.conventionalcommits.org/fr/) (`feat:`, `fix:`, `docs:`…) : release-please en déduit le numéro de version et le journal des changements.

## Licence

GPL-3.0-or-later, voir [LICENSE](LICENSE). AMC est l'œuvre d'Alexis Bienvenüe et de ses contributeurs, sous GPL version 2 ou ultérieure.
