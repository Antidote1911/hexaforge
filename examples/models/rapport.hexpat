#pragma filename *.hfm
#pragma description Produire une fiche de mesure dans un fichier virtuel
char signature[2] @ 0;
u8 version @ 2;
le s16 temperature @ 3;
builtin::std::file::create_directories("export");
auto f = builtin::std::file::open("export/mesure.txt", 3);
builtin::std::file::write(f, "Capteur HF\n");
str mesure = builtin::std::format("Mesure {:.1f} °C\n", temperature / 10.0);
builtin::std::file::write(f, mesure);
builtin::std::file::flush(f);
auto taille = builtin::std::file::size(f);
builtin::std::file::seek(f, 0);
str apercu = builtin::std::file::read(f, taille);
builtin::std::file::close(f);
builtin::std::print("export/mesure.txt · {} octets", taille);
builtin::std::print("{}", apercu);
