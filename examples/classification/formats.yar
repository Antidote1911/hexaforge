// Exemples de classement de fichiers multimédias pour HexaForge.
rule Bitmap_BMP : image {
    meta:
        description = "Bitmap Windows avec un en-tête d’au moins 14 octets"
    strings:
        $signature = { 42 4D }
    condition:
        filesize >= 14 and $signature at 0
}

rule Audio_WAVE : audio {
    meta:
        description = "Conteneur RIFF de type WAVE"
    strings:
        $conteneur = "RIFF"
        $type = "WAVE"
        $format = "fmt "
        $donnees = "data"
    condition:
        $conteneur at 0 and $type at 8 and any of ($format, $donnees)
}

rule Image_PNG : image {
    meta:
        description = "Image PNG avec bloc d’en-tête"
    strings:
        $signature = { 89 50 4E 47 0D 0A 1A 0A }
        $entete = "IHDR"
    condition:
        $signature at 0 and $entete at 12
}
