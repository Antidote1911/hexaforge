// Ouvrir mesures.json et appliquer ce modèle à tout le document.
padding brut[builtin::std::mem::size()] @ 0 [[hidden]];
builtin::hex::dec::Json<brut> station @ 0 [[name("Relevé de la station"), color("72D3B7")]];
builtin::std::print("{} · {} · série {}", builtin::hex::prv::get_information("file_name"), station.capteur, station.etat.id);
builtin::std::print("Troisième mesure = {}", station.mesures[2]);
