#pragma filename *.hfm
#pragma description Présenter un relevé de température selon la version du capteur
enum Version : u8 { SerieA = 1, SerieB = 2 };
struct Releve {
    char signature[2];
    Version version;
    le s16 dixiemes [[comment("Dixièmes de degré Celsius")]];
};
Releve capteur @ 0;
if (builtin::std::core::is_valid_enum(capteur.version)) {
    str serie = builtin::std::core::formatted_value(capteur.version);
    builtin::std::core::set_display_name(capteur, builtin::std::format("Capteur · {}", serie));
}
builtin::std::core::insert_pattern(capteur.dixiemes);
str titre = builtin::std::format("Température · {:.1f} °C", dixiemes / 10.0);
builtin::std::core::set_display_name(dixiemes, titre);
builtin::std::core::set_pattern_comment(dixiemes, "Copie du champ capteur.dixiemes");
builtin::std::core::set_pattern_color(dixiemes, 0x96D275);
builtin::std::print("{}", titre);
builtin::std::print("Champs du relevé · {}", builtin::std::core::member_count(capteur));
