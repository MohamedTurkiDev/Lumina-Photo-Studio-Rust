#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Fr,
}

impl Lang {
    pub fn from_code(code: &str) -> Self {
        if code.trim().eq_ignore_ascii_case("fr") {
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
        match self {
            Self::En => Self::Fr,
            Self::Fr => Self::En,
        }
    }

    pub fn t(self, key: &'static str) -> &'static str {
        match (self, key) {
            (Self::Fr, "LIBRARY") => "BIBLIOTHÈQUE",
            (Self::Fr, "COLLECTIONS") => "COLLECTIONS",
            (Self::Fr, "DISCOVER") => "DÉCOUVRIR",
            (Self::Fr, "CREATE") => "CRÉER",
            (Self::Fr, "PRIVATE") => "PRIVÉ",

            (Self::Fr, "Search") => "Recherche",
            (Self::Fr, "Photos") => "Photos",
            (Self::Fr, "Videos") => "Vidéos",
            (Self::Fr, "Recently Added") => "Ajouts récents",
            (Self::Fr, "Albums") => "Albums",
            (Self::Fr, "Favorites") => "Favoris",
            (Self::Fr, "Archive") => "Archives",
            (Self::Fr, "Trash") => "Corbeille",
            (Self::Fr, "People & Pets") => "Personnes & Animaux",
            (Self::Fr, "Places") => "Lieux",
            (Self::Fr, "Events") => "Événements",
            (Self::Fr, "Memories") => "Souvenirs",
            (Self::Fr, "Documents") => "Documents",
            (Self::Fr, "Creations") => "Créations",
            (Self::Fr, "Locked Folder") => "Dossier verrouillé",
            (Self::Fr, "Settings") => "Paramètres",

            (Self::Fr, "Import") => "Importer",
            (Self::Fr, "Duplicates") => "Doublons",
            (Self::Fr, "Days") => "Jours",
            (Self::Fr, "Months") => "Mois",
            (Self::Fr, "Years") => "Années",
            (Self::Fr, "Slideshow") => "Diaporama",
            (Self::Fr, "items") => "éléments",
            (Self::Fr, "selected") => "sélectionné(s)",
            (Self::Fr, "Cancel") => "Annuler",
            (Self::Fr, "Clear") => "Effacer",

            (Self::Fr, "Favorite") => "Favori",
            (Self::Fr, "Favorited") => "Favori",
            (Self::Fr, "Remove Favorite") => "Retirer des favoris",
            (Self::Fr, "+ Add to Album") => "+ Ajouter à l'album",
            (Self::Fr, "Add to Album >") => "Ajouter à l'album >",
            (Self::Fr, "Remove from Album") => "Retirer de l'album",
            (Self::Fr, "Edit") => "Modifier",
            (Self::Fr, "Edit Photo (E)") => "Modifier la photo (E)",
            (Self::Fr, "Compare") => "Comparer",
            (Self::Fr, "Restore") => "Restaurer",
            (Self::Fr, "Restore from Trash") => "Restaurer de la corbeille",
            (Self::Fr, "Move to Trash") => "Mettre à la corbeille",
            (Self::Fr, "Delete Permanently") => "Supprimer définitivement",
            (Self::Fr, "Open") => "Ouvrir",
            (Self::Fr, "Reveal in Explorer") => "Afficher dans l'Explorateur",
            (Self::Fr, "Set as Wallpaper") => "Définir en fond d'écran",

            (Self::Fr, "Back") => "Retour",
            (Self::Fr, "Info") => "Infos",
            (Self::Fr, "Photo Info") => "Infos de la photo",
            (Self::Fr, "Save Details") => "Enregistrer",
            (Self::Fr, "Diaporama") => "Diaporama",
            (Self::Fr, "Pause") => "Pause",
            (Self::Fr, "Fit") => "Ajuster",
            (Self::Fr, "Fill") => "Remplir",
            (Self::Fr, "Fullscreen") => "Plein écran",
            (Self::Fr, "Windowed") => "Fenêtré",
            (Self::Fr, "Exit Fullscreen (Esc)") => "Quitter (Échap)",

            (Self::Fr, "All") => "Tout",
            (Self::Fr, "results") => "résultats",
            (Self::Fr, "Clear Search") => "Effacer la recherche",
            (Self::Fr, "Receipt") => "Reçus",
            (Self::Fr, "ID") => "Pièces d'ID",
            (Self::Fr, "Note") => "Notes",
            (Self::Fr, "Screenshot") => "Captures",
            (Self::Fr, "+ Create Album") => "+ Créer un album",
            (Self::Fr, "Save Name") => "Enregistrer le nom",
            (Self::Fr, "Detect Events from Library") => "Détecter les événements",
            (Self::Fr, "Confirm") => "Confirmer",
            (Self::Fr, "Play") => "Lire",
            (Self::Fr, "No items in this view.") => "Aucun élément dans cette vue.",
            (Self::Fr, "This album is empty. Select photos in Photos and click '+ Add to Album'.") => {
                "Cet album est vide. Sélectionnez des photos puis cliquez sur « + Ajouter à l'album »."
            }

            (Self::Fr, "Appearance & Language") => "Apparence & Langue",
            (Self::Fr, "Theme:") => "Thème :",
            (Self::Fr, "Dark") => "Sombre",
            (Self::Fr, "Light") => "Clair",
            (Self::Fr, "Language:") => "Langue :",
            (Self::Fr, "Diaporama Speed:") => "Vitesse du diaporama :",
            (Self::Fr, "Library & Import") => "Bibliothèque & Import",
            (Self::Fr, "Default Import Mode:") => "Mode d'import par défaut :",
            (Self::Fr, "Index in Place") => "Indexer sur place",
            (Self::Fr, "Copy to Managed Library") => "Copier dans la bibliothèque",
            (Self::Fr, "Security & Verified Backups") => "Sécurité & Sauvegardes vérifiées",
            (Self::Fr, "Locked Folder Auto-Lock (minutes):") => "Verrouillage auto du dossier privé (min) :",
            (Self::Fr, "Save Preferences") => "Enregistrer les préférences",
            (Self::Fr, "Create Verified Backup Now") => "Créer une sauvegarde vérifiée",
            (Self::Fr, "Open Data Folder") => "Ouvrir le dossier de données",

            _ => key,
        }
    }
}