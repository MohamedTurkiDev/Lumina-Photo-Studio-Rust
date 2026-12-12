use std::sync::atomic::{AtomicU8, Ordering};

static ACTIVE_LANG: AtomicU8 = AtomicU8::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Fr,
}

impl Lang {
    pub fn from_code(code: &str) -> Self {
        let l = if code.trim().eq_ignore_ascii_case("fr") {
            Self::Fr
        } else {
            Self::En
        };
        l.activate();
        l
    }

    pub fn activate(self) {
        ACTIVE_LANG.store(if self == Self::Fr { 1 } else { 0 }, Ordering::Relaxed);
    }

    pub fn current() -> Self {
        if ACTIVE_LANG.load(Ordering::Relaxed) == 1 {
            Self::Fr
        } else {
            Self::En
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Fr => "fr",
        }
    }

    pub fn toggle(self) -> Self {
        let next = match self {
            Self::En => Self::Fr,
            Self::Fr => Self::En,
        };
        next.activate();
        next
    }

    pub fn t(self, key: &'static str) -> &'static str {
        match (self, key) {
            // Sidebar groups
            (Self::Fr, "LIBRARY") => "BIBLIOTH\u{00c8}QUE",
            (Self::Fr, "COLLECTIONS") => "COLLECTIONS",
            (Self::Fr, "DISCOVER") => "D\u{00c9}COUVRIR",
            (Self::Fr, "CREATE") => "CR\u{00c9}ER",
            (Self::Fr, "PRIVATE") => "PRIV\u{00c9}",

            // Navigation
            (Self::Fr, "Search") => "Recherche",
            (Self::Fr, "Photos") => "Photos",
            (Self::Fr, "Videos") => "Vid\u{00e9}os",
            (Self::Fr, "Recently Added") => "Ajouts r\u{00e9}cents",
            (Self::Fr, "Albums") => "Albums",
            (Self::Fr, "Favorites") => "Favoris",
            (Self::Fr, "Archive") => "Archives",
            (Self::Fr, "Trash") => "Corbeille",
            (Self::Fr, "People") => "Personnes",
            (Self::Fr, "Places") => "Lieux",
            (Self::Fr, "Events") => "\u{00c9}v\u{00e9}nements",
            (Self::Fr, "Memories") => "Souvenirs",
            (Self::Fr, "Documents") => "Documents",
            (Self::Fr, "Creations") => "Cr\u{00e9}ations",
            (Self::Fr, "Locked Folder") => "Dossier verrouill\u{00e9}",
            (Self::Fr, "Settings") => "Param\u{00e8}tres",

            // Header / Footer / Timeline
            (Self::Fr, "Import") => "Importer",
            (Self::Fr, "Duplicates") => "Doublons",
            (Self::Fr, "Days") => "Jours",
            (Self::Fr, "Months") => "Mois",
            (Self::Fr, "Years") => "Ann\u{00e9}es",
            (Self::Fr, "Slideshow") => "Diaporama",
            (Self::Fr, "items") => "\u{00e9}l\u{00e9}ments",
            (Self::Fr, "selected") => "s\u{00e9}lectionn\u{00e9}(s)",
            (Self::Fr, "Cancel") => "Annuler",
            (Self::Fr, "Clear") => "Effacer",
            (Self::Fr, "Done") => "Termin\u{00e9}",
            (Self::Fr, "Close") => "Fermer",

            // Selection bar & context menu
            (Self::Fr, "Favorite") => "Favori",
            (Self::Fr, "Favorited") => "Favori",
            (Self::Fr, "Remove Favorite") => "Retirer des favoris",
            (Self::Fr, "+ Add to Album") => "+ Ajouter \u{00e0} l'album",
            (Self::Fr, "Add to Album >") => "Ajouter \u{00e0} l'album >",
            (Self::Fr, "Remove from Album") => "Retirer de l'album",
            (Self::Fr, "Edit") => "Modifier",
            (Self::Fr, "Edit Photo (E)") => "Modifier la photo (E)",
            (Self::Fr, "Compare") => "Comparer",
            (Self::Fr, "Restore") => "Restaurer",
            (Self::Fr, "Restore from Trash") => "Restaurer de la corbeille",
            (Self::Fr, "Move to Trash") => "Mettre \u{00e0} la corbeille",
            (Self::Fr, "Delete Permanently") => "Supprimer d\u{00e9}finitivement",
            (Self::Fr, "Open") => "Ouvrir",
            (Self::Fr, "Reveal in Explorer") => "Afficher dans l'Explorateur",
            (Self::Fr, "Set as Wallpaper") => "D\u{00e9}finir en fond d'\u{00e9}cran",

            // Viewer
            (Self::Fr, "Back") => "Retour",
            (Self::Fr, "Info") => "Infos",
            (Self::Fr, "Photo Info") => "Infos de la photo",
            (Self::Fr, "Save Details") => "Enregistrer",
            (Self::Fr, "Diaporama") => "Diaporama",
            (Self::Fr, "Pause") => "Pause",
            (Self::Fr, "Fit") => "Ajuster",
            (Self::Fr, "Fill") => "Remplir",
            (Self::Fr, "Fullscreen") => "Plein \u{00e9}cran",
            (Self::Fr, "Windowed") => "Fen\u{00ea}tr\u{00e9}",
            (Self::Fr, "Exit Fullscreen (Esc)") => "Quitter (\u{00c9}chap)",

            // Search / Documents / Albums / People / Events / Memories
            (Self::Fr, "All") => "Tout",
            (Self::Fr, "results") => "r\u{00e9}sultats",
            (Self::Fr, "Clear Search") => "Effacer la recherche",
            (Self::Fr, "Receipt") => "Re\u{00e7}us",
            (Self::Fr, "ID") => "Pi\u{00e8}ces d'ID",
            (Self::Fr, "Note") => "Notes",
            (Self::Fr, "Screenshot") => "Captures",
            (Self::Fr, "+ Create Album") => "+ Cr\u{00e9}er un album",
            (Self::Fr, "Save Name") => "Enregistrer le nom",
            (Self::Fr, "Detect Events from Library") => "D\u{00e9}tecter les \u{00e9}v\u{00e9}nements",
            (Self::Fr, "Confirm") => "Confirmer",
            (Self::Fr, "Play") => "Lire",
            (Self::Fr, "No items in this view.") => "Aucun \u{00e9}l\u{00e9}ment dans cette vue.",
            (Self::Fr, "This album is empty. Select photos in Photos and click '+ Add to Album'.") => {
                "Cet album est vide. S\u{00e9}lectionnez des photos puis cliquez sur \u{00ab} + Ajouter \u{00e0} l'album \u{00bb}."
            }

            // Duplicate Cleaner Studio
            (Self::Fr, "Duplicate Cleaner Studio") => "Studio de Nettoyage des Doublons",
            (Self::Fr, "Group") => "Groupe",
            (Self::Fr, "of") => "sur",
            (Self::Fr, "cleaned") => "nettoy\u{00e9}(s)",
            (Self::Fr, "Next Group >") => "Groupe suiv. >",
            (Self::Fr, "< Prev Group") => "< Groupe pr\u{00e9}c.",
            (Self::Fr, "Your library is clean - no exact or similar duplicates remaining!") => {
                "Votre biblioth\u{00e8}que est propre - aucun doublon restant !"
            }
            (Self::Fr, "EXACT DUPLICATE") => "DOUBLON EXACT",
            (Self::Fr, "LOOK-ALIKE") => "SIMILAIRE",
            (Self::Fr, "Drag right photo LEFT to Trash, RIGHT to Keep - or use Left / Right keys") => {
                "Glissez la photo de droite \u{00e0} GAUCHE pour supprimer, \u{00e0} DROITE pour garder (ou fl\u{00e8}ches)"
            }
            (Self::Fr, "Keep Best, Trash All Extras") => "Garder la meilleure, supprimer le reste",
            (Self::Fr, "BEST QUALITY") => "MEILLEURE QUALIT\u{00c9}",
            (Self::Fr, "CANDIDATE") => "CANDIDATE",
            (Self::Fr, "<- Trash Right") => "<- Supprimer droite",
            (Self::Fr, "Keep Right, Trash Left") => "Garder droite, supprimer gauche",
            (Self::Fr, "Keep Both ->") => "Garder les deux ->",
            (Self::Fr, "KEEP ->") => "GARDER ->",
            (Self::Fr, "<- TRASH") => "<- CORBEILLE",

            // Creations Studio
            (Self::Fr, "Photo Collage") => "Collage photo",
            (Self::Fr, "Arrange photos into a crisp, evenly-spaced Apple grid.") => {
                "Organisez vos photos dans une grille Apple soign\u{00e9}e."
            }
            (Self::Fr, "Columns:") => "Colonnes :",
            (Self::Fr, "Export Collage (.jpg)...") => "Exporter le collage (.jpg)...",
            (Self::Fr, "Animated GIF") => "GIF anim\u{00e9}",
            (Self::Fr, "Turn a burst or favorite sequence into a looping GIF.") => {
                "Transformez une s\u{00e9}rie de photos en GIF anim\u{00e9}."
            }
            (Self::Fr, "Delay (ms):") => "D\u{00e9}lai (ms) :",
            (Self::Fr, "Export Animated GIF...") => "Exporter le GIF anim\u{00e9}...",
            (Self::Fr, "Highlight Video") => "Vid\u{00e9}o souvenir",
            (Self::Fr, "Render a 720p H.264 slideshow movie using FFmpeg.") => {
                "Cr\u{00e9}ez une vid\u{00e9}o diaporama 720p H.264 avec FFmpeg."
            }
            (Self::Fr, "Sec / Photo:") => "Sec / Photo :",
            (Self::Fr, "Export Highlight (.mp4)...") => "Exporter la vid\u{00e9}o (.mp4)...",
            (Self::Fr, "Ready") => "Pr\u{00ea}t",
            (Self::Fr, "Not Found") => "Introuvable",
            (Self::Fr, "selected photo(s) queued") => "photo(s) s\u{00e9}lectionn\u{00e9}e(s) pr\u{00ea}te(s)",
            (Self::Fr, "recent photos queued (tip: select photos in Photos first)") => {
                "photos r\u{00e9}centes pr\u{00ea}tes (astuce : s\u{00e9}lectionnez des photos dans Photos)"
            }

            // Places Map
            (Self::Fr, "No geotagged photos with GPS coordinates found in your library.") => {
                "Aucune photo g\u{00e9}olocalis\u{00e9}e avec coordonn\u{00e9}es GPS dans votre biblioth\u{00e8}que."
            }
            (Self::Fr, "location cluster(s)  |  Drag to pan, scroll to zoom") => {
                "lieu(x)  |  Glisser pour d\u{00e9}placer, molette pour zoomer"
            }
            (Self::Fr, "Fit All") => "Tout voir",
            (Self::Fr, "Zoom") => "Zoom",
            (Self::Fr, "Open Photos") => "Ouvrir les photos",
            (Self::Fr, "Center on Map") => "Centrer sur la carte",

            // Locked Folder & Shortcuts
            (Self::Fr, "Unlock") => "D\u{00e9}verrouiller",
            (Self::Fr, "Set Password") => "D\u{00e9}finir le mot de passe",
            (Self::Fr, "Lock Now") => "Verrouiller",
            (Self::Fr, "Import to Vault") => "Importer dans le coffre",
            (Self::Fr, "Keyboard & Mouse Shortcuts") => "Raccourcis clavier & souris",

            // Settings & Software Update
            (Self::Fr, "Appearance & Language") => "Apparence & Langue",
            (Self::Fr, "Theme:") => "Th\u{00e8}me :",
            (Self::Fr, "Dark") => "Sombre",
            (Self::Fr, "Light") => "Clair",
            (Self::Fr, "Language:") => "Langue :",
            (Self::Fr, "Diaporama Speed:") => "Vitesse du diaporama :",
            (Self::Fr, "Library & Import") => "Biblioth\u{00e8}que & Import",
            (Self::Fr, "Default Import Mode:") => "Mode d'import par d\u{00e9}faut :",
            (Self::Fr, "Index in Place") => "Indexer sur place",
            (Self::Fr, "Copy to Managed Library") => "Copier dans la biblioth\u{00e8}que",
            (Self::Fr, "Security & Verified Backups") => "S\u{00e9}curit\u{00e9} & Sauvegardes v\u{00e9}rifi\u{00e9}es",
            (Self::Fr, "Locked Folder Auto-Lock (minutes):") => "Verrouillage auto du dossier priv\u{00e9} (min) :",
            (Self::Fr, "Save Preferences") => "Enregistrer les pr\u{00e9}f\u{00e9}rences",
            (Self::Fr, "Create Verified Backup Now") => "Cr\u{00e9}er une sauvegarde v\u{00e9}rifi\u{00e9}e",
            (Self::Fr, "Open Data Folder") => "Ouvrir le dossier de donn\u{00e9}es",
            (Self::Fr, "Software Update") => "Mise \u{00e0} jour logicielle",
            (Self::Fr, "Check for Updates") => "Rechercher des mises \u{00e0} jour",
            (Self::Fr, "Checking...") => "V\u{00e9}rification...",
            (Self::Fr, "Download Update") => "T\u{00e9}l\u{00e9}charger la mise \u{00e0} jour",
            (Self::Fr, "Update available:") => "Mise \u{00e0} jour disponible :",
            (Self::Fr, "You are up to date") => "Vous \u{00ea}tes \u{00e0} jour",
            (Self::Fr, "Update check failed") => "\u{00c9}chec de la v\u{00e9}rification",
            (Self::Fr, "Download Installer") => "T\u{00e9}l\u{00e9}charger l'installeur",

            // v1.6.0 Video Player & Quick Viewer
            (Self::Fr, "Open Library") => "Ouvrir la biblioth\u{00e8}que",
            (Self::Fr, "External Player") => "Lecteur externe",
            (Self::Fr, "Mute") => "Muet",
            (Self::Fr, "Unmute") => "Son",
            (Self::Fr, "FFmpeg not found - click External Player to watch") => "FFmpeg introuvable - cliquez sur Lecteur externe pour lire",

            // v1.7.0 Smart GPS & Faces + Portable Mode
            (Self::Fr, "Scan GPS & Faces Now") => "Analyser GPS & Visages",
            (Self::Fr, "Reset & Re-scan Faces") => "R\u{00e9}initialiser & R\u{00e9}analyser les visages",
            (Self::Fr, "Portable Mode (External Drive)") => "Mode Portable (Disque externe)",
            (Self::Fr, "Standard Mode (Local AppData)") => "Mode Standard (AppData local)",
            (Self::Fr, "Face Detection Model: Ready") => "Mod\u{00e8}le de d\u{00e9}tection faciale : Pr\u{00ea}t",
            (Self::Fr, "Face Detection Model: Missing") => "Mod\u{00e8}le de d\u{00e9}tection faciale : Manquant",

            _ => key,
        }
    }
}

pub fn tr(key: &'static str) -> &'static str {
    Lang::current().t(key)
}
