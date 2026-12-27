// Les seize premiers octets de la cible deviennent trois fichiers virtuels.
struct Paquet {
    u16 type;
    u16 taille;
    u8 donnees[12];
};

Paquet source @ 0;
auto vue = builtin::std::mem::create_section("Aperçu du paquet");
builtin::std::mem::copy_value_to_section("HF01", vue, 0);
builtin::std::mem::copy_to_section(0, 4, vue, 4, 12);

struct Apercu {
    char signature[4];
    u8 donnees[12];
};
Apercu extrait @ 0 in vue;

builtin::hex::core::add_virtual_file("source/paquet.bin", source);
builtin::hex::core::add_virtual_file("export/apercu.bin", extrait);
builtin::hex::core::add_virtual_file("export/donnees.bin", extrait.donnees);
