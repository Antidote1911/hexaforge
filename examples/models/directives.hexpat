// Exécuter sur les octets 41 00 42 00 00 00 12 AB 07.
#pragma endian big
#pragma encoding UTF-16LE
#pragma array_limit 16
#pragma pattern_limit 32
#pragma eval_depth 12
#pragma loop_limit 8

bitfield Etat {
    mode : 4;
    niveau : 5;
} [[bitfield_order(1, 16)]];

char nom[] @ 0;
Etat etat @ $;
u8 version @ $;
builtin::std::print("Mode {} · niveau {} · version {}", etat.mode, etat.niveau, version);
