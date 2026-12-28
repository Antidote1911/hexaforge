// Only UI labels are translated. An absent entry uses the French source.
pub(super) fn translate(source: &str) -> &str {
    match source {
        "Effacer un fichier par réécriture…" => "Overwrite and delete a file…",
        "Effacer un fichier par réécriture" => "Overwrite and delete a file",
        "Choisir un fichier à effacer" => "Choose a file to erase",
        "Le fichier a changé. Vérifiez à nouveau la sélection." => {
            "The file has changed. Check the selection again."
        }
        "Choisissez un fichier ordinaire modifiable, sans lien ni autre nom sur le disque." => {
            "Choose a writable regular file with no symbolic or hard links."
        }
        "Utilisez un chemin absolu lisible, sans caractère de contrôle." => {
            "Use a readable absolute path without control characters."
        }
        "Le nom saisi ne correspond pas au fichier." => {
            "The name you entered does not match the file."
        }
        "Échec de l’effacement. Le contenu peut être partiellement ou entièrement réécrit." => {
            "Erasure failed. Some or all of the contents may have been overwritten."
        }
        "La relecture a trouvé des octets non nuls. Le fichier est conservé." => {
            "Verification found nonzero bytes. The file has been kept."
        }
        "Impossible de verrouiller ce fichier pour une utilisation exclusive." => {
            "Unable to lock the file for exclusive use."
        }
        "Entrée conservée dans" => "Entry kept in",
        "Fermez d’abord tous les onglets qui utilisent ce fichier." => {
            "First close every tab using this file."
        }
        "Fichier réécrit et supprimé." => "File overwritten and deleted.",
        "Opération irréversible, sans passage par la corbeille." => {
            "This action is irreversible and bypasses the trash."
        }
        "Sur SSD ou avec des instantanés, des copies peuvent subsister. Les sauvegardes restent intactes." => {
            "Copies may remain on SSDs or in snapshots. Backups are unaffected."
        }
        "Réécriture et suppression en cours. Attendez la fin de l’opération." => {
            "Overwriting and deleting. Wait for the operation to finish."
        }
        "Vérification du fichier…" => "Checking the file…",
        "Recopiez le nom du fichier, extension comprise, pour confirmer." => {
            "Type the file name, including the extension, to confirm."
        }
        "Effacer définitivement" => "Erase permanently",
        "Chemin absolu du fichier à effacer" => "Absolute path of the file to erase",
        "Mode rapide, sans relecture" => "Quick mode, skip verification",
        "Vérifier le fichier…" => "Check file…",
        "Écriture de zéros, synchronisation puis suppression." => {
            "Write zeros, sync, then delete."
        }
        "Écriture de zéros, synchronisation, relecture puis suppression." => {
            "Write zeros, sync, verify, then delete."
        }
        "Gérer les extensions…" => "Manage extensions…",
        "Gérer les extensions et scripts .NET" => "Manage extensions and .NET scripts",
        "Gestion des extensions" => "Extension manager",
        "Aucun module Rust actif. Utilisez Gérer les extensions pour en activer un." => {
            "No Rust modules active. Open Manage extensions to enable one."
        }
        "Modules au démarrage" => "Startup modules",
        "Scripts .NET" => ".NET scripts",
        "Extensions de la session" => "Session extensions",
        "Les changements s’appliquent à cette session et aux prochains démarrages du profil." => {
            "Changes apply to this session and future starts with this profile."
        }
        "Réglages indisponibles en mode de secours." => "Settings unavailable in safe mode.",
        "Ouvrir les outils" => "Open tools",
        "Activer le module Rust intégré" => "Enable the built-in Rust module",
        "Fonction expérimentale · Paires d’octets fréquentes" => {
            "Experimental feature · Frequent byte pairs"
        }
        "Cette vue classe les 16 paires consécutives les plus fréquentes dans les données sélectionnées." => {
            "Rank the 16 most frequent pairs of consecutive bytes in the selected data."
        }
        "Paires d’octets fréquentes" => "Frequent byte pairs",
        "Les 16 paires consécutives les plus fréquentes, avec chevauchements. Les égalités sont départagées par ordre des octets." => {
            "The 16 most frequent consecutive byte pairs, including overlaps. Ties are sorted by byte value."
        }
        "Chargeur actif" => "Loader enabled",
        "Chargeur désactivé" => "Loader disabled",
        "Activer le chargeur de scripts .NET" => "Enable the .NET script loader",
        "Chaque lancement exige votre confirmation. Aucun script ne démarre à l’ouverture du profil." => {
            "Each run needs your confirmation. Opening this profile starts no scripts."
        }
        "Les programmes peuvent accéder aux fichiers et au réseau avec les droits de votre session." => {
            "Programs may access files and the network with your session permissions."
        }
        "Arrêtez le script avant de modifier les modules." => {
            "Stop the script before changing modules."
        }
        "Programme console .NET" => ".NET console application",
        "Exécutez uniquement du code de confiance. Le script et ses dépendances ont les droits de votre session." => {
            "Run trusted code only. The script and its dependencies run with your session permissions."
        }
        "Le script s’exécute dans son propre dossier. HexaForge ne lui transmet aucun document." => {
            "The script runs in its own directory. HexaForge does not send it any documents."
        }
        "Confirmer le lancement" => "Confirm launch",
        "Chemin de la DLL de l’application" => "Path to application DLL",
        "Choisir un script .NET" => "Select a .NET script",
        "Interactif" => "Interactive",
        "Arrière-plan" => "Background",
        "Vérifier le programme…" => "Review program…",
        "Fermer l’entrée" => "Close input",
        "Le programme reçoit --background, sans entrée standard. Il continue si vous fermez cette fenêtre." => {
            "The program receives --background with no standard input. It keeps running if you close this window."
        }
        "Envoyez une ligne à la fois. Fermer cette fenêtre arrête la session interactive." => {
            "Send one line at a time. Closing this window stops the interactive session."
        }
        "Texte à envoyer" => "Text to send",
        "Sortie · 64 Kio par flux" => "Output · 64 KiB per stream",
        "Script en arrière-plan" => "Background script",
        "Session interactive" => "Interactive session",
        "Script .NET" => ".NET script",
        "Script arrêté" => "Script stopped",
        "Le script a échoué" => "Script failed",
        "Entrée fermée" => "Input closed",
        "Entrée indisponible ou file pleine." => "Input unavailable or queue full.",
        "Saisissez une seule ligne de 4 096 octets au maximum." => {
            "Enter one line of up to 4,096 bytes."
        }
        "Script terminé" => "Script finished",
        "Sélectionnez un programme console .NET au format .dll." => {
            "Select a .NET console application in .dll format."
        }
        "Exécutable dotnet introuvable." => "Could not find the dotnet executable.",
        "Le programme ou sa configuration a changé. Vérifiez à nouveau les fichiers." => {
            "The application or its configuration changed. Review the files again."
        }
        "Source par commandes" => "Command source",
        "Source par commandes…" => "Command source…",
        "Lecture par commandes" => "Reading via commands",
        "Écriture par commandes" => "Writing via commands",
        "Écriture vérifiée par relecture" => "Write verified by reading back",
        "Copie chargée · aucune commande ne sera exécutée automatiquement." => {
            "Copy loaded · no command will run automatically."
        }
        "Copie locale de la source" => "Local copy of the source",
        "Vérifier l’envoi…" => "Review changes…",
        "Ouvrir une nouvelle source" => "Open a new source",
        "Utilisez des programmes de confiance. Ils s’exécutent avec vos droits. Aucune commande n’est mémorisée au redémarrage." => {
            "Use trusted programs. They run with your permissions. Commands are forgotten on restart."
        }
        "Programme commun" => "Shared program",
        "Facultatif · exécutable et arguments communs" => {
            "Optional · executable and shared arguments"
        }
        "Chaque ligne complète le programme commun ou contient une commande entière." => {
            "Each line appends to the shared program or provides a full command."
        }
        "Exemple de commandes" => "Sample commands",
        "Facultatif · laissez les trois lignes vides pour une source en lecture seule." => {
            "Optional · leave all three fields blank for a read-only source."
        }
        "{address} et {size} sont en octets décimaux. Lecture sur la sortie standard, écriture sur l’entrée standard. Limite de 64 Mio." => {
            "{address} and {size} are decimal byte counts. Read from standard output and write to standard input. Limit of 64 MiB."
        }
        "Vérifier les commandes…" => "Review commands…",
        "Taille modifiable" => "Resizable",
        "Taille fixe" => "Fixed size",
        "Redimensionnement" => "Resize",
        "Sauvegarde" => "Save",
        "Onglet ou données modifiés. Vérifiez à nouveau l’envoi." => {
            "Tab or data changed. Review the submission again."
        }
        "La source sera relue avant et après l’envoi. Une erreur peut laisser des écritures partielles. Annuler dans l’éditeur ne les retire pas." => {
            "The source will be checked before and after sending. An error can leave partial writes that cannot be undone in the editor."
        }
        "L’ouverture lance uniquement les commandes de taille et de lecture. Ctrl+S permet de vérifier un futur envoi." => {
            "Opening runs only the size and read commands. Press Ctrl+S to review a future write."
        }
        "Confirmer l’écriture" => "Confirm write",
        "Lire dans un nouvel onglet" => "Read into a new tab",
        "Sous Linux, la lecture du périphérique doit être autorisée pour la session. Le propriétaire, les groupes et les ACL peuvent l’autoriser sans droits root." => {
            "On Linux the current session needs read access to the device. Ownership, groups or ACLs can grant it without root privileges."
        }
        "Sous Windows, la lecture directe d’un disque physique exige les droits administrateur. Les partitions sont lues via ce même disque." => {
            "On Windows, raw disk access requires administrator privileges. Partitions are read through the same physical disk."
        }
        "L’ouverture directe des disques n’est pas disponible sur ce système." => {
            "Direct disk access is unavailable on this system."
        }
        "Dans 010 Editor, l’option File → Special → Restart as Administrator permet de demander un redémarrage avec privilèges lorsqu’elle est disponible." => {
            "In 010 Editor, File → Special → Restart as Administrator requests an elevated restart where available."
        }
        "Session · root" => "Session · root",
        "Session · utilisateur" => "Session · user",
        "Session · droits élevés" => "Session · elevated",
        "Session · droits inconnus" => "Session · unknown privileges",
        "Droits d’accès" => "Access rights",
        "Support indisponible" => "Device unavailable",
        "HexaForge conserve les droits de la session et n’écrit jamais sur les supports physiques." => {
            "HexaForge retains the current privileges and never writes to raw devices."
        }
        "Le système ne retrouve pas ce support ou son identité a changé. Actualisez la liste." => {
            "The device was removed or its identity changed. Refresh the list."
        }
        "La session ne permet pas cette lecture. Consultez les droits d’accès ou ouvrez une image autorisée." => {
            "The session cannot read this drive. Review access rights or open an authorized image."
        }
        "La proposition reste en mémoire jusqu’à votre décision." => {
            "The proposal stays in memory until you decide."
        }
        "Interface locale…" => "Local interface…",
        "Interface locale" => "Local interface",
        "La réception de modèles écoute uniquement sur cet ordinateur après activation. Aucun document n’est transmis." => {
            "After activation, the model inbox listens only on this computer. No document is transmitted."
        }
        "Interface arrêtée · accès révoqué" => "Interface stopped · access revoked",
        "Interface arrêtée" => "Interface stopped",
        "Modèle ouvert sans exécution. Vérifiez le texte avant F5." => {
            "Model opened without running it. Review the text before pressing F5."
        }
        "Réception de modèles" => "Model inbox",
        "Copier la connexion" => "Copy connection",
        "Port et jeton copiés. Transmettez-les uniquement au client local choisi." => {
            "Port and token copied. Share them only with your chosen local client."
        }
        "Désactivée" => "Disabled",
        "Activer pour cette session" => "Enable for this session",
        "Cette interface reçoit du texte sur cet ordinateur. Elle ne donne accès à aucun onglet et ne lance aucun modèle." => {
            "This interface receives text on this computer. It cannot access tabs or run models."
        }
        "Fermer cette fenêtre coupe l’écoute, invalide le jeton et supprime la proposition en attente." => {
            "Closing this window stops the listener, revokes the token and discards the pending proposal."
        }
        "Découvrir les commandes" => "Discover commands",
        "Proposer un modèle Pattern" => "Submit a Pattern model",
        "Requêtes de la session" => "Session requests",
        "Propositions reçues" => "Proposals received",
        "En attente d’un modèle…" => "Waiting for a model…",
        "Texte à vérifier" => "Text to review",
        "Ouvrir sans exécuter" => "Open without running",
        "Proposition refusée" => "Proposal declined",
        "Console série" => "Serial console",
        "Console série…" => "Serial console…",
        "Port fermé" => "Port closed",
        "Port série déconnecté" => "Serial port disconnected",
        "Port fermé ou message hors limites" => "Port closed or message size out of range",
        "Configuration série incorrecte" => "Invalid serial settings",
        "Avec 5 bits de données, choisissez 1 ou 1,5 bit d’arrêt. Avec 6 à 8 bits, choisissez 1 ou 2." => {
            "Choose 1 or 1.5 stop bits for 5 data bits, or 1 or 2 for 6 to 8 data bits."
        }
        "Réception série" => "Serial input",
        "Émission série bloquée. Vérifiez le port et le contrôle CTS." => {
            "Serial output stalled. Check the port and CTS flow control."
        }
        "File d’émission pleine ou port fermé" => "Output queue full or port closed",
        "Ports détectés" => "Ports detected",
        "Choisissez un port série local dans /dev." => "Choose a local serial port under /dev.",
        "Périphérique série attendu" => "Expected a serial device",
        "Le pilote a refusé les paramètres série" => "The driver rejected the serial settings",
        "Nom de port COM attendu" => "Enter a COM port name",
        "Réception ouverte en lecture seule" => "Received bytes opened read-only",
        "Connecté" => "Connected",
        "Fermeture…" => "Closing…",
        "Boucle locale · aucun périphérique ouvert" => "Local loopback · no device open",
        "L’ouverture du port peut réinitialiser l’appareil." => {
            "Opening the port may reset the device."
        }
        "Boucle locale" => "Local loopback",
        "Détecter les ports" => "Detect ports",
        "Déconnecter" => "Disconnect",
        "Connecter" => "Connect",
        "Débit" => "Baud rate",
        "Parité" => "Parity",
        "Paire" => "Even",
        "Impaire" => "Odd",
        "Marque" => "Mark",
        "Espace" => "Space",
        "Arrêt" => "Stop",
        "Défilement auto" => "Auto-scroll",
        "Ouvrir la réception" => "Open received bytes",
        "Début de l’historique retiré" => "Oldest entries discarded",
        "Les octets reçus (RX) et envoyés (TX) apparaissent ici." => {
            "Received (RX) and transmitted (TX) bytes appear here."
        }
        "Message attendu entre 1 et 4 096 octets" => "Enter a message between 1 and 4,096 bytes",
        "Connectez un port ou choisissez la boucle locale pour essayer la console." => {
            "Connect a port or choose local loopback to try the console."
        }
        "Saisie hex" => "Hex input",
        "Fin de ligne" => "Line ending",
        "Message UTF-8" => "UTF-8 message",
        "Envoyer" => "Send",
        "Adresse HTTP ou HTTPS complète attendue, sans identifiant ni espace." => {
            "Enter a full HTTP or HTTPS address without credentials or spaces."
        }
        "Commande trop longue ou caractère invisible interdit." => {
            "The command is too long or contains an invisible character."
        }
        "Fermez les guillemets avant de continuer." => "Close the quotation marks to continue.",
        "Un exécutable et 256 arguments au maximum sont attendus." => {
            "Enter a program and up to 256 arguments."
        }
        "Exécutable introuvable. Indiquez un chemin absolu ou un nom présent dans PATH." => {
            "Executable not found. Enter an absolute path or a name in PATH."
        }
        "Chemin de programme illisible." => "Unreadable program path.",
        "L’exécutable a changé. Vérifiez à nouveau la commande." => {
            "The executable has changed. Check the command again."
        }
        "ADRESSE TRANSMISE AU NAVIGATEUR" => "ADDRESS SENT TO THE BROWSER",
        "Connexion HTTP non chiffrée" => "Unencrypted HTTP connection",
        "Le navigateur utilisera ses propres réglages réseau." => {
            "The browser will use its own network settings."
        }
        "EXÉCUTABLE" => "EXECUTABLE",
        "ARGUMENTS" => "ARGUMENTS",
        "Ce programme s’exécute avec vos droits. Vérifiez son chemin et ses arguments." => {
            "This program runs with your permissions. Check its path and arguments."
        }
        "Lancer le programme" => "Run program",
        "Activez les services en ligne pour ouvrir une adresse dans le navigateur." => {
            "Enable online services to open an address in your browser."
        }
        "Saisissez une adresse HTTP ou HTTPS. Entrée affiche l’adresse à confirmer." => {
            "Enter an HTTP or HTTPS address. Press Enter to review it."
        }
        "Entourez les arguments contenant des espaces de guillemets. Entrée affiche la commande à confirmer. Aucune expansion par un shell." => {
            "Quote arguments containing spaces. Press Enter to review the command. No shell expansion."
        }
        "Vérifier" => "Review",
        "Navigateur" => "Browser",
        "Après confirmation, le navigateur reçoit uniquement l’adresse affichée dans la palette." => {
            "After confirmation, only the address shown in the palette is sent to the browser."
        }
        "Autorisation d’appel natif" => "Native call permission",
        "Autoriser les appels à cette bibliothèque ?" => "Allow calls to this library?",
        "Seules les fonctions ZSTD_versionNumber et ZSTD_compressBound intégrées à HexaForge sont accessibles. Aucun fichier de bibliothèque ne sera ouvert." => {
            "Only the built-in ZSTD_versionNumber and ZSTD_compressBound functions are available. No library file will be opened."
        }
        "Mémoriser pour cette version du modèle et cette bibliothèque" => {
            "Remember for this version of the template and this library"
        }
        "Autoriser les appels" => "Allow calls",
        "Autoriser la lecture d’un fichier inclus ?" => "Allow reading an included file?",
        "Autoriser cette lecture" => "Allow this read",
        "FICHIER À LIRE" => "FILE TO READ",
        "Autorisation de lecture" => "Read permission",
        "Autorisation d’écriture" => "Write permission",
        "Écrire dans un autre onglet ?" => "Write to another tab?",
        "MODÈLE EN COURS" => "CURRENT TEMPLATE",
        "Modèle sans chemin" => "Unsaved template",
        "ONGLET DE DESTINATION" => "DESTINATION TAB",
        "TEXTE PROPOSÉ · UTF-8" => "PROPOSED TEXT · UTF-8",
        "Le texte remplace les octets au curseur. L’édition est annulable et ne sauvegarde pas le fichier." => {
            "The text overwrites bytes at the cursor. You can undo this edit. The file stays unsaved."
        }
        "Une autorisation mémorisée applique les prochaines écritures manuelles sans confirmation." => {
            "Remembering this permission allows future manual writes without confirmation."
        }
        "Autoriser cette écriture" => "Allow this write",
        "Autorisations des modèles…" => "Template permissions…",
        "Autorisations des modèles" => "Template permissions",
        "Un refus global prime sur toutes les décisions individuelles." => {
            "Global denials override individual decisions."
        }
        "Refuser les lectures externes" => "Deny external reads",
        "Refuser les écritures externes" => "Deny external writes",
        "Refuser les appels natifs" => "Deny native calls",
        "Les appels natifs se limitent à deux fonctions Zstandard intégrées à HexaForge." => {
            "Native calls are limited to two Zstandard functions built into HexaForge."
        }
        "Décisions individuelles" => "Individual decisions",
        "Tout révoquer" => "Revoke all",
        "Chaque décision vaut pour cette version du code et cette destination. Demander efface la décision à la validation." => {
            "Each decision applies to this code version and destination. Apply Ask to clear a decision."
        }
        "Aucune décision enregistrée" => "No saved decisions",
        "Bibliothèque native" => "Native library",
        "Demander" => "Ask",
        "Révoquer" => "Revoke",
        "Autoriser" => "Allow",
        "Refuser" => "Deny",
        "Mémoriser pour cette version du modèle et ce fichier" => {
            "Remember for this version of the template and this file"
        }
        "Par défaut, cette décision vaut pour une seule lecture. Échap annule sans la mémoriser." => {
            "By default this decision applies to one read. Escape cancels without remembering."
        }
        "Architecture JSON…" => "JSON architecture…",
        "Charger une architecture JSON" => "Load a JSON architecture",
        "Description JSON" => "JSON description",
        "Chemin de la description" => "Description path",
        "règles JSON" => "JSON rules",
        "Revenir aux architectures intégrées" => "Return to built-in architectures",
        "Charger" => "Load",
        "Wikipédia" => "Wikipedia",
        "Wikipédia…" => "Wikipedia…",
        "Une recherche transmet le titre saisi à l’édition de Wikipédia choisie. Aucun contenu de l’éditeur n’est joint." => {
            "Searching sends the entered title to the selected Wikipedia edition. No editor content is attached."
        }
        "Édition inconnue" => "Unknown edition",
        "Saisissez un seul titre d’article, sans section, de 255 octets maximum." => {
            "Enter a single article title without a section, up to 255 bytes."
        }
        "Réponse de Wikipédia non reconnue" => "Unrecognized Wikipedia response",
        "Aucun article pour ce titre. Vérifiez le titre et la langue." => {
            "No article found. Check the title and language."
        }
        "Wikipédia a refusé cette recherche." => "Wikipedia rejected this search.",
        "Extrait de Wikipédia" => "Wikipedia excerpt",
        "contributeurs de Wikipédia" => "Wikipedia contributors",
        "Définition sur Wikipédia" => "Wikipedia definition",
        "Titre de l’article" => "Article title",
        "Seul le titre saisi sera envoyé" => "Only the title you enter will be sent",
        "Recherche dans Wikipédia…" => "Searching Wikipedia…",
        "Lire l’article" => "Read article",
        "Copier avec la source" => "Copy with source",
        "Aucune introduction disponible. L’article complet reste accessible dans le navigateur." => {
            "No introduction available. You can still read the full article in the browser."
        }
        "Choisissez la langue de l’article et saisissez son titre, par exemple « Hexadécimal ». Validez avec Entrée." => {
            "Choose the language and enter an article title such as “Hexadecimal”. Press Enter to search."
        }
        "Grec" => "Greek",
        "Russe" => "Russian",
        "Ukrainien" => "Ukrainian",
        "Arabe" => "Arabic",
        "Chinois" => "Chinese",
        "Japonais" => "Japanese",
        "Coréen" => "Korean",
        "Requêtes HTTP et TCP…" => "HTTP and TCP requests…",
        "Requêtes HTTP et TCP" => "HTTP and TCP requests",
        "Seul un envoi manuel transmet les données choisies. Le serveur TCP accepte une connexion locale par démarrage." => {
            "Only a manual send transmits the selected data. The TCP server accepts one local connection per start."
        }
        "Client TCP" => "TCP client",
        "Serveur TCP" => "TCP server",
        "Services en ligne désactivés" => "Online services disabled",
        "Aucun proxy valide dans les variables d’environnement" => {
            "No valid proxy in environment variables"
        }
        "Délai de connexion dépassé" => "Connection timed out",
        "Hôte introuvable" => "Host not found",
        "Connexion refusée par le proxy" => "Proxy refused connection",
        "Connexion impossible. Vérifiez le réseau, le proxy et les certificats." => {
            "Connection failed. Check your network, proxy and certificates."
        }
        "Adresse HTTP ou HTTPS attendue, sans identifiant ni fragment." => {
            "Enter an HTTP or HTTPS address without credentials or a fragment."
        }
        "Adresse distante" => "Remote address",
        "Aperçu limité aux 4 096 premiers octets." => "Preview limited to the first 4,096 bytes.",
        "Boucle locale uniquement. Le port 0 attribue un port libre pour une connexion." => {
            "Loopback only. Port 0 picks a free port for one connection."
        }
        "Choisissez entre 1 octet et 1 Mio." => "Choose between 1 byte and 1 MiB.",
        "Connexion directe à une adresse IP. Les données TCP circulent en clair." => {
            "Direct connection to an IP address. TCP data is sent in clear text."
        }
        "Connexion en cours…" => "Connecting…",
        "Connexion fermée par le correspondant." => "Connection closed by peer.",
        "Connexion indisponible" => "Connection unavailable",
        "Copie ouverte en lecture seule" => "Copy opened read-only",
        "Copier depuis un onglet" => "Copy from a tab",
        "Délai d’envoi dépassé" => "Send timed out",
        "Démarrer le serveur" => "Start server",
        "EN-TÊTES · UN PAR LIGNE" => "HEADERS · ONE PER LINE",
        "En-tête incorrect à la ligne" => "Invalid header on line",
        "En-tête réservé au transport" => "Header managed by the transport",
        "Saisie limitée à 64 Kio." => "Input is limited to 64 KiB.",
        "En-têtes limités à 16 Kio." => "Headers are limited to 16 KiB.",
        "Envoi" => "Sent",
        "Envoi en cours…" => "Sending…",
        "Envoi interrompu. Seuls les octets écrits figurent dans l’historique." => {
            "Send interrupted. History shows only the bytes written."
        }
        "Envoi limité à 1 Mio." => "Send limit is 1 MiB.",
        "HISTORIQUE TCP" => "TCP HISTORY",
        "HTTP transmet les en-têtes et le corps en clair." => {
            "HTTP sends headers and body in clear text."
        }
        "Heure UTC · sens · octets · aperçu par bloc lu ou envoyé" => {
            "UTC time · direction · bytes · preview of each block read or sent"
        }
        "Indiquez une adresse IP." => "Enter an IP address.",
        "La réponse dépasse 8 Mio." => "Response exceeds 8 MiB.",
        "Le port distant doit être supérieur à zéro." => {
            "The remote port must be greater than zero."
        }
        "Le serveur de test écoute uniquement sur la boucle locale." => {
            "The test server only listens on loopback."
        }
        "Lecture de la réponse interrompue." => "Response interrupted.",
        "Les redirections ne sont pas suivies. Réponse limitée à 8 Mio." => {
            "Redirects are not followed. The response is limited to 8 MiB."
        }
        "Requête en cours…" => "Request in progress…",
        "Reçu" => "Received",
        "RÉPONSE" => "RESPONSE",
        "Sélection vide" => "Empty selection",
        "Un double-clic ouvre une copie indépendante du bloc." => {
            "Double-click to open an independent copy of the block."
        }
        "Utiliser le serveur local" => "Use local server",
        "Réception UDP…" => "Receive UDP…",
        "Réception UDP" => "Receive UDP",
        "Fichiers distants" => "Remote files",
        "OpenSSH reçoit l’hôte, le compte et le chemin choisis. Sa configuration est indépendante du proxy HTTP." => {
            "OpenSSH receives the chosen host, account and path. Its settings are independent of the HTTP proxy."
        }
        "L’écoute ouvre le port choisi jusqu’à l’arrêt ou la fermeture de la fenêtre. Aucune réponse n’est envoyée." => {
            "Listening opens the chosen port until you stop or close the window. No reply is sent."
        }
        "Réception UDP interrompue" => "UDP reception interrupted",
        "Indiquez une adresse IP locale." => "Enter a local IP address.",
        "Choisissez une interface précise ou l’adresse de bouclage." => {
            "Choose a specific interface or the loopback address."
        }
        "Port de 0 à 65 535 attendu" => "Expected a port from 0 to 65,535",
        "Confirmez l’écoute sur cette interface réseau." => {
            "Confirm listening on this network interface."
        }
        "Datagramme ouvert en lecture seule" => "Datagram opened read-only",
        "Datagrammes UDP" => "UDP datagrams",
        "En écoute" => "Listening",
        "Écoute arrêtée" => "Stopped",
        "Adresse locale" => "Local address",
        "Accepter les messages d’autres machines sur cette interface" => {
            "Accept messages from other machines on this interface"
        }
        "Port 0 pour un port automatique. L’adresse 127.0.0.1 limite la réception à cette machine." => {
            "Port 0 chooses a port automatically. Address 127.0.0.1 limits reception to this computer."
        }
        "Réception seule. La fermeture de cette fenêtre arrête l’écoute et vide la liste." => {
            "Receive only. Closing this window stops reception and clears the list."
        }
        "Effacer la liste" => "Clear list",
        "Suivre les derniers messages" => "Follow latest messages",
        "Historique limité aux 512 derniers messages et à 8 Mio." => {
            "History is limited to the last 512 messages and 8 MiB."
        }
        "Réception UTC" => "Received UTC",
        "Expéditeur" => "Sender",
        "Datagramme vide" => "Empty datagram",
        "Sélectionnez un datagramme pour voir ses premiers octets. Un double-clic ouvre une copie indépendante." => {
            "Select a datagram to preview its first bytes. Double-click to open an independent copy."
        }
        "La connexion suit la configuration SSH de votre système. Le proxy HTTP de l’application ne s’applique pas." => {
            "Connections follow your system’s SSH configuration. The application’s HTTP proxy does not apply."
        }
        "Lecture du dossier…" => "Reading directory…",
        "Fichier distant SSH / SFTP" => "Remote file over SSH / SFTP",
        "Fichier distant SSH / SFTP…" => "Remote file over SSH / SFTP…",
        "Fichier distant" => "Remote file",
        "Copie distante ouverte en lecture seule" => "Remote copy opened read-only",
        "Lecture seule · 512 Mio maximum" => "Read-only · Up to 512 MiB",
        "Réglages des services…" => "Service settings…",
        "OpenSSH utilise les hôtes déjà vérifiés et votre authentification habituelle sans invite de mot de passe." => {
            "OpenSSH uses previously verified hosts and your existing authentication without a password prompt."
        }
        "Parcourir en SFTP" => "Browse with SFTP",
        "Lecture SSH directe" => "Direct SSH read",
        "Hôte" => "Host",
        "Serveur ou alias" => "Server or alias",
        "Utilisateur" => "User",
        "Port" => "Port",
        "Auto" => "Auto",
        "Dossier" => "Folder",
        "Parcourir" => "Browse",
        "Lecture distante" => "Remote read",
        "Indiquez le chemin exact sur un serveur POSIX. Seul le fichier choisi sera lu. Les liens symboliques sont refusés." => {
            "Enter an exact path on a POSIX server. Only the selected file will be read. Symbolic links are refused."
        }
        "Laissez le dossier vide pour commencer dans votre répertoire distant." => {
            "Leave the folder empty to start in your remote home directory."
        }
        "Dossier parent" => "Parent folder",
        "Filtrer les noms" => "Filter names",
        "Ouvrir la copie" => "Open copy",
        "Dossiers et fichiers" => "Folders and files",
        "Lien" => "Link",
        "Autre" => "Other",
        "HexaForge consulte api.github.com pour ses versions et le serveur choisi pour le catalogue. Chaque vérification quotidienne est facultative." => {
            "HexaForge checks api.github.com for releases and your chosen server for catalogue updates. Each daily check is optional."
        }
        "Vérifier maintenant" => "Check now",
        "Canal" => "Channel",
        "Stable" => "Stable",
        "Développement" => "Development",
        "Vérifier chaque jour" => "Check daily",
        "Revenir au canal stable" => "Return to stable channel",
        "Ce canal inclut les préversions. Elles peuvent être instables." => {
            "This channel includes pre-releases. They may be unstable."
        }
        "La vérification consulte les 100 dernières publications du projet sur api.github.com. Aucune installation automatique." => {
            "Checks the 100 most recent project releases on api.github.com. Nothing is installed automatically."
        }
        "Hors ligne. La vérification est suspendue. Consultez les services en ligne dans les préférences." => {
            "Offline. Checks are paused. See Online services in Preferences."
        }
        "Aucune vérification effectuée. Les notes intégrées restent disponibles dans Notes de version." => {
            "No checks yet. Built-in release notes are available under Release notes."
        }
        "Aucune publication disponible sur ce canal." => "No releases on this channel.",
        "Mise à jour disponible" => "Update available",
        "Retour à la version stable disponible" => "You can return to a stable version",
        "Vous disposez de la dernière version de ce canal" => {
            "You have the latest version on this channel"
        }
        "La version installée est plus récente que la dernière publication de ce canal" => {
            "The installed version is newer than the latest release on this channel"
        }
        "Préversion" => "Pre-release",
        "Voir la mise à jour sur GitHub" => "View update on GitHub",
        "Voir la version stable sur GitHub" => "View stable release on GitHub",
        "Voir cette version sur GitHub" => "View release on GitHub",
        "Aucune note pour cette version." => "No notes for this release.",
        "Nouvelle version disponible dans Aide → Mises à jour" => {
            "New release available under Help → Updates"
        }
        "Vérifier les versions d’HexaForge" => "Check HexaForge releases",
        "Assistance" => "Support",
        "Étapes pour reproduire" => "Steps to reproduce",
        "Résultat attendu" => "Expected result",
        "Résultat obtenu" => "Actual result",
        "Inclure la version, le système et l’architecture" => {
            "Include version, operating system and architecture"
        }
        "Aperçu Markdown" => "Markdown preview",
        "Copier le signalement" => "Copy report",
        "La fiche apparaîtra ici pendant la saisie." => {
            "Your report will appear here as you type."
        }
        "Copier le lien" => "Copy link",
        "Ouvrir dans le navigateur" => "Open in browser",
        "Assistance et signalements" => "Support and issue reports",
        "Pour une question sur HexaForge, consultez les tickets du projet. Le forum concerne l’utilisation de GitHub." => {
            "For HexaForge questions, see project issues. The forum covers GitHub usage."
        }
        "Tickets HexaForge" => "HexaForge issues",
        "Forum GitHub" => "GitHub forum",
        "Mode hors ligne. Vous pouvez copier les liens ou activer les services en ligne dans les préférences." => {
            "Offline. You can copy links or enable online services in preferences."
        }
        "Préparer un signalement" => "Prepare a report",
        "Le brouillon est effacé à la fermeture de l’aide. Aucun document, chemin ou journal n’est joint." => {
            "The draft is cleared when you close Help. No document, path or log is attached."
        }
        "Relisez le texte, copiez-le puis collez-le dans un ticket. L’ouverture du navigateur transmet uniquement l’adresse affichée." => {
            "Review your report, copy it and paste it into an issue. Opening the browser only passes the displayed URL."
        }
        "Aucune recherche de mise à jour, statistique d’usage ou transmission de rapport de plantage." => {
            "No update checks, usage statistics or crash reports."
        }
        "Aperçu et réglages…" => "Preview and settings…",
        "Rester hors ligne" => "Stay offline",
        "APERÇU DES ÉCHANGES RÉSEAU" => "NETWORK ACTIVITY PREVIEW",
        "Catalogue HTTPS choisi par vos soins. Vérification sur demande ou quotidienne si vous l’activez. Aucune installation automatique." => {
            "Your chosen HTTPS catalogue. Checks run on request or daily if enabled. Nothing is installed automatically."
        }
        "Statistiques d’usage" => "Usage statistics",
        "Aucune collecte. Aucun identifiant de suivi." => "No collection or tracking identifiers.",
        "Rapports de plantage" => "Crash reports",
        "Aucun envoi automatique de rapport, de journal ou de document." => {
            "Reports, logs and documents are never sent automatically."
        }
        "Un Gist public demandé en ligne transmet son identifiant à api.github.com." => {
            "Requesting a public Gist sends its ID to api.github.com."
        }
        "Carte" => "Map",
        "Quand vous ouvrez la carte, le navigateur reçoit les coordonnées affichées pour Google Maps." => {
            "Opening the map sends the visible coordinates to your browser for Google Maps."
        }
        "Test de connexion" => "Connection test",
        "Une requête HEAD vers github.com, uniquement si vous cliquez sur Tester la connexion." => {
            "A HEAD request to github.com only when you click Test connection."
        }
        "Une requête HTTPS communique l’adresse IP de connexion et la version d’HexaForge au serveur. Les paramètres du navigateur sont indépendants." => {
            "An HTTPS request reveals the connecting IP address and the HexaForge version to the server. Your browser settings are separate."
        }
        "Le mode hors ligne désactive HTTP, HTTPS, TCP, les fichiers distants et l’écoute UDP. Le proxy concerne uniquement HTTP et HTTPS." => {
            "Offline mode disables HTTP, HTTPS, TCP, remote files and UDP reception. The proxy applies only to HTTP and HTTPS."
        }
        "Préparer un paquet…" => "Prepare a package…",
        "Choisir une ressource à partager" => "Choose a resource to share",
        "Exporter un paquet de ressources" => "Export a resource package",
        "Nom dans le paquet *" => "Name in package *",
        "Auteur *" => "Author *",
        "Version *" => "Version *",
        "Date *" => "Date *",
        "AAAA-MM-JJ" => "YYYY-MM-DD",
        "Objet *" => "Purpose *",
        "Catégorie *" => "Category *",
        "Masques de fichiers" => "File masks",
        "Historique *" => "History *",
        "Modifié par" => "Changed by",
        "Prérequis" => "Requirements",
        "Autorisations" => "Permissions",
        "Une par ligne" => "One per line",
        "Nom ou pseudonyme" => "Name or alias",
        "Décrivez le rôle de cette ressource" => "Describe the purpose of this resource",
        "Modifications apportées dans cette version" => "Changes in this release",
        "Versions et dépendances" => "Versions and dependencies",
        "Préparer un paquet de ressources" => "Prepare a resource package",
        "Paquet enregistré sur cet ordinateur. Aucun envoi effectué." => {
            "Package saved on this computer. Nothing was sent."
        }
        "Ouvrir le paquet" => "Open package",
        "Nouveau fichier .hfpkg" => "New .hfpkg file",
        "Modifier la fiche" => "Edit details",
        "J’ai vérifié la fiche et le fichier joint" => {
            "I reviewed the details and the attachment"
        }
        "Exporter le paquet" => "Export package",
        "Export local uniquement. Vous choisissez ensuite où partager le paquet." => {
            "Local export only. You choose where to share the package."
        }
        "Fichier joint" => "Attachment",
        "Changer de fichier" => "Change file",
        "Vérifier le paquet" => "Check package",
        "Vérifiez les indications reprises du fichier. Les champs marqués d’un astérisque sont obligatoires." => {
            "Check the details taken from the file. Fields with an asterisk are required."
        }
        "Choisissez le seul fichier à joindre au paquet." => {
            "Choose one file to include in the package."
        }
        "Préparer la fiche" => "Prepare details",
        "HexaForge conserve une copie en mémoire. Les autres fichiers du dossier et les modifications non enregistrées sont exclus." => {
            "HexaForge keeps a copy in memory. Other files in the folder and unsaved changes are excluded."
        }
        "Désassemblage" => "Disassembly",
        "Désassemblage…" => "Disassembly…",
        "Architecture" => "Architecture",
        "Licences de Capstone 6" => "Capstone 6 licenses",
        "Numérique" => "Numeric",
        "Début de l’image" => "Image offset",
        "Décalage du premier octet de l’image dans le document" => {
            "Offset of the first image byte in the document"
        }
        "Chargement" => "Load address",
        "Adresse attribuée au premier octet de l’image" => {
            "Address assigned to the first image byte"
        }
        "Vue actuelle" => "Current view",
        "Au curseur" => "At cursor",
        "Exporter .asm…" => "Export .asm…",
        "Exporter toute la plage décodée" => "Export the entire decoded range",
        "Cliquer sur la cible pour la suivre" => "Click the target to follow it",
        "Cible hors de la plage" => "Target outside the range",
        "Début de l’image hors de la plage utilisable" => {
            "Image offset is outside the usable range"
        }
        "Adresse de chargement hors limites" => "Load address out of range",
        "Petit-boutiste" => "Little endian",
        "Grand-boutiste" => "Big endian",
        "Document vide" => "Empty document",
        "Instruction" => "Instruction",
        "Taille" => "Size",
        "Cible" => "Target",
        "PID ou nom" => "PID or name",
        "Lire la carte" => "Read memory map",
        "PID positif ou nom publié attendu" => "Enter a positive PID or a published name",
        "Ouvrir une capture…" => "Open snapshot…",
        "Relire le fichier" => "Reload file",
        "Nouvelle capture" => "New snapshot",
        "Relire la source dans un nouvel onglet" => "Read the source again in a new tab",
        "Carte mémoire en lecture seule" => "Read-only memory map",
        "Le processus de test choisit les régions qu’il publie. Les autres applications restent inaccessibles." => {
            "The test process chooses which regions to share. Other applications remain inaccessible."
        }
        "Sous Linux, indiquez son PID ou son nom publié. Sur tout système, ouvrez un fichier .hfproc." => {
            "On Linux, enter its PID or published name. On any system, open an .hfproc file."
        }
        "Exemple fourni dans le dépôt" => "Example in the repository",
        "Tas" => "Heap",
        "Module" => "Module",
        "Pile" => "Stack",
        "Données" => "Data",
        "Toutes" => "All",
        "Filtrer par module" => "Filter by module",
        "Lisibles" => "Readable",
        "ADRESSES" => "ADDRESSES",
        "Processus" => "Process",
        "Locales" => "Local",
        "Fin incluse" => "End (inclusive)",
        "CURSEUR" => "CURSOR",
        "Local" => "Local",
        "Adresse du processus" => "Process address",
        "Adresse absente de la carte" => "Address outside the map",
        "Export des régions lisibles" => "Export readable regions",
        "Export terminé" => "Export complete",
        "Capture enregistrée" => "Saved snapshot",
        "Instantané du processus" => "Process snapshot",
        "Les adresses locales partent de zéro. Un octet non mappé sépare les régions distantes." => {
            "Local addresses start at zero. One unmapped byte separates noncontiguous regions."
        }
        "régions" => "regions",
        "octets lisibles" => "readable bytes",
        "Capture filtrée…" => "Filtered snapshot…",
        "Conserver les adresses et les propriétés des plages lisibles" => {
            "Keep addresses and properties of readable ranges"
        }
        "Image brute…" => "Raw image…",
        "Concaténer les plages lisibles sans les trous ni les métadonnées" => {
            "Join readable ranges without gaps or metadata"
        }
        "Aucune région pour ces filtres." => "No regions match these filters.",
        "Lisible" => "Readable",
        "Lecture interdite" => "Read access denied",
        "Erreur de lecture" => "Read error",
        "Région" => "Region",
        "Carte mémoire" => "Memory map",
        "Capture du processus de test" => "Test process snapshot",
        "Exemple à taille fixe" => "Fixed-size example",
        "Taille, lecture et écrasement uniquement" => "Size, read and overwrite only",
        "Écriture externe sans annulation" => "External writes cannot be undone",
        "Réponse GDB incorrecte ou trop longue" => "Invalid or oversized GDB reply",
        "Délai de réponse GDB dépassé" => "GDB reply timed out",
        "Requête refusée par la cible GDB" => "Request rejected by the GDB target",
        "Adresse de boucle locale et port positif requis" => {
            "A loopback address and positive port are required"
        }
        "La cible GDB a terminé son exécution" => "The GDB target has exited",
        "Copie des registres" => "Register snapshot",
        "Port attendu entre 1 et 65535" => "Enter a port between 1 and 65535",
        "Registres de la cible" => "Target registers",
        "En direct · lecture seule" => "Live · read only",
        "Lecture en cours…" => "Reading…",
        "Déconnecté" => "Disconnected",
        "Utilisez une cible de développement autorisée, déjà arrêtée sur un serveur GDB local." => {
            "Use an authorized development target already paused on a local GDB server."
        }
        "Seuls le motif d’arrêt et les registres sont lus. À la déconnexion, le serveur peut arrêter la cible." => {
            "Only the stop reason and registers are read. The server may stop the target on disconnect."
        }
        "La lecture conserve l’ordre des octets transmis par la cible." => {
            "The display keeps the target’s byte order."
        }
        "Pour essayer la station locale, lancez depuis le dépôt" => {
            "To try the local simulator, run this from the repository"
        }
        "Relire les registres" => "Read registers again",
        "Chaque seconde" => "Every second",
        "Signal" => "Signal",
        "Figer dans un onglet" => "Freeze in a tab",
        "Dernière lecture conservée · connexion fermée" => {
            "Last sample retained · connection closed"
        }
        "Seule la copie figée peut être enregistrée dans un fichier. Elle reste indépendante de la cible." => {
            "Only the frozen snapshot can be saved to a file. It remains independent of the target."
        }
        "Les octets indisponibles restent marqués ?? et empêchent l’export brut." => {
            "Unavailable bytes are marked ?? and prevent raw export."
        }
        "GDB Server" => "GDB register monitor",
        "GDB Server…" => "GDB register monitor…",
        "Mémoire de test" => "Test process memory",
        "Mémoire de test…" => "Test process memory…",
        "Disques et volumes" => "Disks and volumes",
        "Disques et volumes…" => "Disks and volumes…",
        "Périphérique" => "Device",
        "Périphériques" => "Devices",
        "Disque" => "Disk",
        "Partition" => "Partition",
        "Parent" => "Parent",
        "N° de série du disque" => "Disk serial number",
        "N° de série du volume" => "Volume serial number",
        "Système de fichiers" => "File system",
        "Identifiant du volume" => "Volume identifier",
        "Montage" => "Mount point",
        "Droits" => "Permissions",
        "Début sur le disque" => "Disk offset",
        "Secteur logique" => "Logical sector",
        "Secteur physique" => "Physical sector",
        "Secteurs" => "Sectors",
        "Taille de grappe" => "Cluster size",
        "Pistes" => "Tracks",
        "Cylindres" => "Cylinders",
        "Secteurs par piste" => "Sectors per track",
        "Lecture refusée" => "Read access denied",
        "Lecture autorisée" => "Read access allowed",
        "À vérifier à l’ouverture" => "Checked when opening",
        "Support" => "Medium",
        "Taille de secteur" => "Sector size",
        "Secteurs entiers" => "Complete sectors",
        "Octets restants" => "Remaining bytes",
        "Secteur de démarrage" => "Boot sector",
        "Secteur déclaré" => "Reported sector size",
        "Secteurs déclarés" => "Reported sectors",
        "Grappes" => "Clusters",
        "Pistes complètes" => "Complete tracks",
        "Têtes" => "Heads",
        "Cylindres complets" => "Complete cylinders",
        "Le volume déclaré dépasse la taille disponible." => {
            "The reported volume exceeds the available size."
        }
        "Lister les périphériques" => "List devices",
        "Inventaire des disques" => "Disk inventory",
        "Ouvrez une image ou choisissez un périphérique." => "Open an image or choose a device.",
        "Aucun périphérique disponible." => "No devices available.",
        "Lancez l’inventaire pour consulter les disques, volumes et partitions." => {
            "List devices to view disks, volumes and partitions."
        }
        "La lecture des secteurs commence à l’ouverture du support." => {
            "Sectors are read only when you open the device."
        }
        "Les données d’un support actif peuvent changer pendant la lecture." => {
            "Data on a live device may change during reading."
        }
        "La plage doit correspondre à des secteurs entiers." => {
            "The range must consist of complete sectors."
        }
        "Nouveau fichier image" => "New image file",
        "Chemin UTF-8 attendu" => "Expected a UTF-8 path",
        "Tout le document" => "Entire document",
        "Créer une image" => "Create image",
        "Créer l’image" => "Create image",
        "Copie brute sans en-tête. Les fichiers existants sont préservés." => {
            "Raw copy without a header. Existing files are preserved."
        }
        "Utilisez un autre support pour la destination. Les données en cours de modification peuvent produire une image incohérente." => {
            "Choose a different destination device. Concurrent changes may produce an inconsistent image."
        }
        "Support ouvert en lecture seule" => "Device opened read-only",
        "Image créée" => "Image created",
        "Ouvrir en lecture seule" => "Open read-only",
        "Périphérique en lecture seule" => "Read-only device",
        "Lecture directe par secteurs" => "Direct sector access",
        "Éditeur de sauvegardes" => "Save editor",
        "Sauvegarde ouverte" => "Save file opened",
        "Sauvegarde enregistrée" => "Save file written",
        "Modification validée en mémoire" => "Change validated in memory",
        "Appliquez ou abandonnez la saisie en cours." => "Apply or discard the current input.",
        "Vérifiez le modèle avant de l’appliquer. La sauvegarde reste sur cet ordinateur." => {
            "Review the pattern before applying it. Your save file stays on this computer."
        }
        "Appliquer à cette sauvegarde" => "Apply to this save file",
        "Choisir une sauvegarde…" => "Choose a save file…",
        "Remplacer la sauvegarde ouverte ?" => "Replace the open save file?",
        "Abandonner les modifications en cours ?" => "Discard pending changes?",
        "Impossible de charger le modèle" => "Could not load the pattern",
        "Lecture et validation…" => "Reading and validating…",
        "Non enregistré" => "Unsaved",
        "Filtrer les champs…" => "Filter fields…",
        "Aucun champ trouvé" => "No fields found",
        "Valeur actuelle" => "Current value",
        "Nouvelle valeur" => "New value",
        "Abandonner la saisie" => "Discard input",
        "Appliquer vérifie le modèle. Enregistrer écrit les changements sur disque." => {
            "Apply validates the pattern. Save writes the changes to disk."
        }
        "Champ en lecture seule" => "Read-only field",
        "Console du modèle" => "Pattern console",
        "octet" => "byte",
        "champs" => "fields",
        "Abandonner" => "Discard",
        "Enregistrement…" => "Saving…",
        "Extensions Rust" => "Rust extensions",
        "Modules intégrés" => "Built-in modules",
        "outils" => "tools",
        "Extension Rust" => "Rust extension",
        "Vue" => "View",
        "Rendu" => "Rendering",
        "Commande" => "Command",
        "Calcul" => "Calculation",
        "Virgule fixe signée" => "Signed fixed point",
        "Lit les deux octets au curseur aux formats Q8.8 et Q1.15." => {
            "Read the two bytes at the cursor as Q8.8 and Q1.15."
        }
        "Plus longue répétition" => "Longest run",
        "Repère la première série maximale d’octets identiques." => {
            "Find the first longest run of identical bytes."
        }
        "Plan de bits" => "Bit map",
        "Une ligne par bloc de 32 octets. Le bit de poids fort apparaît à gauche." => {
            "One row per 32 bytes. The most significant bit appears on the left."
        }
        "Répartition par préfixe" => "Byte prefixes",
        "Regroupe les octets selon leur premier chiffre hexadécimal." => {
            "Group bytes by their first hexadecimal digit."
        }
        "Changements de valeur" => "Value changes",
        "Calcule la proportion de voisins dont les valeurs diffèrent." => {
            "Measure the proportion of adjacent bytes that differ."
        }
        "Tableau Rust" => "Rust array",
        "Convertit les octets en une expression &[0x00, 0xFF] ou relit cette syntaxe." => {
            "Convert bytes to an expression like &[0x00, 0xFF] or read it back."
        }
        "Rampe de 00 à FF" => "Ramp from 00 to FF",
        "Produit une séquence cyclique. Indiquez sa taille en octets ou laissez vide pour 256." => {
            "Generate a repeating sequence. Enter its size in bytes or leave blank for 256."
        }
        "Taille en octets" => "Size in bytes",
        "Choisissez une sélection continue" => "Choose a contiguous selection",
        "Sélectionnez une plage de 1 Mio au maximum" => "Select at most 1 MiB",
        "La cible a changé. Relancez le module." => {
            "The target has changed. Run the module again."
        }
        "Intervalle" => "Range",
        "Aperçu tronqué" => "Preview truncated",
        "Sélectionner dans la grille" => "Select in grid",
        "Deux octets nécessaires au curseur" => "Two bytes required at the cursor",
        "Deux octets nécessaires au calcul" => "Two bytes needed for this calculation",
        "Sélectionnez entre 1 octet et 64 Kio" => "Select between 1 byte and 64 KiB",
        "Ouvrir dans un nouvel onglet" => "Open in new tab",
        "Nombre d’octets attendu" => "Expected a byte count",
        "Tableau attendu sous la forme &[0x00, 0xFF]" => "Expected an array like &[0x00, 0xFF]",
        "Source supérieure à 8 Mio" => "Source exceeds 8 MiB",
        "Exécuter" => "Run",
        "Encoder" => "Encode",
        "Décoder" => "Decode",
        "Sélectionner" => "Select",
        "Mes modèles et scripts" => "My templates and scripts",
        "Inventaire des modèles et scripts" => "Scanning templates and scripts",
        "Lancement de ressource" => "Running resource",
        "Lancement interrompu" => "Launch interrupted",
        "Installer un fichier…" => "Install file…",
        "Afficher les éléments masqués" => "Show hidden items",
        "Journal des lancements" => "Launch history",
        "Nom ou catégorie" => "Name or category",
        "Absent" => "Missing",
        "Masqué" => "Hidden",
        "Installez un modèle ou un script depuis le disque ou le catalogue." => {
            "Install a template or script from disk or the catalogue."
        }
        "Exécuter sur l’onglet actif" => "Run on active tab",
        "Source absente ou modifiée. Les lancements sont suspendus." => {
            "Source missing or modified. Launches are suspended."
        }
        "Retirer la règle" => "Remove rule",
        "Tapez la combinaison…" => "Press shortcut…",
        "Définir…" => "Set…",
        "Masquer dans les listes de lancement" => "Hide in launch lists",
        "À L’OUVERTURE D’UN DOCUMENT" => "WHEN OPENING A DOCUMENT",
        "Ne rien faire" => "Do nothing",
        "Afficher la source" => "Show source",
        "Au démarrage" => "At startup",
        "À la fermeture" => "At shutdown",
        "Démarrage et fermeture utilisent une cible vide. La sortie de fermeture reste dans le profil." => {
            "Startup and shutdown use an empty target. Shutdown output stays in the profile."
        }
        "Les exécutions automatiques sont en lecture seule et liées à cette empreinte." => {
            "Automatic runs are read-only and bound to this digest."
        }
        "Approuver cette version" => "Approve this version",
        "Enregistrer la règle" => "Save rule",
        "Règle enregistrée" => "Rule saved",
        "Utilisez Ctrl, Alt ou une touche de fonction." => "Use Ctrl, Alt or a function key.",
        "Installer un fichier" => "Install file",
        "La copie ne remplace aucun fichier existant et ne lance aucun code." => {
            "Copying does not replace existing files or run any code."
        }
        "Aucun lancement enregistré" => "No launches recorded",
        "Scripts de fermeture" => "Shutdown scripts",
        "Fermeture" => "Shutdown",
        "Scripts 010" => "010 Scripts",
        "Nouveau script" => "New script",
        "Ouvrir un script…" => "Open script…",
        "Ouvrir un modèle…" => "Open template…",
        "Choisir un onglet" => "Select a tab",
        "SCRIPT 010" => "010 SCRIPT",
        "DOCUMENT CIBLE" => "TARGET DOCUMENT",
        "Sélection seulement" => "Selection only",
        "Sélection vide dans la cible" => "Empty selection in the target",
        "MODÈLE AUTORISÉ POUR RunTemplate" => "TEMPLATE ALLOWED FOR RunTemplate",
        "Exécuter avant le script" => "Run before script",
        "Arguments · un par ligne" => "Arguments · one per line",
        "Exécuter le script" => "Run script",
        "Les modifications restent dans l’aperçu jusqu’à confirmation." => {
            "Changes stay in the preview until confirmed."
        }
        "Exécution du script" => "Running script",
        "Éditer le script" => "Edit script",
        "Valeur de retour" => "Return value",
        "Modifications appliquées" => "Changes applied",
        "Appliquer à la cible" => "Apply to target",
        "SORTIE DU SCRIPT" => "SCRIPT OUTPUT",
        "MODIFICATIONS · AVANT → APRÈS" => "CHANGES · BEFORE → AFTER",
        "VARIABLES DU SCRIPT" => "SCRIPT VARIABLES",
        "Suivi…" => "Tracking…",
        "Suivi des mises à jour" => "Update tracking",
        "RESSOURCES LOCALES" => "LOCAL RESOURCES",
        "Reconstruire le catalogue local" => "Rebuild local catalogue",
        "Relire les fichiers du profil, les dossiers de ressources et les sauvegardes des installations." => {
            "Scan profile files, resource folders and installation backups."
        }
        "SOURCE À VÉRIFIER" => "SOURCE TO CHECK",
        "Fichier local ou URL HTTPS · .hfpkg, .hflist, .xml" => {
            "Local file or HTTPS URL · .hfpkg, .hflist, .xml"
        }
        "Vérifier et conserver une copie" => "Check and keep a copy",
        "Hors ligne · Outils → Paramètres généraux → Dossiers et services" => {
            "Offline · Tools → General settings → Folders and services"
        }
        "Une vérification réussie remplace la copie précédente. Aucune installation automatique." => {
            "A successful check replaces the last copy. Nothing is installed automatically."
        }
        "Vérification du catalogue" => "Checking catalogue",
        "COPIE HORS LIGNE" => "OFFLINE COPY",
        "Dernière vérification" => "Last checked",
        "Mises à jour" => "Updates",
        "Consulter la copie" => "Browse saved copy",
        "Vérifier cette source chaque jour" => "Check this source daily",
        "Suivi en pause pendant le mode hors ligne." => "Checks are paused while offline.",
        "Catalogue local" => "Local catalogue",
        "Copie hors ligne" => "Offline copy",
        "Copier l’empreinte locale" => "Copy local digest",
        "Informations lues sur ce poste." => "Information read from this computer.",
        "mise à jour disponible" => "update available",
        "mises à jour disponibles" => "updates available",
        "Listes…" => "Lists…",
        "Importer une liste de ressources" => "Import a resource list",
        "Exporter une liste de ressources" => "Export a resource list",
        "Choisir le dossier de la liste" => "Choose list directory",
        "Nouvelle liste .hflist" => "New .hflist file",
        "Liste à importer" => "List to import",
        "Importer uniquement les fiches" => "Import records only",
        "Fiches en double" => "Duplicate records",
        "Fichiers déjà présents" => "Existing files",
        "Les fiches rejoignent hexaforge.hflist dans ce dossier. Les fichiers remplacés sont sauvegardés avant l’import." => {
            "Records are stored in hexaforge.hflist in this directory. Files are backed up before replacement."
        }
        "Joindre les fichiers aux fiches" => "Include files with records",
        "La liste reprend les modèles et les scripts qui correspondent aux filtres actifs. Les autres catégories sont exclues." => {
            "The list includes templates and scripts matching the current filters. Other categories are excluded."
        }
        "L’export inclut les modifications enregistrées sur disque. À défaut de fichier local, il exige une version complète du catalogue." => {
            "Files include saved local changes. If a local file is missing, a full catalogue release is required."
        }
        "Retour au catalogue" => "Back to catalogue",
        "Exporter une liste" => "Export list",
        "Importer une liste" => "Import list",
        "Préparer l’aperçu" => "Prepare preview",
        "Aperçu de la liste" => "List preview",
        "Fiches à exporter" => "Records to export",
        "Écriture de la liste" => "Writing list",
        "Aperçu de l’import" => "Import preview",
        "Aperçu de l’export" => "Export preview",
        "Fiches" => "Records",
        "Fichiers à écrire" => "Files to write",
        "Aucune modification à appliquer" => "No changes to apply",
        "Fiche seule, sans fichier joint." => "Record only, no attached file.",
        "Modèle compatible" => "Matching template",
        "Installer…" => "Install…",
        "Plus tard" => "Later",
        "Ignorer ici" => "Dismiss for this tab",
        "Retrouver la proposition dans Format et modèles suggérés" => {
            "Find this offer under Format and suggested templates"
        }
        "Ne plus proposer de modèle dans cet onglet" => "Stop suggesting templates in this tab",
        "Désactiver les suggestions" => "Disable suggestions",
        "Suggestions à l’ouverture" => "Suggest on open",
        "Proposition disponible dans Outils → Format et modèles suggérés." => {
            "Find the suggestion under Tools → Format and suggested templates."
        }
        "Comparaison des versions" => "Compare versions",
        "Comparer…" => "Compare…",
        "Conserver le fichier local" => "Keep local file",
        "Version installée" => "Installed version",
        "Insertion avant la ligne" => "Insert before line",
        "Conflits à résoudre" => "Unresolved conflicts",
        "Conflit suivant" => "Next conflict",
        "Précédente" => "Previous",
        "Fichier local" => "Local file",
        "Dépôt" => "Repository",
        "Conflit" => "Conflict",
        "Résultat du bloc" => "Block result",
        "Local puis dépôt" => "Local then repository",
        "Les trois fichiers sont identiques." => "All three files are identical.",
        "Appliquer la fusion" => "Apply merge",
        "Remplacer par la version du dépôt" => "Replace with repository version",
        "Le fichier local sera sauvegardé avant toute modification. La confirmation affiche la destination." => {
            "The local file will be backed up before changes. The confirmation shows the destination."
        }
        "opération réussie" => "successful operation",
        "opérations réussies" => "successful operations",
        "échec" => "failure",
        "échecs" => "failures",
        "Catalogue de ressources" => "Resource catalogue",
        "Ouvrir un catalogue ou un paquet" => "Open a catalogue or package",
        "Exemples intégrés" => "Built-in examples",
        "Paquet .hfpkg ou 010Repository.xml" => ".hfpkg package or 010Repository.xml",
        "Nom, auteur, masque…" => "Name, author, mask…",
        "Tous les types" => "All types",
        "Catégories" => "Categories",
        "Auteurs" => "Authors",
        "Installés" => "Installed",
        "Plus récents" => "Most recent",
        "Nom A–Z" => "Name A–Z",
        "Géré par le système" => "System managed",
        "Disponible" => "Available",
        "Installé" => "Installed",
        "Hors catalogue" => "Unmanaged",
        "Mise à jour" => "Update",
        "Désinstallé" => "Uninstalled",
        "Dossier externe" => "External folder",
        "Installer" => "Install",
        "Mettre à jour" => "Update",
        "Tout mettre à jour" => "Update all",
        "Désinstaller" => "Uninstall",
        "Version requise" => "Required version",
        "Catégorie" => "Category",
        "Modification" => "Change",
        "Masques" => "Masks",
        "Par" => "By",
        "Copier l’empreinte" => "Copy checksum",
        "Correctif différentiel depuis" => "Differential update from",
        "Choisissez une version complète dans l’historique." => {
            "Choose a complete release from the history."
        }
        "Archive ZIP absente. Consultation seule." => "Missing ZIP archive. Browse only.",
        "Permissions déclarées" => "Declared permissions",
        "Aucune indication" => "None specified",
        "Installation locale uniquement. Aucun fichier n’est exécuté et aucun droit n’est accordé." => {
            "Local installation only. No files are run or permissions granted."
        }
        "Version précédente" => "Previous version",
        "Aucune ressource correspondante" => "No matching resources",
        "Vérifiez la destination et les permissions déclarées. Seuls les fichiers indiqués seront modifiés." => {
            "Review the destination and declared permissions. Only the listed files will be changed."
        }
        "L’empreinte vérifie le contenu du fichier. Elle ne garantit pas l’identité de l’auteur du paquet." => {
            "The checksum verifies file contents. It does not authenticate the package author."
        }
        "Installation du catalogue" => "Catalogue installation",
        "Arrêter après ce fichier" => "Stop after this file",
        "Lecture du catalogue" => "Reading catalogue",
        "Modèles" => "Templates",
        "Scripts" => "Scripts",
        "Encodages" => "Encodings",
        "Thèmes" => "Themes",
        "Désassembleurs" => "Disassemblers",
        "Bases Magic" => "Magic databases",
        "Règles YARA" => "YARA rules",
        "Programmeur" => "Programmer",
        "Scientifique" => "Scientific",
        "Ingénieur" => "Engineering",
        "Tracé" => "Plot",
        "Bloc C" => "C block",
        "Conversion" => "Conversion",
        "Calculs récents" => "Recent calculations",
        "Exemple de bloc" => "Example block",
        "Ctrl+Entrée pour mémoriser. Division entière entre entiers." => {
            "Ctrl+Enter to save. Integer division for integer operands."
        }
        "Chiffres significatifs" => "Significant digits",
        "Effacer la saisie" => "Clear input",
        "Saisissez une expression. Le point sépare les décimales, la virgule sépare les arguments." => {
            "Enter an expression. Use a decimal point and separate arguments with commas."
        }
        "Angles en radians · pi, tau, e, x, ans, offset, adresse, taille, selection · ** puissance" => {
            "Angles in radians · pi, tau, e, x, ans, offset, address, size, selection · ** exponentiation"
        }
        "Recentrer" => "Reset view",
        "Ajuster Y" => "Fit Y",
        "Molette pour zoomer · Glisser pour déplacer · Cliquer pour fixer x" => {
            "Scroll to zoom · Drag to pan · Click to pin x"
        }
        "Aucune valeur traçable sur cet intervalle." => "No plottable values in this range.",
        "indéfini" => "undefined",
        "Libérer x" => "Unpin x",
        "Nombre flottant attendu." => "Enter a floating-point number.",
        "Octets en base 8 attendus." => "Enter octal bytes.",
        "Conversion limitée à 256 octets." => "Conversion limited to 256 bytes.",
        "Saisie" => "Input",
        "Petit-boutiste (LE)" => "Little-endian (LE)",
        "Grand-boutiste (BE)" => "Big-endian (BE)",
        "Cryptographie" => "Cryptography",
        "Déchiffrer AES" => "AES decrypt",
        "Chiffré" => "Ciphertext",
        "Étiquette" => "Tag",
        "Longueur de clé AES incorrecte." => "Incorrect AES key length.",
        "Paramètres AES incompatibles." => "Incompatible AES parameters.",
        "Échec de l’authentification. Aucun octet restitué." => {
            "Authentication failed. No bytes returned."
        }
        "Les données chiffrées sont vides." => "The ciphertext is empty.",
        "Des blocs entiers de 16 octets sont requis." => "Whole 16-byte blocks required.",
        "Une étiquette de 16 octets est requise." => "A 16-byte tag is required.",
        "Étiquette et données associées exigent GCM ou CCM." => {
            "Tags and associated data require GCM or CCM."
        }
        "Un vecteur initial de 16 octets est requis." => "A 16-byte IV is required.",
        "GCM attend un vecteur de 12 ou 16 octets." => "GCM expects a 12- or 16-byte IV.",
        "CCM avec un nonce de 13 octets accepte au plus 65 535 octets." => {
            "CCM with a 13-byte nonce accepts up to 65,535 bytes."
        }
        "CCM attend un nonce de 7 à 13 octets." => "CCM expects a 7- to 13-byte nonce.",
        "Placez le déchiffrement AES dans le graphe principal." => {
            "Place AES decryption on the main graph."
        }
        "Débranchez la clé AES avant l’import. Saisissez-la dans HexaForge." => {
            "Disconnect the AES key before importing. Enter it in HexaForge."
        }
        "Saisissez la clé AES de ce nœud." => "Enter this node’s AES key.",
        "Clé hexadécimale de la longueur choisie attendue." => {
            "Enter a hex key of the selected length."
        }
        "Blocs de 16 octets, sans IV ni authentification." => {
            "16-byte blocks, no IV or authentication."
        }
        "IV de 16 octets et blocs entiers, sans authentification." => {
            "16-byte IV, whole blocks, no authentication."
        }
        "IV de 12 ou 16 octets, étiquette de 16 octets. AAD facultatives." => {
            "12- or 16-byte IV, 16-byte tag. Optional AAD."
        }
        "Nonce de 7 à 13 octets, étiquette de 16 octets. AAD facultatives." => {
            "7- to 13-byte nonce, 16-byte tag. Optional AAD."
        }
        "IV de 16 octets, sans authentification." => "16-byte IV, no authentication.",
        "Clé fournie" => "Key provided",
        "Oublier la clé" => "Forget key",
        "Clé" => "Key",
        "chiffres hex." => "hex digits",
        "Utiliser la clé" => "Use key",
        "Clé réservée à ce nœud, oubliée à la fermeture du graphe." => {
            "The key is specific to this node and forgotten when the graph closes."
        }
        "Sortie du modèle" => "Model output",
        "Sorties" => "Outputs",
        "Nom déclaré avec out" => "Name declared with out",
        "Choisissez une sortie du modèle." => "Select a model output.",
        "Appliquez un modèle avec F5." => "Apply a model with F5.",
        "Sortie non déclarée" => "Undeclared output",
        "Entrées du modèle" => "Model inputs",
        "Exporter pour ImHex…" => "Export for ImHex…",
        "Importer un graphe…" => "Import graph…",
        "Exporter le graphe…" => "Export graph…",
        "Insérer un nœud…" => "Insert node…",
        "Exporter ce nœud…" => "Export this node…",
        "Encapsuler la sélection" => "Group selected nodes",
        "Ctrl+clic pour sélectionner plusieurs nœuds." => "Ctrl+click to select multiple nodes.",
        "Ouvrir une copie du contenu" => "Open a copy of the contents",
        "Graphe" => "Graph",
        "Confirmer" => "Confirm",
        "Importer un graphe de données" => "Import data graph",
        "Exporter un graphe de données" => "Export data graph",
        "Couleur RGBA8" => "RGBA8 color",
        "Conversions" => "Conversions",
        "Entier vers tampon" => "Integer to buffer",
        "Tampon vers entier" => "Buffer to integer",
        "Flottant vers tampon" => "Float to buffer",
        "Tampon vers flottant" => "Buffer to float",
        "Ports du sous-graphe" => "Subgraph ports",
        "Entrée entière" => "Integer input",
        "Entrée flottante" => "Float input",
        "Entrée d’octets" => "Buffer input",
        "Sortie entière" => "Integer output",
        "Sortie flottante" => "Float output",
        "Sortie d’octets" => "Buffer output",
        "Sous-graphe" => "Subgraph",
        "Limite de quatre niveaux de sous-graphes." => "Subgraphs are limited to four levels.",
        "Nommez chaque port de façon unique, sur 64 caractères au maximum." => {
            "Use unique port names up to 64 characters."
        }
        "Le sous-graphe doit avoir une sortie." => "The subgraph must have an output.",
        "Limite de 16 entrées et 16 sorties." => "Maximum of 16 inputs and 16 outputs.",
        "Placez les surcouches dans le graphe principal." => "Place overlays in the main graph.",
        "Sélectionnez des nœuds." => "Select nodes.",
        "Conservez les ports externes hors de la sélection." => {
            "Leave external ports outside the selection."
        }
        "Taille de 1 à 16 octets ou 0 pour automatique." => {
            "Size from 1 to 16 bytes or 0 for automatic."
        }
        "Tampon attendu de 1 à 16 octets." => "Expected a buffer of 1 to 16 bytes.",
        "Tampon attendu de 8 octets." => "Expected an 8-byte buffer.",
        "Couleur attendue au format #RRGGBBAA." => "Expected a color in #RRGGBBAA format.",
        "Sous-graphe absent." => "Missing subgraph.",
        "Entrée fournie par le graphe parent." => "Input supplied by the parent graph.",
        "Graphe .hexnode invalide." => "Invalid .hexnode graph.",
        "Type de nœud non pris en charge" => "Unsupported node type",
        "Valeur de nœud trop longue." => "Node value too long.",
        "Nombre de ports incorrect." => "Incorrect number of ports.",
        "Identifiant de port répété." => "Duplicate port identifier.",
        "Fichier .hexnode limité à 2 Mio." => "The .hexnode file must be at most 2 MiB.",
        "Visualisations" => "Visualizations",
        "Image RGBA8" => "RGBA8 image",
        "Fréquence des octets" => "Byte frequency",
        "Digrammes" => "Digrams",
        "Distribution en couches" => "Layered distribution",
        "Distributions" => "Distributions",
        "Retour au graphe" => "Back to graph",
        "Agrandir" => "Enlarge",
        "Dimensions manquantes." => "Missing dimensions.",
        "Dimensions hors limites." => "Dimensions out of range.",
        "Taille attendue de quatre octets par pixel." => "Expected four bytes per pixel.",
        "Deux octets au minimum." => "At least two bytes required.",
        "Survolez l’image pour lire une valeur." => "Move over the image to inspect a value.",
        "Limite de 16 rendus et 32 Mio d’images par graphe." => {
            "Maximum of 16 visualizations and 32 MiB of images per graph."
        }
        "paires" => "pairs",
        "Aucun tour" => "No iterations",
        "Arithmétique" => "Arithmetic",
        "Addition" => "Addition",
        "Soustraction" => "Subtraction",
        "Multiplication" => "Multiplication",
        "Division" => "Division",
        "Modulo" => "Remainder",
        "Moyenne" => "Mean",
        "Médiane" => "Median",
        "Arrondi supérieur" => "Ceiling",
        "Arrondi inférieur" => "Floor",
        "Arrondi" => "Round",
        "Opérations sur les bits" => "Bitwise operations",
        "Addition par octet" => "Bytewise addition",
        "ET bit à bit" => "Bitwise AND",
        "OU bit à bit" => "Bitwise OR",
        "OU exclusif" => "Bitwise XOR",
        "Complément" => "Bitwise NOT",
        "Décaler à gauche" => "Shift left",
        "Décaler à droite" => "Shift right",
        "Conditions et boucles" => "Control flow",
        "Si" => "If",
        "Condition" => "Condition",
        "Si vrai" => "If true",
        "Si faux" => "If false",
        "Égalité" => "Equals",
        "Supérieur à" => "Greater than",
        "Inférieur à" => "Less than",
        "ET logique" => "Logical AND",
        "OU logique" => "Logical OR",
        "NON logique" => "Logical NOT",
        "Boucle" => "Loop",
        "Initial" => "Initial",
        "Tour" => "Iteration",
        "Exemple de boucle" => "Loop example",
        "Division par zéro." => "Division by zero.",
        "Opération entière attendue dans la boucle." => {
            "Expected an integer operation in the loop."
        }
        "Dépassement d’entier signé sur 128 bits." => "Signed 128-bit overflow.",
        "Limite de 100 000 tours par boucle." => "Limit of 100,000 iterations per loop.",
        "Limite de deux millions d’opérations de boucle." => {
            "Limit of two million loop operations."
        }
        "Calcul annulé." => "Evaluation canceled.",
        "Dépendance circulaire entre boucles." => "Circular dependency between loops.",
        "Aucune surcouche active." => "No active overlay.",
        "Fin exclue" => "End (exclusive)",
        "Entier attendu." => "Expected an integer.",
        "Entier positif ou nul attendu." => "Expected a non-negative integer.",
        "Tampon attendu." => "Expected a buffer.",
        "Tampon vide" => "Empty buffer",
        "Entier décimal ou hexadécimal invalide." => "Invalid decimal or hexadecimal integer.",
        "Plage hors du document." => "Range outside the document.",
        "Limite de 4 Mio par tampon." => "4 MiB limit per buffer.",
        "Texte UTF-8 invalide." => "Invalid UTF-8 text.",
        "Intervalle du tampon invalide." => "Invalid buffer range.",
        "Début hors du tampon." => "Start outside the buffer.",
        "Sélectionnez une plage continue." => "Select a contiguous range.",
        "Flottant fini attendu." => "Expected a finite float.",
        "Entrée à relier" => "Missing input",
        "Erreur en amont" => "Upstream error",
        "Limite cumulée de 32 Mio." => "32 MiB total limit.",
        "Graphe incohérent." => "Inconsistent graph.",
        "Évaluer" => "Evaluate",
        "En continu" => "Continuous",
        "Arrêter" => "Stop",
        "Erreurs" => "Errors",
        "Calcul terminé" => "Evaluation complete",
        "Surcouche dans la grille" => "Overlay on grid",
        "Exemple avec surcouche" => "Overlay example",
        "Calcul sur les octets du document, sans écriture." => {
            "Evaluation reads the document without changing it."
        }
        "Surcouche du graphe" => "Graph overlay",
        "Aperçu à gauche. Copie et édition utilisent les octets d’origine." => {
            "Preview on the left. Copying and editing use the source bytes."
        }
        "Masquer" => "Hide",
        "Graphe de données" => "Data graph",
        "Ajouter un nœud" => "Add node",
        "Graphe vide" => "Empty graph",
        "Ajoutez un nœud ou ouvrez l’exemple." => "Add a node or open the example.",
        "Annotation" => "Note",
        "Annotations" => "Notes",
        "Exemple" => "Example",
        "Reliez les ports de même couleur. Glissez sur le fond pour déplacer la vue, utilisez la molette pour zoomer." => {
            "Connect ports of the same color. Drag the background to pan and use the mouse wheel to zoom."
        }
        "Choisissez le port à relier." => "Choose a port to connect.",
        "Saisissez une note…" => "Type a note…",
        "nœuds" => "nodes",
        "liaisons" => "links",
        "Centrer" => "Center",
        "Vider…" => "Clear…",
        "Vider ce graphe ?" => "Clear this graph?",
        "Constantes" => "Constants",
        "Tampons" => "Buffers",
        "Décodage" => "Decoding",
        "Taille du document" => "Document size",
        "Lire les octets" => "Read bytes",
        "Surcouche" => "Overlay",
        "Entier" => "Integer",
        "Flottant" => "Float",
        "Tampon" => "Buffer",
        "Tampon hexadécimal" => "Hex buffer",
        "Texte UTF-8" => "UTF-8 text",
        "Taille du tampon" => "Buffer size",
        "Inverser les octets" => "Reverse bytes",
        "Concaténer" => "Concatenate",
        "Extraire" => "Slice",
        "Répéter" => "Repeat",
        "Remplacer des octets" => "Replace bytes",
        "Décoder hexadécimal" => "Decode hex",
        "Décoder Base64" => "Decode Base64",
        "Afficher l’entier" => "Show integer",
        "Afficher le flottant" => "Show float",
        "Afficher les octets" => "Show bytes",
        "Afficher le texte" => "Show text",
        "Afficher les bits" => "Show bits",
        "Entrée" => "Input",
        "Sortie" => "Output",
        "Limite de 256 nœuds par graphe." => "Maximum of 256 nodes per graph.",
        "Reliez une sortie à une entrée." => "Connect an output to an input.",
        "Port inconnu." => "Unknown port.",
        "Les types des deux ports sont incompatibles." => "Incompatible port types.",
        "Cette entrée est déjà reliée." => "Input already connected.",
        "Cette liaison formerait un cycle." => "This link would create a cycle.",
        "Sélectionnez une plage dans l’éditeur pour examiner ses octets et sa taille." => {
            "Select a range in the editor to see its bytes and size."
        }
        "Image, audio, date et GPS" => "Image, audio, time and GPS",
        "Coordonnées" => "Coordinates",
        "Longitude" => "Longitude",
        "Latitude" => "Latitude",
        "Point" => "Point",
        "Paire incomplète. Chaque point exige deux valeurs de même type." => {
            "Incomplete pair. Each point needs two values of the same type."
        }
        "Coordonnée non finie." => "Non-finite coordinate.",
        "Latitude attendue de −90 à 90°, longitude de −180 à 180°. Vérifiez le type et l’ordre." => {
            "Expected latitude from −90 to 90° and longitude from −180 to 180°. Check the type and order."
        }
        "Recherche transmise au navigateur." => "Search sent to the browser.",
        "Impossible d’ouvrir le navigateur." => "Could not launch the browser.",
        "Recherche désactivée. Activez les services en ligne dans Outils → Paramètres généraux." => {
            "Search disabled. Enable online services under Tools → General settings."
        }
        "Le navigateur transmettra cette paire à Google Maps avec ses propres réglages réseau." => {
            "Your browser will send this pair to Google Maps using its own network settings."
        }
        "Ouvrir Google Maps" => "Open Google Maps",
        "Rechercher l’adresse en ligne…" => "Look up address online…",
        "Sélectionner la paire" => "Select pair",
        "Copier les coordonnées" => "Copy coordinates",
        "Maillage 3D" => "3D mesh",
        "Associez les tableaux du même groupe. Les attributs facultatifs peuvent rester vides." => {
            "Pick arrays from the same group. Optional attributes may be left blank."
        }
        "Sommets XYZ" => "Vertices XYZ",
        "Indices" => "Indices",
        "Normales" => "Normals",
        "Couleurs" => "Colors",
        "Coordonnées UV" => "Texture coordinates",
        "Texture" => "Texture",
        "Éclairage" => "Lighting",
        "Arêtes" => "Edges",
        "Réinitialiser la vue" => "Reset view",
        "Azimut" => "Azimuth",
        "Ambiance" => "Ambient",
        "Calcul du maillage…" => "Rendering mesh…",
        "Triangle" => "Triangle",
        "Glissez pour tourner le maillage. Cliquez sur un triangle pour sélectionner ses octets." => {
            "Drag to rotate. Click a triangle to select its bytes."
        }
        "Lecture du maillage" => "Loading mesh",
        "Afficher le maillage" => "Display mesh",
        "Revenir à la vue" => "Back to preview",
        "Tableaux du modèle" => "Model arrays",
        "sommets" => "vertices",
        "triangles" => "triangles",
        "valeurs Float32 attendues" => "Float32 values required",
        "Valeur non finie dans le maillage." => "Non-finite mesh value.",
        "Sans indices, chaque triangle exige trois sommets." => {
            "Without indices, each triangle needs three vertices."
        }
        "Indices attendus par triplets, jusqu’à 100 000 triangles." => {
            "Indices must be in groups of three, up to 100,000 triangles."
        }
        "Indice hors limites" => "Index out of bounds",
        "Positions XYZ attendues, de 3 à 65 536 triplets Float32." => {
            "Expected 3 to 65,536 XYZ positions, each with three Float32 values."
        }
        "Les sommets sont confondus." => "All vertices are identical.",
        "Aucun triangle de surface non nulle." => "All triangles have zero area.",
        "Normale nulle." => "Zero-length normal.",
        "Une couleur RGB ou RGBA sur 8 bits par composante est requise par sommet." => {
            "Each vertex requires one RGB or RGBA color with 8 bits per component."
        }
        "La texture nécessite une paire UV par sommet." => {
            "The texture requires one UV pair per vertex."
        }
        "Trop de triangles superposés. Réduisez le zoom ou la taille de la fenêtre." => {
            "Too many overlapping triangles. Zoom out or reduce the window size."
        }
        "Image encodée" => "Encoded image",
        "Bitmap brut" => "Raw bitmap",
        "Audio PCM" => "PCM audio",
        "Horodatage" => "Timestamp",
        "La sortie audio ne répond plus." => "The audio device has stopped responding.",
        "Sortie audio interrompue." => "Audio output interrupted.",
        "Aucune sortie audio disponible." => "No audio output is available.",
        "Format de sortie audio incompatible." => "Unsupported output device format.",
        "Configuration de sortie audio invalide." => "Invalid audio output configuration.",
        "Dimensions requises de 1 à 4 096 par côté et 4 194 304 pixels au maximum." => {
            "Each side must be 1–4,096 pixels, with at most 4,194,304 pixels in total."
        }
        "octets attendus" => "bytes expected",
        "octets disponibles" => "bytes available",
        "Largeur" => "Width",
        "Hauteur" => "Height",
        "De bas en haut" => "Bottom up",
        "Image PNG, JPEG, GIF, WebP ou BMP attendue." => {
            "Expected a PNG, JPEG, GIF, WebP or BMP image."
        }
        "L’image doit occuper entre 1 octet et 16 Mio." => {
            "Image size must be between 1 byte and 16 MiB."
        }
        "Image trop grande pour cette carte graphique." => {
            "Image too large for this graphics card."
        }
        "Décoder l’image" => "Decode image",
        "Décodage de l’image" => "Decoding image",
        "Sélectionnez un champ de 2, 4 ou 8 octets pour lire un horodatage." => {
            "Select a 2, 4 or 8 byte field to view a timestamp."
        }
        "Hors limites" => "Out of range",
        "Date DOS" => "DOS date",
        "Heure DOS" => "DOS time",
        "Les formats DOS et OLE ne précisent pas le fuseau horaire." => {
            "DOS and OLE do not specify a time zone."
        }
        "Réglages audio hors limites." => "Audio settings out of range.",
        "Trame PCM incomplète. Vérifiez le type et le nombre de canaux." => {
            "Incomplete PCM frame. Check the sample type and channel count."
        }
        "Début de lecture hors du champ." => "Playback starts outside the field.",
        "Échantillon audio invalide ou non fini." => "Invalid or non-finite audio sample.",
        "Stéréo" => "Stereo",
        "Première trame" => "First frame",
        "Durée maximale" => "Maximum duration",
        "Volume" => "Volume",
        "Lecture terminée." => "Playback finished.",
        "Lecture arrêtée." => "Playback stopped.",
        "trames" => "frames",
        "Commencez à faible volume. Des octets arbitraires peuvent produire un bruit fort." => {
            "Start at low volume. Arbitrary bytes may produce loud noise."
        }
        "Lecture PCM" => "PCM playback",
        "Écouter" => "Play",
        "Sélectionner l’extrait" => "Select audio range",
        "Adresse" => "Address",
        "Octets" => "Bytes",
        "Valeur" => "Value",
        "Séries numériques" => "Numeric series",
        "Courbe" => "Line chart",
        "Nuage de points" => "Scatter plot",
        "Signal numérique" => "Digital signal",
        "Tableau" => "Table",
        "Choisissez une plage de valeurs numériques non vide." => {
            "Choose a nonempty range of numeric values."
        }
        "Échantillon incomplet en fin de champ. Choisissez un type plus court." => {
            "Incomplete sample at the end of the field. Choose a smaller type."
        }
        "Coordonnée Y manquante. Le nuage attend des paires X, Y successives." => {
            "Missing Y coordinate. The scatter plot expects consecutive X, Y pairs."
        }
        "Deux valeurs au minimum sont nécessaires pour une courbe." => {
            "A line chart needs at least two values."
        }
        "Le signal numérique nécessite un type entier." => {
            "A digital signal requires an integer type."
        }
        "Bit hors de la largeur de l’entier." => "Bit outside the integer width.",
        "Type numérique incompatible." => "Incompatible numeric type.",
        "Indice" => "Index",
        "Bit" => "Bit",
        "par page" => "per page",
        "points" => "points",
        "valeurs" => "values",
        "Valeur non finie. Consultez le tableau ou choisissez un autre type." => {
            "Non-finite value. Switch to the table or choose a different type."
        }
        "Cliquez sur un point pour sélectionner ses octets dans l’éditeur." => {
            "Click a point to select its bytes in the editor."
        }
        "Rendu…" => "Rendering…",
        "Visualisation du champ" => "Field visualization",
        "Grille hexadécimale" => "Hex grid",
        "Entropie par blocs" => "Block entropy",
        "OUVRIR LE CHAMP" => "OPEN FIELD",
        "Une plage contiguë non vide est nécessaire." => {
            "A nonempty contiguous range is required."
        }
        "SOUS LA VALEUR" => "BELOW THE VALUE",
        "Couleur RVB ou RVBA" => "RGB or RGBA color",
        "Trois ou quatre octets dans l’ordre du fichier, ou une couleur définie par le modèle." => {
            "Three or four bytes in file order, or a color defined by the model."
        }
        "Jauge en pourcentage" => "Percentage gauge",
        "Valeur numérique attendue. La barre est limitée à 0–100 %." => {
            "A number is required. The bar is limited to 0–100%."
        }
        "Bouton vers la grille" => "Hex grid button",
        "Ouvrir les octets du champ sans les modifier." => {
            "View the field bytes without changing them."
        }
        "Bouton vers l’entropie" => "Entropy button",
        "Calculer l’entropie de la plage de ce champ." => "Compute entropy over the field range.",
        "Retirer le rendu" => "Remove rendering",
        "Entropie du champ" => "Field entropy",
        "Sélectionner cette page" => "Select this page",
        "Octets par bloc" => "Bytes per block",
        "Zéro choisit la taille automatiquement." => "Zero sets the size automatically.",
        "bloc" => "block",
        "blocs" => "blocks",
        "Voir dans la grille" => "Show in grid",
        "Cliquez sur un bloc pour le sélectionner dans l’éditeur." => {
            "Click a block to select it in the editor."
        }
        "Mode de secours" => "Safe mode",
        "Préférences temporaires · Exécution automatique des modèles désactivée" => {
            "Temporary preferences · Automatic model execution disabled"
        }
        "Niveau minimal" => "Minimum level",
        "Écriture du PDF…" => "Writing PDF…",
        "Numéro de page hors limites." => "Page number out of range.",
        "Les marges ne laissent aucune ligne disponible." => {
            "The margins leave no room for content."
        }
        "Ligne trop large. Réduisez la police, les marges ou les octets par ligne." => {
            "Line too wide. Reduce the font size, margins or bytes per line."
        }
        "Mise en page invalide." => "Invalid page setup.",
        "Aucun octet à imprimer." => "No bytes to print.",
        "Aucune sélection à imprimer." => "No selection to print.",
        "PDF trop volumineux. Réduisez la plage de pages." => {
            "PDF too large. Reduce the page range."
        }
        "Impression annulée." => "Printing canceled.",
        "Limite de 4096 pages par envoi, copies comprises. Réduisez la plage." => {
            "Limit of 4096 pages per job including copies. Reduce the page range."
        }
        "Plage de pages ou nombre de copies invalide." => "Invalid page range or copy count.",
        "Échec de l’impression." => "Printing failed.",
        "Aucune imprimante CUPS disponible." => "No CUPS printers available.",
        "Préparation des pages…" => "Preparing pages…",
        "Envoi à l’imprimante…" => "Submitting print job…",
        "lignes par page" => "rows per page",
        "Ajuster" => "Fit page",
        "Page suivante" => "Next page",
        "Page précédente" => "Previous page",
        "Préparation…" => "Preparing…",
        "Imprimer" => "Print",
        "Imprimantes" => "Printers",
        "Interroger le service CUPS à la demande." => "Query the CUPS service on request.",
        "Lister les imprimantes" => "List printers",
        "pages avec copies" => "pages including copies",
        "Enregistrer dans un nouveau fichier, sans écrasement." => {
            "Save to a new file without overwriting an existing file."
        }
        "Créer un PDF…" => "Save PDF…",
        "Imprimer chaque exemplaire en entier avant le suivant." => {
            "Print each complete copy before starting the next one."
        }
        "Assembler" => "Collate",
        "Copies" => "Copies",
        "à" => "to",
        "Page" => "Page",
        "Pages" => "Pages",
        "Chemin et pagination" => "Path and page numbers",
        "Copier ce champ" => "Copy this field",
        "Laissez une ligne vide pour la supprimer. Champs disponibles" => {
            "Leave a line empty to remove it. Available fields"
        }
        "Pied de page" => "Footer",
        "En-tête" => "Header",
        "Mise en page par défaut" => "Default page setup",
        "Gauche" => "Left",
        "Pouces" => "Inches",
        "Marges" => "Margins",
        "Octets par ligne" => "Bytes per line",
        "Italique" => "Italic",
        "Gras" => "Bold",
        "Paysage" => "Landscape",
        "Portrait" => "Portrait",
        "Document" => "Document",
        "En-tête et pied" => "Header and footer",
        "Mise en page" => "Page setup",
        "Actualiser le contenu, la sélection et la date de l’aperçu." => {
            "Refresh the preview content, selection and timestamp."
        }
        "Reprendre l’onglet actif" => "Refresh from active tab",
        "Instantané" => "Snapshot",
        "Impression et aperçu" => "Print and preview",
        "Impression et aperçu…" => "Print and preview…",
        "Terminer" => "Finish",
        "Document actif" => "Active document",
        "Retrouver votre barre d’outils personnalisée." => "Restore your customized toolbar.",
        "Barre complète" => "Full toolbar",
        "Retrouvez une commande par son nom." => "Find a command by name.",
        "Rétablissez la dernière modification annulée." => "Redo the last change you undid.",
        "Annulez la dernière modification du document actif." => {
            "Undo the last change in the active document."
        }
        "Enregistrez le document actif." => "Save the active document.",
        "Ouvrez un fichier sans modifier les autres onglets." => {
            "Open a file without changing other tabs."
        }
        "Créez un document vide dans un nouvel onglet." => "Create a blank document in a new tab.",
        "Afficher les commandes essentielles avec leur nom. Les menus et vos réglages restent accessibles." => {
            "Show essential commands with labels. Your menus and settings stay accessible."
        }
        "Mode simplifié" => "Simple mode",
        "Recherchez des octets ou du texte dans le document actif." => {
            "Search for bytes or text in the active document."
        }
        "Lisez la sélection dans un autre encodage, sans convertir le fichier." => {
            "Read the selection in another encoding without converting the file."
        }
        "Lisez les mêmes octets comme du texte. Le codage se règle dans la barre d’état." => {
            "Read the same bytes as text. Change the encoding in the status bar."
        }
        "Visite guidée" => "Guided tour",
        "Quitter la visite" => "Leave the tour",
        "Échap ferme aussi la visite." => "Escape also closes the tour.",
        "Commencer" => "Start",
        "Essayez" => "Try it",
        "La grille : les octets du fichier" => "The grid: the bytes of the file",
        "Les mêmes octets, en caractères" => "The same bytes, as characters",
        "L’inspecteur : ce que valent les octets" => "The inspector: what the bytes mean",
        "Modifier un octet" => "Change a byte",
        "Lire le fichier comme du texte" => "Read the file as text",
        "Les modèles expliquent un format" => "Templates explain a format",
        "Tout retrouver" => "Find everything",
        "À vous de jouer" => "Your turn",
        "Cliquez sur une case." => "Click a cell.",
        "Sélectionnez un autre mot avec la souris et regardez la grille." => {
            "Select another word with the mouse and watch the grid."
        }
        "Cliquez ailleurs dans la grille : les valeurs changent." => {
            "Click elsewhere in the grid: the values change."
        }
        "Chaque case est un octet, écrit de 00 à FF. La colonne de gauche indique sa position dans le fichier." => {
            "Each cell is one byte, written from 00 to FF. The left column gives its position in the file."
        }
        "Cette colonne montre le caractère de chaque octet. Les 8 octets sélectionnés à gauche forment ici le mot #include." => {
            "This column shows the character of each byte. The 8 bytes selected on the left spell #include here."
        }
        "Il lit les octets à partir du curseur comme un nombre, un texte, une date ou une couleur." => {
            "It reads the bytes at the cursor as a number, text, a date or a color."
        }
        "Voici le même exemple en mode texte. Les fichiers texte s’ouvrent directement ainsi. Vous pouvez revenir à la grille à tout moment, le fichier n’est pas converti." => {
            "This is the same example in text mode. Text files open this way directly. You can return to the grid at any time. The file is not converted."
        }
        "Ouvrez un de vos fichiers pour commencer. Cette visite reste disponible dans Aide → Visite guidée." => {
            "Open one of your files to begin. This tour stays available in Help → Guided tour."
        }
        "Sommaire" => "Contents",
        "Bienvenue" => "Welcome",
        "Lire un fichier" => "Reading a file",
        "Modifier" => "Editing",
        "Chercher et se repérer" => "Finding your way",
        "Analyser" => "Analyzing",
        "Outils et sources" => "Tools and sources",
        "S’organiser" => "Getting organized",
        "Un fichier est une suite d’octets. HexaForge les montre tels qu’ils sont enregistrés. Cette visite ouvre les vrais outils sur de petits exemples : vos fichiers ne risquent rien. Quittez-la quand vous voulez, ou choisissez un sujet dans le sommaire." => {
            "A file is a sequence of bytes. HexaForge shows them exactly as they are stored. This tour opens the real tools on small examples, so your files are safe. Leave whenever you like, or pick a topic from the contents."
        }
        "HexaForge reconnaît le langage et colore le code. Le bouton Arbre ouvre cette fenêtre, qui montre la structure du fichier. Dans la marge, une petite flèche replie chaque bloc." => {
            "HexaForge detects the language and colors the code. The Tree button opens this window, which shows the structure of the file. In the margin, a small arrow folds each block."
        }
        "Cliquez sur une ligne de l’arbre : elle est sélectionnée dans le texte." => {
            "Click a row of the tree: it is selected in the text."
        }
        "Elle résume le fichier entier. Celui-ci contient du texte, une zone vide, un dégradé, un dessin et des données aléatoires : chaque partie se reconnaît. Un clic vous y emmène." => {
            "It sums up the whole file. This one holds text, an empty area, a gradient, a drawing and random data: each part is easy to recognize. A click takes you there."
        }
        "La visite vient de remplacer le premier octet, 23, par 41. En bas, l’historique garde chaque modification. Dans vos fichiers, cliquez sur une case et tapez deux chiffres. Le disque ne change qu’à l’enregistrement." => {
            "The tour has just replaced the first byte, 23, with 41. At the bottom, the history keeps every change. In your files, click a cell and type two digits. The disk only changes when you save."
        }
        "Annulez la modification avec le raccourci ci-dessous." => {
            "Undo the change with the shortcut below."
        }
        "Voici le menu qui s’ouvre avec un clic droit sur la sélection. Il la copie en C, Python ou Base64, la remplit, la supprime, insère des octets ou suit une adresse." => {
            "This is the menu that a right click on the selection opens. It copies it as C, Python or Base64, fills it, deletes it, inserts bytes or follows an address."
        }
        "Survolez Copier en tant que." => "Hover over Copy as.",
        "Cette fenêtre du menu Édition calcule sur une plage d’octets : ajouter, inverser, décaler ou combiner avec une clé. Le même menu trie des enregistrements, convertit l’encodage d’un texte ou le met en forme." => {
            "This window from the Edit menu computes over a range of bytes: add, invert, shift or combine with a key. The same menu sorts records, converts the encoding of a text or formats it."
        }
        "Choisissez une opération et appliquez-la à l’exemple." => {
            "Choose an operation and apply it to the example."
        }
        "La visite vient de chercher le mot « valeur ». Les résultats sont surlignés dans la grille et listés en dessous. Vous pouvez aussi chercher des octets ou un nombre. La loupe de la barre d’outils ouvre et ferme cette barre." => {
            "The tour has just searched for the word “valeur”. The results are highlighted in the grid and listed below. You can also search for bytes or a number. The magnifier in the toolbar opens and closes this bar."
        }
        "Passez au résultat suivant." => "Go to the next result.",
        "Ce panneau liste les textes lisibles d’un programme ou d’une image, avec leur position. Voici ceux de l’exemple. Pour vos fichiers, cliquez sur Extraire." => {
            "This panel lists the readable texts of a program or an image, with their position. These are those of the example. For your files, click Extract."
        }
        "Cliquez sur un texte de la liste." => "Click a text in the list.",
        "Tapez une adresse pour y aller directement, avec une longueur à sélectionner si besoin. Vos sauts sont mémorisés : revenez en arrière comme dans un navigateur." => {
            "Type an address to go straight to it, with a length to select if needed. Your jumps are remembered: go back as in a browser."
        }
        "Appuyez sur Entrée pour aller à l’adresse 0x40." => {
            "Press Enter to go to address 0x40."
        }
        "Un modèle donne un nom à chaque partie d’un fichier. La visite vient d’en appliquer un à une image BMP : la structure montre sa taille, sa largeur et sa hauteur. Les modèles de 010 Editor et d’ImHex sont acceptés." => {
            "A template names each part of a file. The tour has just applied one to a BMP image: the structure shows its size, width and height. Templates for 010 Editor and ImHex are accepted."
        }
        "Cliquez sur un champ : ses octets sont sélectionnés dans la grille." => {
            "Click a field: its bytes are selected in the grid."
        }
        "Voici deux versions du même fichier : capteurs.cpp et capteurs-v2.cpp. Les différences sont colorées et listées. Pour vos fichiers, ouvrez les deux, puis lancez la comparaison dans le menu Outils." => {
            "Here are two versions of the same file: capteurs.cpp and capteurs-v2.cpp. The differences are colored and listed. For your files, open both, then start the comparison from the Tools menu."
        }
        "Passez à la différence suivante." => "Go to the next difference.",
        "Reconnaître un format" => "Recognizing a format",
        "HexaForge lit les premiers octets et reconnaît ici une image BMP, même sans extension. Il propose ensuite les modèles qui conviennent." => {
            "HexaForge reads the first bytes and recognizes a BMP image here, even without an extension. It then suggests the templates that fit."
        }
        "Vérifier un fichier avec son empreinte" => "Checking a file with its hash",
        "Une empreinte résume un fichier en quelques caractères. Si celle d’un téléchargement correspond à celle du site, le fichier est intact. Voici celles de l’exemple." => {
            "A hash sums up a file in a few characters. If the one of a download matches the one on the website, the file is intact. These are those of the example."
        }
        "Désassembler un programme" => "Disassembling a program",
        "Voici un vrai petit programme de 14 octets, qui additionne 5, 4, 3, 2 et 1. Le désassemblage traduit ses octets en instructions du processeur." => {
            "This is a real little program of 14 bytes, which adds 5, 4, 3, 2 and 1. Disassembly translates its bytes into processor instructions."
        }
        "Cliquez sur une instruction : ses octets sont sélectionnés dans la grille." => {
            "Click an instruction: its bytes are selected in the grid."
        }
        "Voir les octets comme une image" => "Seeing the bytes as an image",
        "Chaque octet devient un point. On distingue le texte, la zone vide, le dégradé, puis un hexagone invisible dans la grille. Les données aléatoires ressemblent à de la neige." => {
            "Each byte becomes a dot. You can tell the text, the empty area, the gradient, then a hexagon that the grid does not reveal. Random data looks like snow."
        }
        "Changez le nombre de colonnes : le dessin se déforme." => {
            "Change the number of columns: the drawing gets distorted."
        }
        "La calculatrice" => "The calculator",
        "Elle accepte l’hexadécimal, le binaire et le décimal dans le même calcul, et donne le résultat dans chaque base. D’autres pages tracent des courbes ou convertissent des unités." => {
            "It accepts hexadecimal, binary and decimal in the same calculation, and gives the result in each base. Other pages plot curves or convert units."
        }
        "Modifiez le calcul." => "Change the calculation.",
        "Les convertisseurs" => "The converters",
        "Celui-ci traduit une couleur en octets, en nombres et en nom. D’autres traitent les nombres à virgule, les droits Unix ou les expressions régulières. Ils sont dans le menu Outils." => {
            "This one translates a color into bytes, numbers and a name. Others handle floating-point numbers, Unix permissions or regular expressions. They are in the Tools menu."
        }
        "Choisissez une autre couleur." => "Choose another color.",
        "Automatiser avec un script" => "Automating with a script",
        "Ce script 010 vient de remettre en forme une ligne de l’exemple. HexaForge montre chaque octet avant et après. Rien ne change tant que vous n’appliquez pas le résultat." => {
            "This 010 script has just formatted a line of the example. HexaForge shows every byte before and after. Nothing changes until you apply the result."
        }
        "Cliquez sur Appliquer à la cible." => "Click Apply to target.",
        "Relier des opérations sans programmer" => "Linking operations without programming",
        "Dans le graphe de données, chaque boîte lit, calcule ou affiche. Ici, il lit la sélection, puis montre ses octets et sa taille. Les résultats suivent la sélection." => {
            "In the data graph, each box reads, computes or displays. Here, it reads the selection, then shows its bytes and size. The results follow the selection."
        }
        "Déplacez une boîte avec la souris." => "Move a box with the mouse.",
        "Survolez Source." => "Hover over Source.",
        "Chaque fichier a son onglet. En voici deux affichés côte à côte. Vous pouvez aussi faire glisser un onglet hors de la barre pour le mettre dans sa propre fenêtre." => {
            "Each file has its own tab. Here are two shown side by side. You can also drag a tab out of the bar to put it in its own window."
        }
        "Pendant la visite, les outils s’ouvrent ici. D’habitude, chacun a sa propre fenêtre, à placer sur un autre écran si vous voulez. Panneaux détachés sort aussi l’inspecteur ou les signets. Un espace de travail mémorise votre disposition." => {
            "During the tour, tools open here. Usually, each one has its own window, which you can place on another screen. Detached panels also takes out the inspector or the bookmarks. A workspace remembers your layout."
        }
        "Voici les paramètres généraux, à la page des thèmes. Les autres pages règlent les raccourcis, la langue, les menus et les dossiers. L’une d’elles permet de tout remettre à neuf." => {
            "These are the general settings, on the themes page. The other pages set the shortcuts, the language, the menus and the folders. One of them can reset everything."
        }
        "Parcourez les pages à gauche." => "Browse the pages on the left.",
        "La palette trouve une commande par son nom. La visite a tapé « signet » : toutes les commandes sur les signets apparaissent. Les menus et le manuel contiennent aussi chaque fonction." => {
            "The palette finds a command by its name. The tour typed “bookmark”: every bookmark command appears. The menus and the manual also contain every function."
        }
        "Remplacez le texte par un autre mot." => "Replace the text with another word.",
        "signet" => "bookmark",
        "Bienvenue dans HexaForge" => "Welcome to HexaForge",
        "Le code en couleurs" => "Code in color",
        "La mini-carte : tout le fichier d’un coup d’œil" => {
            "The mini-map: the whole file at a glance"
        }
        "Cliquez dans la mini-carte." => "Click in the mini-map.",
        "La barre d’état" => "The status bar",
        "Elle donne la position du curseur, la taille de la sélection et celle du fichier." => {
            "It gives the cursor position, the selection size and the file size."
        }
        "Le clic droit" => "The right click",
        "Transformer des données" => "Transform data",
        "Enregistrer et exporter" => "Save and export",
        "Le menu Fichier enregistre une copie ou seulement la sélection, imprime, et exporte en Intel HEX, en correctif IPS ou en rapport. Récupérer des documents retrouve un travail non enregistré." => {
            "The File menu saves a copy or just the selection, prints, and exports to Intel HEX, an IPS patch or a report. Recover documents finds unsaved work."
        }
        "Extraire les textes cachés" => "Extract hidden text",
        "Se déplacer" => "Move around",
        "Les signets" => "Bookmarks",
        "Un signet marque une plage avec un nom, une couleur et une note. L’exemple en a un, visible dans la grille. Vos signets sont conservés d’une session à l’autre, sans modifier le fichier." => {
            "A bookmark marks a range with a name, a color and a note. The example has one, visible in the grid. Your bookmarks are kept between sessions without changing the file."
        }
        "Ce panneau compte chaque valeur d’octet. L’entropie mesure le désordre : très haute, elle signale souvent des données compressées ou chiffrées." => {
            "This panel counts each byte value. Entropy measures disorder: when very high, it often points to compressed or encrypted data."
        }
        "Comparer deux fichiers" => "Compare two files",
        "Ouvrir autre chose qu’un fichier" => "Open more than files",
        "Le menu Fichier lit aussi un disque ou un fichier distant par SSH. Son sous-menu Source reçoit des données d’un port série, du réseau ou d’un serveur GDB." => {
            "The File menu also reads a disk or a remote file over SSH. Its Source submenu receives data from a serial port, the network or a GDB server."
        }
        "Onglets et vues côte à côte" => "Tabs and side-by-side views",
        "Les projets" => "Projects",
        "Un projet regroupe plusieurs fichiers avec leurs positions, leurs signets et leurs analyses. Vous retrouvez tout en l’ouvrant." => {
            "A project gathers several files with their positions, bookmarks and analyses. Open it to find everything again."
        }
        "Disposer les fenêtres" => "Arrange windows",
        "La barre d’outils" => "The toolbar",
        "Elle réunit les commandes courantes. Laissez la souris sur un bouton pour voir son nom. Vous choisissez ses boutons dans les paramètres généraux." => {
            "It gathers everyday commands. Rest the mouse on a button to see its name. Choose its buttons in the general settings."
        }
        "Régler HexaForge à votre goût" => "Make HexaForge yours",
        "Si les textes sont trop petits, faites glisser cette réglette. Les boutons − et + avancent pas à pas." => {
            "If the text is too small, drag this slider. The − and + buttons move step by step."
        }
        "Agrandissez un peu, puis revenez à 100 %." => "Enlarge a little, then return to 100%.",
        "Préférences" => "Preferences",
        "Dossier des modèles" => "Models folder",
        "Grammaires Tree-sitter" => "Tree-sitter grammars",
        "Inclusions" => "Includes",
        "Ressources" => "Resources",
        "Aucun dossier configuré" => "No configured folders",
        "Les grammaires Tree-sitter sont chargées à la demande dans un processus temporaire." => {
            "Tree-sitter grammars are loaded on demand in a temporary process."
        }
        "Dossier actif" => "Active folder",
        "Grammaires détectées" => "Detected grammars",
        "Aucun dossier de grammaires actif." => "No active grammar folder.",
        "Grammaires utilisées pendant cette session" => "Grammars used in this session",
        "Aucune grammaire chargée pour le moment." => "No grammars loaded yet.",
        "Bibliothèques" => "Libraries",
        "Contributeurs" => "Contributors",
        "Révisions" => "Revisions",
        "Métadonnées Cargo" => "Cargo metadata",
        "Dépendances de compilation comprises" => "Includes build dependencies",
        "Paquet" => "Package",
        "Licence déclarée" => "Declared license",
        "Auteurs du dépôt local, regroupés par nom." => {
            "Authors in the local repository, grouped by name."
        }
        "Contributeur" => "Contributor",
        "Révisions Git intégrées à cette version, de la plus récente à la plus ancienne." => {
            "Git revisions included in this version, newest first."
        }
        "Révision" => "Revision",
        "Auteur" => "Author",
        "Résumé" => "Summary",
        "Filtrer la liste…" => "Filter list…",
        "PGCD, PPCM et Bézout" => "GCD, LCM and Bézout",
        "Division par multiplication" => "Division by multiplication",
        "Deux entiers · jusqu’à 64 bits de valeur et un signe" => {
            "Two integers · up to 64 magnitude bits and a sign"
        }
        "Expression invalide ou valeur absolue supérieure à 64 bits." => {
            "Invalid expression or magnitude exceeding 64 bits."
        }
        "PGCD" => "GCD",
        "PPCM" => "LCM",
        "Dépassement de 64 bits" => "64-bit overflow",
        "IDENTITÉ DE BÉZOUT" => "BÉZOUT’S IDENTITY",
        "Multiplicateur non nul de 64 bits attendu." => "Enter a nonzero 64-bit multiplier.",
        "Le produit décalé reste nul sur toute la plage." => {
            "The shifted product is zero over the entire range."
        }
        "Diviseur non nul attendu dans la largeur choisie." => {
            "Enter a nonzero divisor within the chosen width."
        }
        "Aucune multiplication simple exacte sur 64 bits pour cette largeur." => {
            "No exact 64-bit multiply and shift for this width."
        }
        "Le multiplicateur dépasse 64 bits." => "The multiplier exceeds 64 bits.",
        "DIVISION ENTIÈRE NON SIGNÉE" => "UNSIGNED INTEGER DIVISION",
        "Largeur de X" => "Width of X",
        "Depuis le diviseur" => "From divisor",
        "Depuis le multiplicateur" => "From multiplier",
        "Multiplicateur" => "Multiplier",
        "Diviseur" => "Divisor",
        "Décalage à droite" => "Right shift",
        "Résultats différents sur la plage choisie." => "Results differ within the chosen range.",
        "Tester ce contre-exemple" => "Try this counterexample",
        "Exact sur" => "Exact over",
        "Produit décalé" => "Shifted product",
        "X est hors de la plage choisie." => "X is outside the chosen range.",
        "Produit complet sur 128 bits, sans troncature avant le décalage." => {
            "Full 128-bit product without truncation before the shift."
        }
        "Programmes externes…" => "External programs…",
        "Programmes externes" => "External programs",
        "Programme" => "Program",
        "Nom" => "Name",
        "Source" => "Source",
        "Exécutable" => "Executable",
        "Dossier de travail facultatif" => "Optional working directory",
        "Arguments · une ligne par argument, sans guillemets ajoutés" => {
            "Arguments · one per line, no additional quotes"
        }
        "Curseur" => "Cursor",
        "Début" => "Start",
        "Longueur" => "Length",
        "Valeurs hexadécimales" => "Hexadecimal values",
        "Ajouter la base aux positions" => "Add the base address to offsets",
        "ARGUMENTS TRANSMIS" => "RESOLVED ARGUMENTS",
        "Aucun argument" => "No arguments",
        "Argument vide" => "Empty argument",
        "Ajoutez un programme pour lui transmettre le fichier et les positions de l’onglet actif." => {
            "Add a program to pass it the active tab’s file and offsets."
        }
        "Programmes enregistrés" => "Programs saved",
        "Rétablir la liste" => "Restore list",
        "Lancer" => "Run",
        "Découper et recombiner…" => "Split and combine…",
        "Découper et recombiner" => "Split and combine",
        "Découper" => "Split",
        "Recombiner" => "Combine",
        "Parcourir…" => "Browse…",
        "Dossier parent des parties" => "Parent folder for parts",
        "Écriture en cours…" => "Writing…",
        "Terminé" => "Completed",
        "Charger ces parties pour les recombiner" => "Load these parts for combining",
        "SOURCE" => "SOURCE",
        "Onglet actif" => "Active tab",
        "Choisir un fichier…" => "Choose a file…",
        "Les modifications non enregistrées sont incluses." => "Unsaved changes are included.",
        "Taille maximale par partie" => "Maximum size per part",
        "Préréglages" => "Presets",
        "partie" => "part",
        "parties" => "parts",
        "Dernière partie" => "Last part",
        "Nouveau dossier des parties" => "New folder for parts",
        "Les parties sont numérotées à partir de part.001. Le dossier doit être nouveau." => {
            "Parts are numbered from part.001. Choose a new folder."
        }
        "Découpage" => "Splitting",
        "Recombinaison" => "Combining",
        "Vider" => "Clear",
        "Ajoutez les fichiers dans l’ordre souhaité." => "Add files in the desired order.",
        "Nouveau fichier de destination" => "New output file",
        "Les fichiers existants sont conservés." => "Existing files are preserved.",
        "Retour visuel" => "Word wrap",
        "Espaces" => "Whitespace",
        "Numéros de ligne" => "Line numbers",
        "Règle" => "Ruler",
        "Surligner les occurrences de la sélection" => "Highlight occurrences of the selection",
        "Sélection continue sur une ligne, jusqu’à 1 024 octets" => {
            "Single-line selection, up to 1,024 bytes"
        }
        "Respecter la casse" => "Match case",
        "Mot entier" => "Whole word",
        "Tabulation" => "Tab width",
        "Longueur maximale" => "Maximum length",
        "Arbre" => "Tree",
        "Grammaires et arbre syntaxique" => "Grammars and syntax tree",
        "Maj + clic dans la marge agit sur les blocs imbriqués." => {
            "Shift-click the gutter to include nested blocks."
        }
        "Mixtes" => "Mixed",
        "Ligne" => "Line",
        "ligne" => "line",
        "lignes" => "lines",
        "Sans titre" => "Untitled",
        "Informations sur le fichier" => "File information",
        "Fermer  ·  Échap" => "Close  ·  Esc",
        "Fenêtré  ·  F11" => "Windowed  ·  F11",
        "Plein écran  ·  F11" => "Full screen  ·  F11",
        "Identification en cours…" => "Identifying file…",
        "octets" => "bytes",
        "Extensions du fichier" => "File extensions",
        "Échantillon analysé" => "Sample inspected",
        "Modèles compatibles" => "Matching models",
        "Catalogue indisponible" => "Catalog unavailable",
        "Début du fichier" => "Start of file",
        "Copier l’aperçu" => "Copy preview",
        "Vide" => "Empty",
        "Aucune donnée à identifier" => "No data to identify",
        "Signature inconnue" => "Unknown signature",
        "Identification" => "Identification",
        "Recherche et résultats" => "Search and results",
        "Recherches spécialisées" => "Specialized searches",
        "Inspecteur et structure" => "Inspector and structure",
        "Aucun panneau visible" => "No visible panels",
        "Panneaux détachés" => "Detached panels",
        "Modèle ▾" => "Model ▾",
        "Modèle lié ▾" => "Linked model ▾",
        "Cible ▾" => "Target ▾",
        "ASSOCIER AU FICHIER" => "LINK TO FILE",
        "ASSOCIÉ À CE FICHIER" => "LINKED TO THIS FILE",
        "OUVERTS" => "OPEN",
        "RÉCENTS" => "RECENT",
        "INSTALLÉS" => "INSTALLED",
        "DERNIER CHOIX" => "LAST CHOICE",
        "Sans modèle" => "No model",
        "Aucun modèle" => "No model",
        "Actualiser" => "Refresh",
        "Filtrer par nom" => "Filter by name",
        "Ouvrez un fichier cible." => "Open a target file.",
        " lignes" => " rows",
        "+ Ajouter une règle" => "+ Add rule",
        "42 ou 10..42" => "42 or 10..42",
        "ACCÈS AUX SERVICES EN LIGNE" => "ONLINE SERVICES",
        "ADRESSE" => "ADDRESS",
        "Accueil" => "Home",
        "Adresses affichées" => "Displayed addresses",
        "Adresses affichées…" => "Displayed addresses…",
        "Paramètres généraux" => "General settings",
        "Paramètres généraux…" => "General settings…",
        "PARAMÈTRES GÉNÉRAUX" => "GENERAL SETTINGS",
        "Interface et fenêtres" => "Interface and windows",
        "Barres d’outils et menus" => "Toolbars and menus",
        "Fichiers et modèles" => "Files and templates",
        "Dossiers et services" => "Folders and services",
        "Outils" => "Tools",
        "Modèles et scripts" => "Templates and scripts",
        "Extensions" => "Extensions",
        "Réglages appliqués" => "Settings applied",
        "Appliquez ou annulez les changements avant de changer de page." => {
            "Apply or cancel the changes before switching pages."
        }
        "FICHIERS" => "FILES",
        "Nom du thème" => "Theme name",
        "Ajouter à mes thèmes" => "Add to my themes",
        "Enregistrer ces couleurs dans un nouveau fichier" => "Save these colours in a new file",
        "Ouvrir le dossier des thèmes" => "Open the themes folder",
        "SOMBRES" => "DARK",
        "CLAIRS" => "LIGHT",
        "Ambre" => "Amber",
        "Charbon" => "Charcoal",
        "Noir" => "Black",
        "Sapin" => "Fir",
        "Papier" => "Paper",
        "Brume" => "Mist",
        "Sable" => "Sand",
        "Sauge" => "Sage",
        "Abysses" => "Abyss",
        "Affichage" => "View",
        "Afficher la mini-carte" => "Show minimap",
        "Afficher les fenêtres détachées dans la barre des tâches" => {
            "Show detached windows in the taskbar"
        }
        "Afficher les onglets même pour une seule vue" => {
            "Always show tabs, even for a single view"
        }
        "Aide" => "Help",
        "Ajouter" => "Add",
        "Ajouter des fichiers" => "Add files",
        "Ajouter des fichiers…" => "Add files…",
        "Ajouter le fichier courant" => "Add current file",
        "Ajouter tous les fichiers ouverts" => "Add all open files",
        "Ajouter un signet" => "Add bookmark",
        "Ajouter un signet…" => "Add bookmark…",
        "Ajouter…" => "Add…",
        "Alignement" => "Alignment",
        "Aller à" => "Go to",
        "Aller à / sélectionner" => "Go to / select",
        "Aller à / sélectionner…" => "Go to / select…",
        "Aller à ce secteur" => "Go to this sector",
        "Aller à la déclaration" => "Go to declaration",
        "Analyses détachées" => "Detached analyses",
        "Analyses détachées…" => "Detached analyses…",
        "Annuler" => "Cancel",
        "Annulée" => "Canceled",
        "Apparence" => "Appearance",
        "Apparence…" => "Appearance…",
        "Appliquer" => "Apply",
        "Appliquer le modèle" => "Apply template",
        "Appliquer un correctif IPS ou IPS32" => "Apply IPS or IPS32 patch",
        "Appliquer un correctif IPS ou IPS32…" => "Apply IPS or IPS32 patch…",
        "Arrêter le débogage" => "Stop debugging",
        "Arrêter le suivi" => "Stop following",
        "Astuce" => "Tip",
        "Au centre" => "Center",
        "Au fil de la frappe" => "Search as you type",
        "Au pointeur" => "At pointer",
        "Aucun fichier récent" => "No recent files",
        "Aucun projet récent" => "No recent projects",
        "Aucun résultat" => "No results",
        "Aucun événement correspondant." => "No matching events.",
        "Aucune commande ni aucun onglet correspondant." => "No matching commands or tabs.",
        "Aucune recherche dans cet onglet" => "No searches in this tab",
        "Aucune requête vers un service en ligne." => "No online service requests.",
        "Autorisation requise" => "Permission required",
        "Avancer sans entrer" => "Step over",
        "Avertissement" => "Warning",
        "BARRE DE TITRE" => "TITLE BAR",
        "Bas" => "Down",
        "Basculer le point d’arrêt" => "Toggle breakpoint",
        "Basculer un signet rapide" => "Toggle quick bookmark",
        "Booléen" => "Boolean",
        "Cache temporaire" => "Temporary cache",
        "Calculatrice" => "Calculator",
        "Calculatrice…" => "Calculator…",
        "Calculer" => "Calculate",
        "Convertisseurs" => "Converters",
        "Décoder un symbole" => "Demangle a symbol",
        "Automatique" => "Automatic",
        "SYMBOLE" => "SYMBOL",
        "Exemples" => "Examples",
        "Symbole supérieur à 4 096 octets." => "Symbol exceeds 4,096 bytes.",
        "Sélectionnez un symbole de 1 à 4 096 octets." => "Select a symbol of 1 to 4,096 bytes.",
        "Symbole non reconnu ou format non pris en charge." => {
            "Unrecognized symbol or unsupported format."
        }
        "Table ASCII" => "ASCII table",
        "Octet absent ou hors ASCII." => "Missing or non-ASCII byte.",
        "Car." => "Char.",
        "Binaire" => "Binary",
        "Sélecteur de couleur" => "Color picker",
        "Couleur CSS, vecteur ou pourcentages attendus." => {
            "Enter a CSS color, vector or percentages."
        }
        "Vecteur" => "Vector",
        "Pourcentage" => "Percentage",
        "Nom CSS" => "CSS name",
        "Aucun nom exact" => "No exact name",
        "Test de remplacement regex" => "Regex replacement tester",
        "Expression" => "Pattern",
        "Remplacement" => "Replacement",
        "Ignorer la casse" => "Ignore case",
        "Multiligne" => "Multiline",
        "Tester" => "Test",
        "Correspondances" => "Matches",
        "UTF-8 · 16 Kio · 512 correspondances maximum" => "UTF-8 · 16 KiB · Up to 512 matches",
        "Sélectionnez entre 1 octet et 16 Kio." => "Select 1 byte to 16 KiB.",
        "La sélection doit être en UTF-8." => "The selection must be UTF-8.",
        "Texte supérieur à 16 Kio." => "Text exceeds 16 KiB.",
        "Plus de 512 correspondances. Réduisez le texte." => {
            "More than 512 matches. Shorten the sample."
        }
        "Résultat supérieur à 64 Kio." => "Output exceeds 64 KiB.",
        "Droits UNIX" => "UNIX permissions",
        "Flottants IEEE 754" => "IEEE 754 floating point",
        "Permutation d’octets" => "Byte swap",
        "Octal" => "Octal",
        "Lecture" => "Read",
        "Écriture" => "Write",
        "Exécution" => "Execute",
        "Spécial" => "Special",
        "Propriétaire" => "Owner",
        "Groupe" => "Group",
        "Autres" => "Others",
        "Saisissez trois ou quatre chiffres de 0 à 7." => {
            "Enter three or four digits from 0 to 7."
        }
        "Neuf caractères attendus, par exemple rwxr-xr-x." => {
            "Enter nine characters, such as rwxr-xr-x."
        }
        "S et T indiquent un bit spécial sans le droit d’exécution." => {
            "S and T mean a special bit is set without execute permission."
        }
        "Bloc entier" => "Entire block",
        "HEXADÉCIMAL" => "HEXADECIMAL",
        "Depuis la sélection" => "From selection",
        "RÉSULTAT" => "RESULT",
        "Réutiliser" => "Reuse",
        "Octets hexadécimaux attendus." => "Enter hexadecimal bytes.",
        "Indiquez de 1 à 256 octets." => "Enter 1 to 256 bytes.",
        "Le dernier groupe est incomplet." => "The last group is incomplete.",
        "Sélection supérieure à 256 octets." => "The selection exceeds 256 bytes.",
        "Sélectionnez des octets dans le document." => "Select bytes in the document.",
        "Lecture incomplète à cette position." => "Not enough readable bytes at this position.",
        "Décimal" => "Decimal",
        "Hexadécimal" => "Hexadecimal",
        "Zéro" => "Zero",
        "Normalisé" => "Normal",
        "Sous-normal" => "Subnormal",
        "Infini" => "Infinity",
        "NaN silencieux" => "Quiet NaN",
        "NaN signalant" => "Signaling NaN",
        "Négatif" => "Negative",
        "Exposant" => "Exponent",
        "Mantisse" => "Mantissa",
        "Détails" => "Details",
        "Lire dans le document" => "Read from document",
        "Permuter" => "Swap bytes",
        "Valeur flottante incomplète ou invalide." => {
            "Incomplete or invalid floating-point value."
        }
        "Valeur hexadécimale invalide pour cette largeur." => {
            "Invalid hexadecimal value for this width."
        }
        "Changer de groupe" => "Move to group",
        "Charger une table de décodage" => "Load decoding table",
        "Charger une table de décodage…" => "Load decoding table…",
        "Chaîne de caractères" => "Text string",
        "Chemin complet" => "Full path",
        "Choisir" => "Choose",
        "Choisir…" => "Choose…",
        "Collage spécial" => "Paste special",
        "Collage spécial…" => "Paste special…",
        "Coller" => "Paste",
        "Coller comme texte" => "Paste as text",
        "Coller comme texte UTF-8" => "Paste as UTF-8 text",
        "Coller…" => "Paste…",
        "Commande, onglet ou raccourci…" => "Command, tab or shortcut…",
        "Commandes" => "Commands",
        "Commenter les lignes avec //" => "Comment lines with //",
        "Comparaison binaire" => "Binary comparison",
        "Composant" => "Component",
        "Composant et message" => "Component and message",
        "Compter seulement" => "Count only",
        "Configurer la grille" => "Configure grid",
        "Connexion directe" => "Direct connection",
        "Convertir le texte" => "Convert text",
        "Convertir le texte…" => "Convert text…",
        "Copier" => "Copy",
        "Copier la valeur" => "Copy value",
        "Copier le chemin" => "Copy path",
        "Copier sous" => "Copy as",
        "Copier en tant que" => "Copy as…",
        "Coller en tant que" => "Paste as",
        "Suivre la sélection" => "Follow selection",
        "Séparateur" => "Separator",
        "Redimensionner…" => "Resize…",
        "Insérer des octets…" => "Insert bytes…",
        "Remplir…" => "Fill…",
        "Supprimer la sélection" => "Delete selection",
        "Trouver les occurrences de la sélection" => "Find occurrences of the selection",
        "Copier · Hexadécimal" => "Copy · Hexadecimal",
        "Copier · Vue hexadécimale" => "Copy · Hex view",
        "Copier · Chaîne ASCII" => "Copy · ASCII string",
        "Copier · Texte UTF-8" => "Copy · UTF-8 text",
        "Copier · Chaîne échappée" => "Copy · Escaped string",
        "Copier · Base64" => "Copy · Base64",
        "Copier · Adresse" => "Copy · Address",
        "Copier · HTML" => "Copy · HTML",
        "Copier · Tableau C" => "Copy · C array",
        "Copier · Tableau C++" => "Copy · C++ array",
        "Copier · Tableau C#" => "Copy · C# array",
        "Copier · Tableau Rust" => "Copy · Rust array",
        "Copier · Tableau Python" => "Copy · Python array",
        "Copier · Tableau Java" => "Copy · Java array",
        "Copier · Tableau JavaScript" => "Copy · JavaScript array",
        "Copier · Tableau Go" => "Copy · Go array",
        "Copier · Tableau Swift" => "Copy · Swift array",
        "Copier · Tableau Pascal" => "Copy · Pascal array",
        "Copier · Tableau Lua" => "Copy · Lua array",
        "Copier · Tableau Crystal" => "Copy · Crystal array",
        "Copier sous…" => "Copy as…",
        "Copies de sécurité" => "Backups",
        "Correctifs binaires" => "Binary patches",
        "Couper" => "Cut",
        "Créer depuis la session" => "Create from session",
        "Créer depuis la session…" => "Create from session…",
        "Créer des fenêtres système indépendantes" => "Create independent system windows",
        "Créer un projet" => "Create project",
        "Créer un projet…" => "Create project…",
        "Créer une copie de sécurité avant le remplacement" => {
            "Back up files before replacing them"
        }
        "Dans la grille, Alt et un glissement de souris sélectionnent plusieurs colonnes." => {
            "Hold Alt and drag in the grid to select multiple columns."
        }
        "Dans la sélection d’origine" => "Within original selection",
        "Depuis le curseur" => "From cursor",
        "Depuis le dernier enregistrement" => "Since last save",
        "Descendre" => "Move down",
        "Descendre les lignes" => "Move lines down",
        "Dialogues" => "Dialogs",
        "Direct" => "Live",
        "Dossier proposé par le système" => "System default folder",
        "Dossier temporaire du système" => "System temporary folder",
        "Dossiers" => "Folders",
        "Dossiers de ressources" => "Resource folders",
        "Droite" => "Right",
        "Dupliquer la sélection ou la ligne" => "Duplicate selection or line",
        "Dupliquer la vue" => "Duplicate view",
        "Débogage" => "Debug",
        "Déboguer le modèle de cet onglet" => "Debug template in this tab",
        "Déc" => "Dec",
        "Décaler la sélection en arrière" => "Shift selection backward",
        "Décaler la sélection en avant" => "Shift selection forward",
        "Décommenter les lignes" => "Uncomment lines",
        "Démarrage" => "Startup",
        "Démarrer" => "Get started",
        "Dépôt local de modèles" => "Local template repository",
        "Désindenter les lignes" => "Unindent lines",
        "Détacher la vue" => "Detach view",
        "EMPLACEMENTS LOCAUX" => "LOCAL FOLDERS",
        "Effacer" => "Clear",
        "Effacer le filtre" => "Clear filter",
        "Effacer le journal" => "Clear log",
        "Effacer le mot précédent" => "Delete previous word",
        "Effacer le mot suivant" => "Delete next word",
        "Effacer les bornes" => "Clear markers",
        "Effacer les résultats" => "Clear results",
        "Effacer l’historique" => "Clear history",
        "En arrière" => "Back",
        "En avant" => "Forward",
        "En bas" => "Below",
        "En cascade" => "Cascade",
        "Encodage" => "Encoding",
        "Enregistrer" => "Save",
        "Enregistrer la sélection" => "Save selection",
        "Enregistrer la sélection…" => "Save selection…",
        "Enregistrer le projet" => "Save project",
        "Enregistrer le projet sous" => "Save project as",
        "Enregistrer le projet sous…" => "Save project as…",
        "Enregistrer sous" => "Save as",
        "Enregistrer sous…" => "Save as…",
        "Enregistrer une copie" => "Save a copy",
        "Enregistrer une copie…" => "Save a copy…",
        "Enregistrez une session en projet pour retrouver vos sources et vos sélections." => {
            "Save the session as a project to restore your sources and selections."
        }
        "Entrer dans l’appel" => "Step into",
        "Entrée pour valider    ·    @ onglets    ·    > adresse    ·    = calcul    ·    /web adresse web    ·    $ programme" => {
            "Enter to confirm    ·    @ tabs    ·    > address    ·    = calculate    ·    /web URL    ·    $ program"
        }
        "Environnement" => "Environment",
        "Erreur" => "Error",
        "Espaces de travail" => "Workspaces",
        "Espaces de travail…" => "Workspaces…",
        "Exemple   (taille - offset) / 4" => "Example   (taille - offset) / 4",
        "Explorateur" => "Explorer",
        "Explorateur de projets" => "Project explorer",
        "Exporter" => "Export",
        "Exporter Intel HEX ou Motorola S-Record" => "Export Intel HEX or Motorola S-Record",
        "Exporter avec un format" => "Export to format",
        "Exporter avec un format…" => "Export to format…",
        "Exporter les signets CSV" => "Export CSV bookmarks",
        "Exporter les signets ImHex" => "Export ImHex bookmarks",
        "Exporter un correctif IPS" => "Export IPS patch",
        "Exporter un correctif IPS32" => "Export IPS32 patch",
        "Exporter un rapport Markdown" => "Export Markdown report",
        "Exporter une copie autonome" => "Export standalone copy",
        "Exporter une copie autonome…" => "Export standalone copy…",
        "Exporter vers 010 Editor" => "Export to 010 Editor",
        "Exporter…" => "Export…",
        "Expressions régulières" => "Regular expressions",
        "Expressions régulières…" => "Regular expressions…",
        "Extraire des chaînes" => "Extract strings",
        "Extraire des chaînes…" => "Extract strings…",
        "Exécuter jusqu’au curseur" => "Run to cursor",
        "Exécuter le modèle de cet onglet" => "Run template in this tab",
        "FENÊTRES DÉTACHÉES" => "DETACHED WINDOWS",
        "Faux" => "False",
        "Fenêtre" => "Window",
        "Fenêtres et ouverture des fichiers" => "Windows and file opening",
        "Fermer" => "Close",
        "Fermer la recherche" => "Close search",
        "Fermer la vue" => "Close view",
        "Fermer le projet" => "Close project",
        "Fermer les autres onglets" => "Close other tabs",
        "Fermer l’onglet" => "Close tab",
        "Fichier" => "File",
        "Fichiers" => "Files",
        "Fichiers récents" => "Recent files",
        "Filtrer par composant ou message…" => "Filter by component or message…",
        "Format et modèles suggérés" => "Format and suggested templates",
        "Insérer une date, une heure ou une couleur" => "Insert date, time or color",
        "Insérer une date, une heure ou une couleur…" => "Insert date, time or color…",
        "Date et heure" => "Date and time",
        "Date, heure et couleur" => "Date, time and color",
        "Couleur" => "Color",
        "Heure locale" => "Local time",
        "Format" => "Format",
        "La date et l’heure restent fixes jusqu’à Actualiser." => {
            "Date and time stay fixed until you refresh."
        }
        "Remplacer la sélection par" => "Replace selection with",
        "Insérer au curseur" => "Insert at cursor",
        "Insérer" => "Insert",
        "Format de date ou d’heure invalide." => "Invalid date or time format.",
        "Le document ou sa sélection a changé." => "The document or its selection has changed.",
        "Corrigez la couleur avant l’insertion." => "Correct the color before inserting it.",
        "Formater le texte" => "Format text",
        "Formater le texte…" => "Format text…",
        "Fréquences et entropie" => "Frequency and entropy",
        "GROUPE CIBLE DES FICHIERS OUVERTS" => "DESTINATION FOR OPENED FILES",
        "Gravité" => "Severity",
        "Grille" => "Grid",
        "Groupe actif" => "Current group",
        "Groupe et nom" => "Group and name",
        "Groupes" => "Groups",
        "Gérer les fichiers" => "Manage files",
        "Gérer les fichiers…" => "Manage files…",
        "Haut" => "Up",
        "HexaForge seul" => "HexaForge only",
        "Historique" => "History",
        "Historique des opérations" => "Operation history",
        "Historique des sauts" => "Jump history",
        "Hors ligne" => "Offline",
        "Ignorer la casse ASCII" => "Ignore ASCII case",
        "Importer" => "Import",
        "Importer HEX ou S-Record" => "Import HEX or S-Record",
        "Importer Intel HEX ou S-Record" => "Import Intel HEX or S-Record",
        "Importer Intel HEX ou S-Record…" => "Import Intel HEX or S-Record…",
        "Importer des données textuelles" => "Import text data",
        "Importer des données textuelles…" => "Import text data…",
        "Importer des signets" => "Import bookmarks",
        "Importer des signets…" => "Import bookmarks…",
        "Importer un fichier modifié" => "Import modified file",
        "Importer un fichier modifié…" => "Import modified file…",
        "Importer une image" => "Import image",
        "Importer…" => "Import…",
        "Inclusions de modèles" => "Template includes",
        "Indenter les lignes" => "Indent lines",
        "Insertion / écrasement" => "Insert / overwrite",
        "Inspecteur" => "Inspector",
        "Interrompre à la prochaine instruction" => "Pause at next instruction",
        "Inverser les bits" => "Invert bits",
        "Jokers de longueur variable" => "Variable-length wildcards",
        "Jokers de longueur variable…" => "Variable-length wildcards…",
        "Journal" => "Log",
        "Journal de diagnostic" => "Diagnostic log",
        "Journal désactivé" => "Log disabled",
        "Journal indisponible" => "Log unavailable",
        "LIGNE" => "LINE",
        "La palette retrouve une commande, un onglet avec @ ou une adresse avec >." => {
            "Use the palette to find a command, a tab with @ or an address with >."
        }
        "La première règle correspondante s’applique. Séparez les masques par un point-virgule." => {
            "The first matching rule applies. Separate patterns with a semicolon."
        }
        "La récupération automatique est désactivée" => "Automatic recovery disabled",
        "La vue texte partage l’historique d’annulation avec la grille hexadécimale." => {
            "The text view and hex grid share the same undo history."
        }
        "Langue" => "Language",
        "Le bureau peut imposer la position et la visibilité dans la barre des tâches." => {
            "The desktop may override window positions and taskbar visibility."
        }
        "Le suivi exige un fichier sans historique d’édition." => {
            "Following requires a file with no edit history."
        }
        "Lecture seule" => "Read-only",
        "Les textes non traduits restent en français." => "Untranslated text stays in French.",
        "Lettres et chiffres Unicode, tiret bas" => "Unicode letters, numbers and underscore",
        "Lignes et texte" => "Lines and text",
        "Limiter la liste à" => "Limit results to",
        "Liste des signets" => "Bookmark list",
        "L’application externe lit la version sur disque." => {
            "The external application reads the version on disk."
        }
        "MOT 16" => "WORD 16",
        "Manuel" => "Manual",
        "Marquer la fin" => "Mark end",
        "Marquer le début" => "Mark start",
        "Masquer cette ligne" => "Hide this row",
        "Masquer la mini-carte" => "Hide minimap",
        "Masquer la pagination" => "Hide pagination",
        "Mettre en majuscules" => "Uppercase",
        "Mettre en minuscules" => "Lowercase",
        "Mettre le fichier à la corbeille" => "Move file to trash",
        "Mettre le fichier à la corbeille…" => "Move file to trash…",
        "Mettre les initiales en majuscules" => "Title case",
        "Migrer un ancien projet ImHex" => "Migrate a legacy ImHex project",
        "Migrer un ancien projet ImHex…" => "Migrate a legacy ImHex project…",
        "Mini-carte" => "Minimap",
        "Mio" => "MiB",
        "Mode insertion" => "Insert mode",
        "Modifier une plage" => "Edit range",
        "Modifier une plage…" => "Edit range…",
        "Modifié" => "Modified",
        "Modèle" => "Template",
        "Modèles binaires" => "Binary templates",
        "Monter" => "Move up",
        "Monter les lignes" => "Move lines up",
        "Mots entiers" => "Whole words",
        "Mémoire résidente" => "Resident memory",
        "Mémoriser les fichiers" => "Remember files",
        "Même taille que la sélection" => "Match selection size",
        "Nom de l’onglet" => "Tab name",
        "Nom ou chemin du fichier…" => "File name or path…",
        "Nombre" => "Number",
        "Nombres" => "Numbers",
        "Tout" => "All",
        "Format des dates" => "Date format",
        "Sélectionner ces octets" => "Select these bytes",
        "Premier bloc de même taille" => "First block of this size",
        "Bloc précédent de même taille" => "Previous block of this size",
        "Bloc suivant de même taille" => "Next block of this size",
        "Dernier bloc de même taille" => "Last block of this size",
        "Notes de version" => "Release notes",
        "Nouveau" => "New",
        "Nouveau document" => "New document",
        "Nouveautés de cette version" => "What’s new",
        "Nouvelle fenêtre" => "New window",
        "Octet différent précédent" => "Previous different byte",
        "Octet différent suivant" => "Next different byte",
        "Onglet" => "Tab",
        "Onglets" => "Tabs",
        "Options de démarrage" => "Startup options",
        "Opérations numériques" => "Numeric operations",
        "Opérations numériques…" => "Numeric operations…",
        "Ordre des octets du document" => "Document byte order",
        "Ouverture" => "Opening",
        "Ouverture…" => "Opening…",
        "Ouvrir" => "Open",
        "Ouvrir avec l’application système" => "Open with system application",
        "Ouvrir la sélection dans un onglet" => "Open selection in a tab",
        "Ouvrir le dossier" => "Open folder",
        "Ouvrir sans import automatique" => "Open without automatic import",
        "Ouvrir sans import automatique…" => "Open without automatic import…",
        "Ouvrir un dossier comme projet" => "Open folder as project",
        "Ouvrir un dossier comme projet…" => "Open folder as project…",
        "Ouvrir un fichier" => "Open file",
        "Ouvrir un fichier…" => "Open file…",
        "Ouvrir un projet" => "Open project",
        "Ouvrir un projet…" => "Open project…",
        "Ouvrir…" => "Open…",
        "PROCESSUS HEXAFORGE" => "HEXAFORGE PROCESS",
        "Pagination de la grille" => "Grid pagination",
        "Pagination de la grille…" => "Grid pagination…",
        "Palette de commandes" => "Command palette",
        "Palette de commandes dans la barre de titre" => {
            "Show the command palette in the title bar"
        }
        "Palette de commandes…" => "Command palette…",
        "Par défaut" => "Default",
        "Permuter les extrémités" => "Swap selection ends",
        "Personnaliser la barre d’outils" => "Customize toolbar",
        "Pic" => "Peak",
        "Plein écran" => "Full screen",
        "Agrandir l’interface" => "Enlarge the interface",
        "Réduire l’interface" => "Shrink the interface",
        "Rétablir l’échelle à 100 %" => "Restore the scale to 100%",
        "Échelle de l’interface" => "Interface scale",
        "Afficher la réglette d’échelle en bas à droite" => {
            "Show the scale slider in the bottom right corner"
        }
        "Plier ou déplier le bloc" => "Fold or unfold block",
        "Position initiale" => "Initial position",
        "Pour sélectionner un bloc précis, saisissez son adresse puis sa longueur dans la barre de navigation." => {
            "To select a block, enter its address and length in the navigation bar."
        }
        "Presse-papiers" => "Clipboard",
        "Principal" => "Main",
        "Projet" => "Project",
        "Projets" => "Projects",
        "Projets récents" => "Recent projects",
        "Propriétés" => "Properties",
        "Propriétés…" => "Properties…",
        "Protégé" => "Protected",
        "Proxy manuel" => "Manual proxy",
        "Précédent" => "Previous",
        "Préférences de fichiers" => "File preferences",
        "Préparer un courriel" => "Prepare email",
        "Préparer un courriel…" => "Prepare email…",
        "Puis précédent" => "Then previous",
        "Puis suivant" => "Then next",
        "Quitter" => "Quit",
        "Quitter le mode colonnes" => "Exit column mode",
        "Quitter le plein écran" => "Exit full screen",
        "Raccourcis clavier" => "Keyboard shortcuts",
        "Raccourcis clavier…" => "Keyboard shortcuts…",
        "Rapport Markdown" => "Markdown report",
        "Rapport Markdown…" => "Markdown report…",
        "Recharger" => "Reload",
        "Recharger…" => "Reload…",
        "Recherche" => "Search",
        "Rechercher" => "Find",
        "Rechercher dans les fichiers" => "Find in files",
        "Rechercher dans les fichiers…" => "Find in files…",
        "Rechercher des constantes" => "Find constants",
        "Rechercher des constantes…" => "Find constants…",
        "Rechercher les octets sélectionnés" => "Find selected bytes",
        "Rechercher…" => "Find…",
        "Rejoindre le délimiteur associé" => "Go to matching delimiter",
        "Remplacer" => "Replace",
        "Remplacer et rechercher vers la fin" => "Replace and find next",
        "Remplacer et rechercher vers le début" => "Replace and find previous",
        "Remplacer la sélection cochée" => "Replace checked results",
        "Remplacer les espaces par des tabulations" => "Convert spaces to tabs",
        "Remplacer les tabulations par des espaces" => "Convert tabs to spaces",
        "Remplacer par" => "Replace with",
        "Remplacer…" => "Replace…",
        "Renommer le fichier sur disque" => "Rename file on disk",
        "Renommer le fichier sur disque…" => "Rename file on disk…",
        "Renommer l’onglet" => "Rename tab",
        "Renommer l’onglet…" => "Rename tab…",
        "Renverser l’ordre des bits par octet" => "Reverse bit order per byte",
        "Reprendre le modèle" => "Resume template",
        "Reprendre l’édition" => "Resume editing",
        "Reprendre à l’autre extrémité" => "Wrap around",
        "Retirer" => "Remove",
        "Retirer les espaces en fin de ligne" => "Trim trailing whitespace",
        "Retirer les lignes vides" => "Remove blank lines",
        "Retour" => "Back",
        "Règles de couleur" => "Color rules",
        "Règles de couleur…" => "Color rules…",
        "Règles de surlignage" => "Highlight rules",
        "Règles de surlignage…" => "Highlight rules…",
        "Réappliquer le formatage" => "Reapply formatting",
        "Récents" => "Recent",
        "Récupération automatique activée" => "Automatic recovery enabled",
        "Récupérer des documents" => "Recover documents",
        "Récupérer des documents et consulter le diagnostic" => {
            "Recover documents and view diagnostics"
        }
        "Récupérer des documents…" => "Recover documents…",
        "Réglages de l’explorateur" => "Explorer settings",
        "Réglages de l’explorateur…" => "Explorer settings…",
        "Réglages des fenêtres" => "Window settings",
        "Réglages des fenêtres…" => "Window settings…",
        "Réinitialiser" => "Reset",
        "Réinitialiser l’inspecteur" => "Reset inspector",
        "Réinitialiser…" => "Reset…",
        "TOUT REMETTRE À NEUF" => "START OVER",
        "Indisponible en mode de secours." => "Unavailable in safe mode.",
        "Réinitialisation prévue. Fermez toutes les fenêtres d’HexaForge, puis relancez-le." => {
            "Reset scheduled. Close every HexaForge window, then start it again."
        }
        "Annuler la réinitialisation" => "Cancel the reset",
        "Au prochain démarrage, réglages, signets, points d’arrêt, favoris, autorisations, extensions, thèmes et modèles installés seront mis de côté dans un dossier d’archive. Vos documents et les journaux de récupération ne changent pas." => {
            "At the next launch, settings, bookmarks, breakpoints, favorites, permissions, extensions, themes and installed templates will be set aside in an archive folder. Your documents and the recovery journals do not change."
        }
        "Retrouvez HexaForge comme à la première installation. L’ancien profil est archivé, pas effacé." => {
            "Get HexaForge back as first installed. The previous profile is archived, not erased."
        }
        "Afficher les fichiers texte en mode texte" => "Show text files in text mode",
        "Le contenu décide, pas l’extension. Au-delà de 64 Mio, le fichier s’ouvre en hexadécimal." => {
            "Contents decide, not the extension. Above 64 MiB, the file opens in hexadecimal."
        }
        "Utiliser la grammaire intégrée" => "Use the built-in grammar",
        "Décochez pour revenir à la coloration simple" => {
            "Clear to return to simple highlighting"
        }
        "Pas de grammaire intégrée pour ce langage. La coloration simple reste active." => {
            "No built-in grammar for this language. Simple highlighting stays active."
        }
        "Grammaires intégrées" => "Built-in grammars",
        "Tout réinitialiser…" => "Reset everything…",
        "Profil remis à neuf. L’ancien est conservé dans" => {
            "Profile reset. The previous one is kept in"
        }
        "Répéter le déplacement" => "Repeat move",
        "Rétablir" => "Reset",
        "Rétablir les lignes masquées" => "Restore hidden rows",
        "Réunir les groupes" => "Merge groups",
        "SECTEUR + OCTET" => "SECTOR + BYTE",
        "Saisissez une adresse absolue ou relative au curseur." => {
            "Enter an absolute address or an offset from the cursor."
        }
        "Sans groupe principal ouvert, le premier fichier du second volet ouvre le groupe principal." => {
            "If the main group is empty, the first file for the second pane opens in the main group."
        }
        "Scinder en bas" => "Split below",
        "Scinder à droite" => "Split right",
        "Second volet" => "Second pane",
        "Secteur précédent" => "Previous sector",
        "Secteur suivant" => "Next sector",
        "Sens" => "Direction",
        "Services en ligne" => "Online services",
        "Signet précédent" => "Previous bookmark",
        "Signet rapide" => "Quick bookmark",
        "Signet suivant" => "Next bookmark",
        "Signets" => "Bookmarks",
        "Sommes de contrôle et empreintes" => "Checksums and hashes",
        "Sortir de l’appel" => "Step out",
        "Structure binaire" => "Binary structure",
        "Suffixes de type 010 Editor" => "010 Editor type suffixes",
        "Suivant" => "Next",
        "Suivante" => "Next",
        "Suivre cette adresse" => "Follow this address",
        "Suivre le fichier en direct" => "Follow file changes",
        "Supprimer" => "Delete",
        "Supprimer jusqu’à la fin de ligne" => "Delete to end of line",
        "Supprimer les lignes" => "Delete lines",
        "Supprimer…" => "Delete…",
        "Surligner le menu lors d’un raccourci clavier" => {
            "Highlight the menu when using a keyboard shortcut"
        }
        "Synchroniser le défilement" => "Synchronize scrolling",
        "Système" => "System",
        "Sélection" => "Selection",
        "Sélection comme adresse BE" => "Selection as BE address",
        "Sélection comme adresse LE" => "Selection as LE address",
        "Sélection décodée" => "Decoded selection",
        "Sélection rectangulaire" => "Rectangular selection",
        "Sélectionner entre les bornes" => "Select between markers",
        "Sélectionner la ligne" => "Select line",
        "Sélectionner le champ" => "Select field",
        "Sélectionner l’instruction" => "Select instruction",
        "Sélectionner un mot de 16 bits" => "Select 16-bit word",
        "Tables de caractères" => "Character tables",
        "Tables de caractères…" => "Character tables…",
        "Temps" => "Time",
        "Terminée" => "Completed",
        "Tester la connexion" => "Test connection",
        "Texte" => "Text",
        "Titre aléatoire" => "Random title",
        "Tolérance ±" => "Tolerance ±",
        "Tous" => "All",
        "Tout cocher" => "Select all",
        "Tout décocher" => "Deselect all",
        "Tout déplier" => "Unfold all",
        "Tout enregistrer" => "Save all",
        "Tout fermer" => "Close all",
        "Tout plier" => "Fold all",
        "Tout remplacer" => "Replace all",
        "Tout sélectionner" => "Select all",
        "Transfert et réinitialisation" => "Transfer and reset",
        "Transformer le texte" => "Transform text",
        "Transférer une plage" => "Transfer range",
        "Transférer une plage…" => "Transfer range…",
        "Travail" => "Working folder",
        "Trier" => "Sort",
        "Trier les enregistrements, le texte ou le CSV" => "Sort records, text or CSV",
        "Trier…" => "Sort…",
        "Tutoriels" => "Tutorials",
        "Tâches" => "Tasks",
        "Tâches en arrière-plan" => "Background tasks",
        "Une analyse de fréquence peut porter sur le document entier ou sur la sélection." => {
            "You can analyze frequencies for the whole document or the selection."
        }
        "VALEUR" => "VALUE",
        "Vers le bas" => "Down",
        "Vers le haut" => "Up",
        "Vide pour supprimer" => "Leave empty to delete",
        "Vider la liste" => "Clear list",
        "Virgule fixe" => "Fixed point",
        "Visualiser les octets" => "Visualize bytes",
        "Visualiser les octets…" => "Visualize bytes…",
        "Vrai" => "True",
        "Vue hexadécimale" => "Hex view",
        "Vue précédente" => "Previous view",
        "Vue suivante" => "Next view",
        "Vue texte" => "Text view",
        "Vue texte ou hexadécimale" => "Toggle text and hex view",
        "Vues et groupes" => "Views and groups",
        "o" => "B",
        "un titre par lancement" => "one title per session",
        "À côté du fichier" => "Next to file",
        "À droite" => "Right",
        "À propos" => "About",
        "ÉCR" => "OVR",
        "Écart précédent" => "Previous difference",
        "Écart suivant" => "Next difference",
        "Éditer en tant que" => "Edit as",
        "Éditer en tant que…" => "Edit as…",
        "Éditer la définition XML" => "Edit XML definition",
        "Éditer la définition XML…" => "Edit XML definition…",
        "Édition" => "Edit",
        "Étendre à la structure parente" => "Expand to parent structure",
        "Sélectionnez une plage à analyser" => "Select a range to analyze",
        "Statistiques et fréquences" => "Statistics and frequencies",
        "Fréquences" => "Frequencies",
        "Histogramme" => "Histogram",
        "Échelle log" => "Log scale",
        "Analyse" => "Analysis",
        "Synthèse" => "Summary",
        "Types d’octets, pics et creux d’entropie" => "Byte types, entropy peaks and dips",
        "Cartes" => "Maps",
        "Paires d’octets et distribution superposée" => "Byte pairs and layered distribution",
        "Liste" => "List",
        "Entropie globale de Shannon" => "Overall Shannon entropy",
        "Cliquez sur Document ou Sélection pour analyser la version courante." => {
            "Click Document or Selection to analyze the current version."
        }
        "Cartes des octets" => "Byte maps",
        "Entropie locale" => "Local entropy",
        "Réessayer" => "Retry",
        "Paires d’octets" => "Byte pairs",
        "Distribution superposée" => "Layered distribution",
        "Échantillonnage" => "Sampling",
        "Limite" => "Limit",
        " o" => " B",
        " blocs" => " blocks",
        "Zéro analyse toute la plage. Seuls les octets voisins forment une paire." => {
            "Zero analyzes the whole range. Only neighboring bytes form a pair."
        }
        "Filtre" => "Filter",
        "Plus proche" => "Nearest",
        "Linéaire" => "Linear",
        "Luminosité" => "Brightness",
        "De gauche à droite, la valeur va de 00 à FF. De haut en bas, on lit l’octet suivant ou la position dans les données." => {
            "Values run from 00 to FF, left to right. Top to bottom shows the next byte or the position in the data."
        }
        "Cliquez sur un point pour rejoindre son premier exemple dans l’échantillon." => {
            "Click a point to go to its first example in the sample."
        }
        "Non signé" => "Unsigned",
        "Signé" => "Signed",
        "Ordre" => "Order",
        "Par octet" => "Per byte",
        "Classes" => "Bins",
        "Bornes incluses. Alignement au début de chaque région." => {
            "Bounds included. Aligned to the start of each region."
        }
        "Entropie par bloc" => "Entropy per block",
        "Taille automatique à zéro, ajustée au maximum de blocs." => {
            "Zero picks the size automatically, within the maximum number of blocks."
        }
        "Réglages…" => "Settings…",
        "Histogramme et blocs d’entropie" => "Histogram and entropy blocks",
        "Recalculer sur la même plage" => "Recalculate on the same range",
        "Nul" => "Null",
        "Contrôle" => "Control",
        "Chiffre" => "Digit",
        "Lettre" => "Letter",
        "Symbole" => "Symbol",
        "Étendu" => "Extended",
        "Types d’octets" => "Byte types",
        "Repères d’entropie" => "Entropy landmarks",
        "Une entropie élevée peut aussi venir de la compression, du bruit ou du type de données. Elle ne prouve pas un chiffrement." => {
            "High entropy can also come from compression, noise or the kind of data. It does not prove encryption."
        }
        "Aucun pic ni creux local sur cette plage." => "No local peak or dip in this range.",
        "Creux" => "Dip",
        "Configurer la mini-carte" => "Configure the mini-map",
        "Classe d’octet" => "Byte class",
        "Valeur d’octet" => "Byte value",
        "Octets nuls" => "Null bytes",
        "Densité de zéros" => "Zero density",
        "Densité ASCII" => "ASCII density",
        "Surlignages" => "Highlights",
        "Arc-en-ciel" => "Rainbow",
        "Chaleur" => "Heat",
        "Océan" => "Ocean",
        "Gris" => "Gray",
        "Dégradé" => "Gradient",
        "Fin" => "End",
        "Signets et résultats" => "Bookmarks and results",
        "Contraste" => "Contrast",
        "Colonnes" => "Columns",
        "Pas" => "Step",
        "Molette pour zoomer · glisser pour naviguer" => "Scroll to zoom · drag to navigate",
        "Configurer la mini-carte de texte" => "Configure the text mini-map",
        "Placer à gauche" => "Place on the left",
        "Rétablir les offsets du fichier" => "Restore file offsets",
        "Inverser l’ordre des octets pour l’interprétation des données" => {
            "Swap the byte order used to interpret data"
        }
        "Aller au repère" => "Go to marker",
        "Retirer des favoris" => "Remove from favorites",
        "Ajouter aux favoris" => "Add to favorites",
        "Afficher les champs et les variables locales du modèle" => {
            "Show the template’s fields and local variables"
        }
        "Inspecter les octets et les fichiers virtuels du modèle" => {
            "Inspect the template’s bytes and virtual files"
        }
        "Analyser la sélection actuelle" => "Analyze the current selection",
        "Tout replier" => "Collapse all",
        "Tout développer" => "Expand all",
        "Choisissez une plage contenant un en-tête ou sélectionnez un modèle." => {
            "Choose a range containing a header or select a template."
        }
        "Recherche et export sur les champs chargés" => "Search and export cover loaded fields",
        "Préc." => "Prev.",
        "Suiv." => "Next",
        "Entrée dans le filtre" => "Enter in the filter",
        "Aucun champ correspondant" => "No matching field",
        "Lecture seule dans le modèle" => "Read-only in the template",
        "Double-clic pour modifier  ·  Big endian" => "Double-click to edit  ·  Big endian",
        "Double-clic pour modifier  ·  Little endian" => "Double-click to edit  ·  Little endian",
        "Noms" => "Names",
        "Valeurs" => "Values",
        "Commentaires" => "Comments",
        "Filtre ou nom=valeur" => "Filter or name=value",
        "Nom, chemin, valeur, commentaire ou type. Exemple de condition exacte — Largeur=16" => {
            "Name, path, value, comment or type. Example of an exact condition — Width=16"
        }
        "Favoris" => "Favorites",
        "Arbre compact" => "Compact tree",
        "Liste des chemins" => "Path list",
        "Valeurs seules" => "Values only",
        "Favoris uniquement" => "Favorites only",
        "Clic droit sur un champ pour l’ajouter" => "Right-click a field to add it",
        "Déplier au déplacement" => "Expand while moving",
        "Regrouper les déclarations répétées" => "Group repeated declarations",
        "Par page" => "Per page",
        "Tous les champs chargés du résultat" => "All loaded fields of the result",
        "Tout accepte nom=valeur. Les autres choix recherchent le texte littéral." => {
            "All accepts name=value. The other choices search for literal text."
        }
        "Nom = valeur" => "Name = value",
        "Encodage inconnu" => "Unknown encoding",
        "Nom de l’encodage personnalisé, par exemple windows-1252 ou Shift_JIS" => {
            "Name of the custom encoding, for example windows-1252 or Shift_JIS"
        }
        "Format de date et heure. Les temps Unix et FILETIME sont affichés en UTC." => {
            "Date and time format. Unix times and FILETIME are shown in UTC."
        }
        "Format de date invalide" => "Invalid date format",
        "Bits inversés" => "Bits inverted",
        "Ordre inversé" => "Order reversed",
        "Taille filtrée" => "Size filtered",
        "Aucun champ à cette adresse avec le modèle choisi." => {
            "No field at this address with the selected template."
        }
        "Aucune ligne visible. Vérifiez le filtre ou les lignes masquées." => {
            "No visible row. Check the filter or the hidden rows."
        }
        "Valeur indisponible ou incomplète" => "Value unavailable or incomplete",
        "Une instruction par architecture. L’ordre des octets s’applique à ARM et Thumb. Le x86 utilise le petit-boutiste." => {
            "One instruction per architecture. Byte order applies to ARM and Thumb. x86 is little endian."
        }
        "Clic pour copier  ·  Clic droit pour les actions" => {
            "Click to copy  ·  Right-click for actions"
        }
        "Double-clic sur une valeur modifiable pour l’éditer" => {
            "Double-click an editable value to change it"
        }
        "le nom" => "name",
        "le chemin" => "path",
        "la valeur" => "value",
        "l’adresse" => "address",
        "l’offset" => "offset",
        "le commentaire" => "comment",
        "Part" => "Share",
        "Octet" => "Byte",
        "Classe" => "Class",
        "N°" => "No.",
        "Repère" => "Marker",
        "Fréquence" => "Frequency",
        "Mini-carte de texte" => "Text mini-map",
        "Champ du modèle" => "Template field",
        "Inversion d’un bit" => "Bit flip",
        "Copier la sélection" => "Copy selection",
        "Copier la cellule" => "Copy cell",
        "Copier la colonne" => "Copy column",
        "Copier la ligne" => "Copy row",
        "Copier le tableau" => "Copy table",
        "Exporter en CSV…" => "Export as CSV…",
        "Tableau CSV" => "CSV table",
        "Lignes" => "Rows",
        "Cellules" => "Cells",
        "Rétablir les colonnes" => "Reset columns",
        "Clic sur l’en-tête pour trier. Maj étend la sélection." => {
            "Click a header to sort. Shift extends the selection."
        }
        "Copier / CSV" => "Copy / CSV",
        _ => source,
    }
}
