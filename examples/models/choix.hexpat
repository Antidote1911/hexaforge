// Exécuter sur series.bin. Le premier octet choisit la largeur du champ.
struct Entete {
    u8 format;
    u8 version;
    match (format, version) {
        (1 | 2, 0): u16 compteur;
        (1 | 2, 1 ... 3): u32 compteur;
        (3 ... 5, _): u8 indicateur;
        (_, _): u8 reserve;
    }
};
Entete entete @ 0;
