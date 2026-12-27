#include <stdint.h>

struct Capteur{uint32_t id;float valeur;bool actif;};
float moyenne(const Capteur* capteurs,int nombre){float somme=0;int actifs=0;for(int i=0;i<nombre;i++){if(capteurs[i].actif){somme+=capteurs[i].valeur;actifs++;}}return actifs?somme/actifs:0;}
