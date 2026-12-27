# Extensions Rust pour HexaForge

La bibliothèque `hexaforge-extensions` expose les contrats de la version 1.0 sous `hexaforge_extensions::v1`. Elle utilise uniquement la bibliothèque standard de Rust. Les modules sont du code de confiance, compilé avec l’application et exécuté dans le même processus. Ils ont les droits de celui-ci. Cette version ne charge aucune bibliothèque dynamique et ne garantit aucune compatibilité binaire entre compilations.

## Ajouter un calcul

Ce module compte les octets nuls dans la plage fournie par l’hôte. L’exemple s’exécute sans écran avec `cargo test --locked -p hexaforge-extensions --doc`.

```rust
use hexaforge_extensions::v1::*;
use std::{io, sync::Arc};

struct Compteur;

impl Calculation for Compteur {
    fn compute(&self, input: &mut Input<'_>) -> io::Result<Measurement> {
        let n = input.bytes.iter().filter(|&&b| b == 0).count();
        Ok(Measurement { value: n.to_string(), unit: "octets nuls".into() })
    }
}

fn module() -> Module {
    Module {
        id: "atelier.exemple",
        api: Version { major: 1, minor: 0 },
        entries: vec![Entry {
            id: "exemple.zeros",
            label: "Compter les zéros",
            description: "Compte les octets de valeur nulle dans la plage active.",
            argument: None,
            feature: Feature::Calculation(Arc::new(Compteur)),
        }],
    }
}

let mut registry = Registry::default();
registry.register(module())?;
let entry = registry.get("exemple.zeros").unwrap();
let input = Input {
    bytes: &[0, 3, 0],
    offset: 0x1000,
    big_endian: false,
    argument: "",
    progress: &mut |_, _| true,
};
let output = entry.run(input, Direction::Encode)?;
assert!(matches!(output, Output::Measurement(v) if v.value == "2"));
# Ok::<(), io::Error>(())
```

Dans l’application, déclarez le module à côté de `atelier` dans `crates/app/src/extensions/mod.rs` et ajoutez sa déclaration au registre dans `Panel::default`. Les sept implémentations de référence se trouvent dans `crates/app/src/extensions/atelier.rs`. Après recompilation, les entrées sont disponibles dans **Affichage → Extensions Rust**. Une modification incompatible du contrat doit prendre place dans un nouveau module de version majeure. Le registre accepte une version mineure antérieure ou égale à la sienne pour la même version majeure. Il vérifie l’ensemble des entrées avant d’ajouter le module. Chaque identifiant d’outil est unique dans le registre.

## Données échangées

| Interface | Entrée | Résultat |
|---|---|---|
| `Provider`, `Source` | Argument texte | Source immuable, taille et lectures exactes à une position donnée |
| `Inspector` | Octets au curseur, jusqu’à `width()` | Libellés, valeurs et plages sélectionnables |
| `Command` | Sélection ou document | Message ou proposition de sélection |
| `View` | Sélection ou document | Tableau de chaînes avec en-têtes |
| `Renderer` | Sélection ou document | Image RGBA en ordre ligne par ligne, alpha non prémultiplié |
| `Calculation` | Sélection ou document | Valeur et unité |
| `Format` | Octets à convertir ou texte UTF-8 à relire | Texte ou octets pour un nouvel onglet |

`Input.offset` est le décalage physique de la plage dans le document. Les plages renvoyées par un module sont relatives à `input.bytes`, avec borne finale exclue. L’hôte contrôle la cible, la révision, l’ordre des octets et la plage avant de sélectionner les données. Un module peut signaler sa progression et recevoir une demande d’annulation par `input.checkpoint(avancement, total)?`. Les traitements longs doivent appeler cette méthode régulièrement.

L’hôte lit au plus 1 Mio par exécution. La taille d’une source produite ou d’une conversion est limitée à 8 Mio. Un argument occupe au plus 4 Kio. Les sources sont lues en blocs de 64 Kio. Les résultats passent par une validation des plages, des dimensions et du volume avant affichage. Les modules restent responsables de leurs propres allocations et de l’arrêt de leurs traitements.
