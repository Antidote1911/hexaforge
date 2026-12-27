#pragma endian little
// Relevé de la station HF
u8 signature[2] @ 0;
u8 version @ 2;
s16 mesure @ 3;
builtin::std::print("Température · {:.1f} °C", mesure / 10.0);
