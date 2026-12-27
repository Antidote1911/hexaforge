// Appliquer à mesures.json.zlib. Le document d’origine reste compressé.
padding bloc[builtin::std::mem::size()] @ 0 [[name("Relevé compressé")]];
auto id = builtin::std::mem::create_section("Relevé JSON");
auto lus = builtin::hex::dec::zlib_decompress(bloc, id, 15, 4096);
auto taille = builtin::std::mem::get_section_size(id);
padding donnees[taille] @ 0 in id;
builtin::hex::dec::Json<donnees> station @ 0 in id;
builtin::hex::core::add_virtual_file("mesures.json", donnees);
builtin::std::print("{} octets lus · {} octets produits", lus, taille);
builtin::std::print("Capteur {} · mesure {}", station.capteur, station.mesures[2]);
