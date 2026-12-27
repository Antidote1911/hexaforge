// Exécuter sur trois octets pour le format court, sur cinq pour le format long.
struct Mesure {
    u8 code;
    try {
        u16 valeur;
        u16 precision;
    } catch {
        u16 valeur;
    }
};
Mesure mesure @ 0;
