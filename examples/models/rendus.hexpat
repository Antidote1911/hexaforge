// Un pourcentage, une couleur RVBA puis 4096 octets de données.
// Essai avec examples/models/rendus.bin et le menu Rendu… de Structure.
u8 charge @ 0;
u8 teinte[4] @ 1;
u8 donnees[4096] @ 5;
