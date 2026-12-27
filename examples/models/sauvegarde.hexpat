#pragma author HexaForge
#pragma description Progression et inventaire de la station
#pragma endian little

/// Progression du joueur dans la station.
struct Progression {
    /// Un niveau compris entre 1 et 30.
    u8 niveau [[name("Niveau")]];
    /// Énergie disponible sur 100.
    u8 energie [[name("Énergie")]];
    u16 cristaux [[name("Cristaux")]];
    u32 score [[name("Score")]];
};

/// État enregistré au dernier relais.
Progression joueur @ 0;
if (joueur.niveau < 1 || joueur.niveau > 30) {
    builtin::std::error("Le niveau doit être compris entre 1 et 30");
}
if (joueur.energie > 100) {
    builtin::std::error("Énergie limitée à 100");
}
u16 reserves[3] @ 8 [[name("Réserves")]];
builtin::std::print("Niveau {} · {} cristaux", joueur.niveau, joueur.cristaux);
