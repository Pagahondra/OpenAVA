//! What the interface says. Domain terms (LV, OZ, Titel, Los, EP, GP) stay German in English, too.

use openava_core::i18n::Text;

macro_rules! texts {
    ($($name:ident: $de:literal, $en:literal;)*) => {
        $(pub const $name: Text = Text::new($de, $en);)*
    };
}

texts! {
    // Window
    TAB_BOQ: "Leistungsverzeichnis", "LV";
    TAB_CATALOG: "Katalog", "Catalogue";
    THEME_LIGHT: "Hell", "Light";
    THEME_DARK: "Dunkel", "Dark";
    THEME_SWITCH: "Helle oder dunkle Darstellung", "Light or dark appearance";
    LANGUAGE_SWITCH: "Sprache", "Language";
    DISMISS: "Meldung schließen", "Dismiss message";

    // Projects
    PROJECTS: "Projekte", "Projects";
    NEW_PROJECT: "Neues Projekt", "New project";
    EDIT_PROJECT: "Projekt bearbeiten", "Edit project";
    DELETE_PROJECT: "Projekt löschen", "Delete project";
    PROJECT_MENU: "Menü für", "Menu for";
    NO_PROJECTS: "Noch kein Projekt", "No projects yet";
    NO_PROJECTS_HINT: "Ein Projekt fasst die LVs eines Bauvorhabens zusammen.",
        "A project holds the LVs of one construction project.";
    NO_BOQ: "Kein LV geöffnet", "No LV open";
    NO_BOQ_HINT: "Links ein LV auswählen oder über das Menü des Projekts ein neues anlegen.",
        "Pick an LV on the left, or create one through the project's menu.";

    // Tender
    IMPORT: "Ausschreibung einlesen …", "Import tender …";
    IMPORT_HINT: "GAEB-Datei eines Auftraggebers, zum Beispiel .x83", "GAEB file of a client, such as .x83";
    IMPORT_VERB: "Einlesen", "Import";
    GAEB_FILE: "GAEB-Ausschreibung", "GAEB tender";
    ALL_FILES: "Alle Dateien", "All files";
    CLIENT_OF_TENDER: "Auftraggeber", "Client";
    AWARD_NUMBER: "Vergabenummer", "Tender number";
    OPENING: "Eröffnungstermin", "Opening of the offers";
    POSITIONS: "Positionen", "Positions";
    INTO_PROJECT: "Projekt", "Project";
    INTO_NEW: "Neues Projekt:", "New project:";
    NOTICES: "Bitte beachten:", "Please note:";
    LOCKED: "Vom Auftraggeber, Texte und Mengen gesperrt", "From the client, texts and quantities locked";
    BIDDER_TEXT: "Bieterangabe", "Bidder's entry";

    // LV
    NEW_BOQ: "Neues LV", "New LV";
    EDIT_BOQ: "LV bearbeiten", "Edit LV";
    DELETE_BOQ: "LV löschen", "Delete LV";
    EMPTY_BOQ_HINT: "Das LV ist leer. Mit „+ Titel“ beginnen, dann Positionen hinzufügen.",
        "The LV is empty. Start with \"+ Titel\", then add positions.";
    ADD_TITLE: "+ Titel", "+ Titel";
    ADD_SUBTITLE: "+ Untertitel", "+ Sub-Titel";
    ADD_LOT: "+ Los", "+ Los";
    ADD_ITEM: "+ Position", "+ Position";
    FROM_CATALOG: "Aus Katalog …", "From catalogue …";
    DUPLICATE: "Kopieren", "Duplicate";
    DELETE: "Löschen", "Delete";
    DELETE_TIP: "Ausgewählten Titel oder ausgewählte Position löschen", "Delete the selected Titel or position";
    PICK_TITLE_FIRST: "Zuerst einen Titel auswählen", "Select a Titel first";
    PICK_ITEM_FIRST: "Zuerst eine Position auswählen", "Select a position first";
    NEW_TITLE_NAME: "Neuer Titel", "New Titel";
    NEW_LOT_NAME: "Neues Los", "New Los";
    OZ: "OZ", "OZ";
    SHORT_TEXT: "Kurztext", "Short text";
    LONG_TEXT: "Langtext", "Long text";
    QUANTITY: "Menge", "Quantity";
    UNIT: "Einheit", "Unit";
    UNIT_PRICE: "EP €", "EP €";
    TOTAL: "GP €", "GP €";
    COST_GROUP_SHORT: "KG", "KG";
    TITLE: "Titel", "Titel";
    LOT: "Los", "Los";
    NUMBER: "Nummer", "Number";
    COST_GROUP: "Kostengruppe (DIN 276)", "Cost group (DIN 276)";
    ITEM_KIND: "Art der Position", "Kind of position";
    NOT_IN_SUM: "Nicht in der Summe", "Not in the sum";
    SURCHARGE: "Zuschlag %", "Surcharge %";
    SURCHARGE_BASE: "Zuschlag auf", "Surcharge on";
    ALTERNATIVE_TO: "Alternative zu", "Alternative to";
    NO_COST_GROUP: "Keine", "None";
    SEARCH_COST_GROUP: "Nummer oder Bezeichnung", "Number or heading";
    ORIGIN: "Herkunft", "Origin";
    ORIGIN_CATALOG: "Aus dem Katalog, Preis damals", "From the catalogue, price at that time";
    SAVE_TO_CATALOG: "In den Katalog übernehmen …", "Save to catalogue …";
    NOTHING_SELECTED: "Eine Zeile auswählen, um hier Langtext und Kostengruppe zu bearbeiten.",
        "Select a row to edit its long text and cost group here.";
    SUM: "Summe", "Sum";
    NET: "Netto", "Net";
    VAT: "USt.", "VAT";
    GROSS: "Brutto", "Gross";
    UNPRICED_ONE: "Position ohne Preis", "position without a price";
    UNPRICED_MANY: "Positionen ohne Preis", "positions without a price";
    CHECK: "Prüfung", "Check";
    CHECK_FINE: "Prüfung: keine Hinweise", "Check: nothing to report";
    ERROR_ONE: "Fehler", "error";
    ERROR_MANY: "Fehler", "errors";
    WARNING_ONE: "Warnung", "warning";
    WARNING_MANY: "Warnungen", "warnings";
    HINT_ONE: "Hinweis", "hint";
    HINT_MANY: "Hinweise", "hints";

    // Catalogue
    SEARCH: "Suchen", "Search";
    SEARCH_HINT: "Stichwörter, zum Beispiel: beton wand", "Words, for example: beton wand";
    ADD_ENTRY: "+ Eintrag", "+ Entry";
    NEW_ENTRY: "Neuer Katalogeintrag", "New catalogue entry";
    NO_ENTRIES: "Der Katalog ist noch leer.", "The catalogue is still empty.";
    NO_ENTRIES_HINT: "Einen Eintrag anlegen oder im LV eine Position in den Katalog übernehmen.",
        "Create an entry, or save a position of an LV to the catalogue.";
    NOTHING_FOUND: "Nichts gefunden", "Nothing found";
    PICK_ENTRY_FIRST: "Zuerst einen Eintrag auswählen", "Select an entry first";
    TRADE: "Gewerk", "Trade";
    PLACEHOLDER_HINT: "Platzhalter wie {Dicke} werden beim Einfügen abgefragt.",
        "Placeholders such as {Dicke} are asked for on insertion.";
    ENTRY_NOT_SELECTED: "Einen Eintrag auswählen, um Texte und Preise zu bearbeiten.",
        "Select an entry to edit its texts and prices.";
    PRICES: "Preise", "Prices";
    ADD_PRICE: "+ Preis", "+ Price";
    NEW_PRICE: "Neuer Preis", "New price";
    NO_PRICES: "Noch kein Preis hinterlegt", "No price stored yet";
    VALID_FROM: "Gültig ab", "Valid from";
    VALID_FROM_HINT: "leer = heute", "empty = today";
    SOURCE: "Quelle", "Source";
    SOURCE_CALCULATION: "Kalkulation", "Calculation";
    SOURCE_SUPPLIER: "Lieferant", "Supplier";
    SOURCE_OFFER: "Angebot", "Offer";
    SOURCE_OTHER: "Sonstige", "Other";
    NOTE: "Notiz", "Note";
    PRICE: "Einheitspreis €", "Unit price €";
    DELETE_PRICE: "Preis löschen", "Delete price";

    // Offer and company
    DATA: "Daten", "Data";
    SAVE_BACKUP: "Sicherung speichern …", "Save backup …";
    RESTORE: "Sicherung wiederherstellen …", "Restore backup …";
    RESTORE_VERB: "Wiederherstellen", "Restore";
    RESTORE_WARNING: "Alle Projekte, der Katalog und die Firmendaten werden durch die der Sicherung ersetzt. Die \
                      jetzigen Daten legt OpenAVA vorher als eigene Sicherung ab.",
        "All projects, the catalogue and the company data are replaced by those of the backup. OpenAVA first puts \
         the present data into a backup of their own.";
    BACKUP_CONTENTS: "Inhalt der Sicherung", "Contents of the backup";
    BACKUP: "OpenAVA-Sicherung", "OpenAVA backup";
    BACKED_UP: "Sicherung gespeichert:", "Backup saved:";
    RESTORED: "Die Sicherung ist wiederhergestellt.", "The backup has been restored.";
    RESTORED_KEPT: "Die Sicherung ist wiederhergestellt. Die Daten von vorher liegen hier:",
        "The backup has been restored. The data from before are here:";
    NO_WINDOW: "OpenAVA kann kein Fenster öffnen. Meistens hilft ein aktueller Grafiktreiber.",
        "OpenAVA cannot open a window. An up-to-date graphics driver usually helps.";
    CANNOT_OPEN: "Wenn die Datei nicht mehr zu retten ist: Bitte umbenennen oder verschieben und OpenAVA neu starten. \
                  Danach lässt sich unter „Daten“ eine Sicherung wiederherstellen. Automatische Sicherungen liegen \
                  daneben im Ordner „Sicherungen“.",
        "If the file cannot be saved: please rename or move it and start OpenAVA again. Then restore a backup under \
         \"Data\". Automatic backups are beside it in the folder \"Sicherungen\".";
    COMPANY: "Firma", "Company";
    COMPANY_TITLE: "Eigene Firma", "Your company";
    COMPANY_HINT: "Diese Angaben stehen auf jedem Angebot.", "This appears on every offer.";
    COMPANY_NAME: "Firmenname", "Company name";
    ADDRESS: "Anschrift", "Address";
    CONTACT: "Kontakt (Telefon, E-Mail, Internet)", "Contact (telephone, e-mail, website)";
    FOOTER: "Fußzeile (Steuernummer, Bank, Geschäftsführung)", "Footer (tax number, bank, management)";
    LOGO: "Logo", "Logo";
    LOGO_THERE: "ist hinterlegt", "is stored";
    LOGO_NONE: "keines", "none";
    CHOOSE_PICTURE: "Bild auswählen …", "Choose picture …";
    REMOVE: "Entfernen", "Remove";
    PICTURE: "Bild", "Picture";
    OFFER: "Angebot …", "Offer …";
    OFFER_NUMBER: "Angebotsnummer", "Offer number";
    DATE: "Datum", "Date";
    VALID_UNTIL: "Gültig bis", "Valid until";
    CLIENT: "Empfänger, wie auf dem Umschlag", "Client, as on the envelope";
    INTRO: "Einleitung", "Opening text";
    CLOSING: "Schlusstext", "Closing text";
    WITH_LONG_TEXTS: "Langtexte drucken", "Print the long texts";
    FAULTS: "Vor dem Versenden noch zu klären:", "To be settled before sending:";
    MORE_FAULTS: "weitere, siehe Prüfung", "more, see the check";
    SAVE_GAEB: "GAEB speichern …", "Save GAEB …";
    EXPORT_TENDER: "Als GAEB speichern …", "Save as GAEB …";
    EXPORT_TENDER_TIP: "Das LV ohne Preise als Ausschreibung (X83), zum Beispiel für Nachunternehmer",
        "The LV without prices as a tender (X83), for example for subcontractors";
    GAEB_TENDER: "GAEB-Ausschreibung", "GAEB tender";
    GAEB_OFFER: "GAEB-Angebot", "GAEB offer";
    SAVE_PDF: "PDF speichern …", "Save PDF …";
    SAVED: "Gespeichert:", "Saved:";
    NOT_SAVED: "Die Datei konnte nicht gespeichert werden:", "The file could not be saved:";
    NOT_READ: "Die Datei konnte nicht gelesen werden:", "The file could not be read:";

    // Dialogs
    NAME: "Name", "Name";
    NAME_HINT: "höchstens 20 Zeichen, z. B. LV 01", "at most 20 characters, e.g. LV 01";
    HEADING: "Bezeichnung", "Title";
    DESCRIPTION: "Beschreibung", "Description";
    VAT_RATE: "Umsatzsteuer %", "VAT %";
    CANCEL: "Abbrechen", "Cancel";
    SAVE: "Speichern", "Save";
    CREATE: "Anlegen", "Create";
    INSERT: "Einfügen", "Insert";
    REALLY_DELETE: "Endgültig löschen?", "Delete for good?";
    DELETES_CONTENTS: "Alles darin wird mitgelöscht. Das lässt sich nicht rückgängig machen.",
        "Everything in it is deleted as well. This cannot be undone.";
    NO_UNDO: "Das lässt sich nicht rückgängig machen.", "This cannot be undone.";
    KEEPS_POSITIONS: "Positionen, die daraus entstanden sind, bleiben unverändert.",
        "Positions made from it stay as they are.";
}
