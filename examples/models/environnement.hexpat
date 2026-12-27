// Définissez "nombre" (entier) et "lot" (texte) dans Environnement…
u32 nombre = builtin::std::env("nombre");
builtin::std::print("Lot {} · {} mesures", builtin::std::env("lot"), nombre);
if (nombre > 16) {
    builtin::std::error("Limite de 16 mesures dépassée");
}
u8 mesures[nombre] @ 0;
