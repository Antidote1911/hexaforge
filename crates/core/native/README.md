# Calculs de compatibilité

Le dossier `hashlibplus/` contient les fichiers nécessaires de
[HashLibPlus](https://github.com/WerWolv/HashLibPlus/tree/47716e78687fc83b33e2719cd88fc717a10d5c27)
à la révision `47716e78687fc83b33e2719cd88fc717a10d5c27`, utilisée par ImHex.
Ces sources de Mbadiwe Nnaemeka Ronald conservent leurs en-têtes et leur
[licence MPL-2.0](hashlibplus/LICENSE). Elles sont livrées dans le dépôt
pour permettre une compilation autonome avec un compilateur C++20.

`compat.cpp` limite l’interface aux calculs de compatibilité demandés dans
`src/checksum/extra.rs`. Un objet est créé, alimenté, terminé et détruit sur
le même fil. Les exceptions restent du côté C++. Les blocs sont limités à
128 Kio et la sortie à 64 octets. Le moteur Rust vérifie la taille cumulée
des données avant d’appeler une méthode qui conserve toute l’entrée.

Après une mise à jour, vérifier les sorties de référence, les exclusions
et les clés de test avec `cargo test --locked -p hexaforge-core --test checksums_extended`.
La révision est aussi indiquée dans `tools/licences.py`.
