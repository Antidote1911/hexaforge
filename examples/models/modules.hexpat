#pragma endian little
import modules.station as Meteo;

Meteo::Site *site : be u16 @ 0;
u8 nombre @ $;
Meteo::Serie<s16, 3> *releve : u16 @ $;
builtin::std::print("Station {:X} · {} octets · dernière mesure {}", site.identifiant, sizeof(releve), releve.valeurs[2]);
