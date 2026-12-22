# Résultats de référence d'AMC

`generate.sh` produit, avec le code Perl d'AMC, les fichiers de `crates/amc-project/tests/fixtures/expected/`. Les tests Rust s'y comparent.

```sh
tools/reference/generate.sh /chemin/vers/auto-multiple-choice
```

Dépendances (Debian, Ubuntu) : `sqlite3 libdbi-perl libdbd-sqlite3-perl libxml-simple-perl libxml-writer-perl libyaml-syck-perl libglib-perl libgtk3-perl liblocale-gettext-perl`.

## Origine des données

- `mult-copies/` et les fichiers `options/2011.xml` et `options/1.7.xml` viennent des tests d'AMC (`mult-copies-upgrade` et `upgrade`), sous GPL 2 ou ultérieure. Les références actuelles ont été produites avec la branche `master` d'AMC, version de développement postérieure à 1.7.0.
- `seeds/` contient des bases en version 1. Leurs schémas sont **reconstitués** à partir du code de mise à niveau d'AMC, faute de projet réel aussi ancien.
