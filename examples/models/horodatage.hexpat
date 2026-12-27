#pragma description Horodatage Unix en secondes et date du relevé
le s64 instant @ 0;
auto utc = builtin::std::time::to_utc(instant);
auto ici = builtin::std::time::to_local(instant);
str masque = "%Y-%m-%d %H:%M:%S";
builtin::std::print("Heure UTC     {}", builtin::std::time::format(masque, utc));
builtin::std::print("Heure locale  {}", builtin::std::time::format(masque, ici));
builtin::std::print("Secondes Unix {}", builtin::std::time::to_epoch(ici));
