#pragma filename *.hfm
#pragma description Rechercher la signature HF et lire la température du capteur
u8 donnees[5] @ 0;
auto base = builtin::std::mem::base_address();
auto fin = base + builtin::std::mem::size();
auto pos = builtin::std::mem::find_sequence_in_range(0, base, fin, 0x48, 0x46);
if (pos == -1) { builtin::std::error("Signature HF absente"); }
str code = builtin::std::mem::read_string(pos, 2);
auto valeur = builtin::std::mem::read_signed(pos + 3, 2, 2);
builtin::std::print("{} à 0x{:X} · {:.1f} °C", code, pos, valeur / 10.0);
auto zone = builtin::hex::core::get_selection();
if (zone != u128(-1)) {
    builtin::std::print("Sélection à 0x{:X} · {} octets", zone >> 64, u64(zone));
}
