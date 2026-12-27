#pragma description Lire une table de caractères et vérifier le retour aux octets du message
u8 message[5] @ 0;
str table = "FE=C\n00=a\n7F=f\n81FF=é";
str texte = builtin::hex::dec::decode(message, table);
auto brut = builtin::hex::dec::encode(texte, table);
auto id = builtin::std::mem::create_section("Message réencodé");
builtin::std::mem::copy_value_to_section(brut, id, 0);
auto crc = builtin::std::hash::crc32(brut, 0xFFFFFFFF, 0x04C11DB7, 0xFFFFFFFF, true, true);
builtin::std::print("Message · {} · {} octets", texte, builtin::std::string::length(brut));
builtin::std::print("CRC-32 · {:X}", crc);
builtin::std::print("Symbole · {}", builtin::hex::dec::demangle("_ZN7atelier5totalEii"));
