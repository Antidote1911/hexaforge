// Ouvrir series.bin puis appliquer ce modèle avec F5.
// Dans Entrées…, remplacer au besoin le nombre de mesures.
u32 nombre in = 8;
u64 longueur out;
longueur = nombre * 2;
u8 mesures[longueur] @ 0;
builtin::std::print("{} mesures · {} octets", nombre, longueur);
