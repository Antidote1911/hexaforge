/// La table occupe cinq octets. Les données commencent à l’octet 8.
#pragma endian little

struct Station {
    be u96 identifiant;
    char nom[4];
};

Station *station : be u16 @ 0 [[name("Station"), color("5CB8A3")]];
u8 nombre @ $;
s16 *mesures[nombre] : u16 @ $ [[comment("Dixièmes de degré")]];
builtin::std::print("Station {:X} · {} mesures", station.identifiant, nombre);
