#pragma MIME image/bmp
#pragma magic [42 4D] @ 0
// En-tête BMP et début de l’en-tête DIB
#pragma endian little

struct Entete {
    char signature[2];
    u32 taille;
    u16 reserve1;
    u16 reserve2;
    u32 pixels;
};

struct Dimensions {
    u32 taille;
    s32 largeur;
    s32 hauteur;
    u16 plans;
    u16 profondeur;
};

Entete fichier @ 0x00;
Dimensions image @ 0x0E;
