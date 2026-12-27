# Décodeurs supplémentaires de Capstone

Les sources de `capstone6/` viennent de [Capstone, révision 6ef3f4856689](https://github.com/capstone-engine/capstone/tree/6ef3f4856689e340db794cceec23b155eefb541b), version 6.0.0-alpha10, via le sous-module local d’ImHex. La copie inclut les en-têtes publics, le cœur C et les fichiers nécessaires aux modules Alpha, HPPA, LoongArch, Xtensa, ARC et WebAssembly. Les fichiers d’origine sont inchangés. Les [avis de licence](capstone6/LICENSES) sont également consultables dans **À propos → Bibliothèques**.

Les autres familles passent par le paquet Rust `capstone` 0.14 et son moteur 5. La compilation de la seconde archive statique par `crates/editor/build.rs` ne dépend ni d’ImHex ni d’une installation système de Capstone. Le fichier `extra.c` expose les trois opérations utilisées par le module Rust. Les structures et les allocations de chaque version restent dans le moteur qui les a créées.

`symbols.h` préfixe les symboles globaux de la seconde archive par `hf6_`. En cas de mise à jour des sources, reconstituer la liste des symboles définis avec `nm -g --defined-only` sur les objets non préfixés des six modules et du cœur, puis vérifier que les deux archives compilées ne partagent aucun symbole global. Les trois fonctions de liaison commencent par `hf_arch_`.

Pour contrôler les modes disponibles et les limites de lecture, exécuter `cargo test --locked -p hexaforge-editor assembly::`. Les échantillons de test supplémentaires proviennent des cas de lecture de la suite `suite/MC` de la même révision.
