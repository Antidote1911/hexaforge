// Nombre d’enregistrements, puis couples format/valeur.
#pragma endian little
const u32 limite = 32;

fn borner(u32 n, u32 maximum) {
    if (n > maximum) return maximum;
    return n;
};

struct Mesure {
    u8 format;
    if (format == 1) {
        u8 valeur;
    } else {
        u16 valeur;
    }
};

u8 nombre @ 0;
u32 total = borner(nombre, limite);
for (u32 i = 0, i < total, i += 1) {
    Mesure mesure @ $;
}
