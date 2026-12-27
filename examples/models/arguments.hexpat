// Exécuter sur series.bin, puis ouvrir la Sortie des modèles.
fn ligne(auto format, auto ... valeurs) {
    builtin::std::print(format, valeurs);
};
fn journal(auto ... message) {
    ligne(message);
};
u8 code @ 0;
journal("Lecture de {} · code 0x{:X}", "l’en-tête", code);
ligne("Fin de lecture");
