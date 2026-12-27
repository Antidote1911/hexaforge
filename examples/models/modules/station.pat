#pragma once
/// Identifiant grand-boutiste suivi du code de la station.
struct Site {
    be u96 identifiant;
    char nom[4];
};

/// Série de mesures de type et de capacité fixes.
struct Serie<T, auto N> {
    T valeurs[N];
};
