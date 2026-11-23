# ADR-003: Zustandslose In-Memory-Verarbeitung, Pure-Rust PDF-Parsing & Duale Validierung

- Status: Accepted
- Datum: 2026-11-23
- Phase: 2 - Softwarearchitektur
- Bezug zu Anforderungen: `US-02`, `US-04` bis `US-06`, `FA-02`, `FA-03`, `FA-08`, `FA-10`, `NFA-03`, `NFA-04`, `NFA-06`

## Kontext

DocuPulse muss drei zusammenhängende technische Anforderungen lösen:
1. **Datenschutz (`FA-10`, `NFA-04`):** Hochgeladene PDFs und Ergebnisse dürfen nie auf Festplatte, in Datenbanken oder in Logs gespeichert werden.
2. **PDF-Textextraktion in Rust (`FA-02`, `FA-03`, `NFA-06`):** In Phase 1 war exemplarisch `lopdf` erwähnt worden. Bei näherer Prüfung zeigte sich, dass `lopdf` nur auf Low-Level-PDF-Objekten arbeitet und keine fertige Font-/CMap-Textextraktion mitbringt, während `pdfium-render` ca. 15-20 MB native C++-Bibliotheken bündelt.
3. **Duale Output-Validierung (`US-04` bis `US-06`, `NFA-03`):** `profile=invoice` braucht ein fest typisiertes Datenmodell, `schema={...}` muss beliebige Client-Schemas zur Laufzeit validieren.

## Betrachtete Optionen

### Teil A: Datenhaltung
- **A1:** Strikt zustandslos im Arbeitsspeicher (`bytes::Bytes`, keine Datenbank, kein `/tmp`-Upload).
- **A2:** Temporäre Dateipufferung plus SQLite/PostgreSQL für Audit-Logs.

### Teil B: PDF-Parsing
- **B1:** Pure-Rust-Kombination aus `lopdf` (Magic-Bytes, Encryption-Check, Seitenzahl) und `pdf-extract` (Textlayer) hinter einem `PdfParser`-Trait.
- **B2:** `pdfium-render` (C++-Binding zu Google PDFium).
- **B3:** `lopdf` allein mit eigenem Operator-Parser für `Tj`/`TJ` und CMaps.

### Teil C: Schema-Validierung
- **C1:** Duale Validierung: `serde` gegen das feste `Invoice`-Struct (bei `profile=invoice`) plus `jsonschema`-Crate (Draft 7 / 2020-12) gegen dynamische Client-Schemas (bei `schema`), inklusive vorheriger JSON-Bereinigung.
- **C2:** Nur dynamische Prüfung per eigenem Code auf `serde_json::Value`.

## Entscheidung

Gewählt wird die Kombination **A1 + B1 + C1**:

1. **Zero Data Retention (A1):** Multipart-Uploads werden bis max. 10 MB als `bytes::Bytes` im RAM eingelesen, geparst und direkt nach der Textextraktion wieder freigegeben (noch bevor ein 15-s-KI-Call wartet). Es gibt im MVP weder Datenbank noch Dateisystem-Schreibzugriffe.
2. **Pure-Rust PDF-Adapter hinter `PdfParser` (B1):** `lopdf` prüft Header (`%PDF-`), Verschlüsselung (`ENCRYPTED_PDF`) und Seitenzahl (`<= 5`), `pdf-extract` extrahiert den Textlayer im Speicher (`>= 20` druckbare Zeichen, sonst `EMPTY_TEXT_LAYER`). Durch das Trait lässt sich der Parser bei Bedarf gegen ein anderes Rust-Crate (z. B. `pdf_oxide`) oder `pdfium-render` austauschen.
3. **Duale Output-Validierung (C1):** Ergebnisse für `profile=invoice` werden zwingend in das `Invoice`-Struct deserialisiert. Benutzerdefinierte Schemas werden bereits beim Request-Start mit `jsonschema::validator_for` kompiliert (Fehler ergibt sofort `400 INVALID_SCHEMA`) und vor der Antwort geprüft (Verletzung ergibt `422 SCHEMA_VALIDATION_FAILED`).

## Konsequenzen & Trade-offs

### Vorteile
- Ohne C/C++-Abhängigkeiten (wie PDFium oder OpenSSL) bleibt das Container-Image bei ca. 25-40 MB (`NFA-06`) und lässt sich leicht cross-compilen.
- Kaputte JSON-Antworten (`NFA-03`), vergessene Temp-Dateien (`NFA-04`) und ungültige Schemas (`INVALID_SCHEMA`) werden zuverlässig und ohne unnötigen Token-Verbrauch abgefangen.
- Da die PDF-Binärdaten direkt nach dem Parsing freigegeben werden, liegt während eines Wartezustands bei Gemini nur der extrahierte Text im RAM.

### Nachteile & Risiken
- **Grenzen von `pdf-extract` bei seltenen Fonts:** Exotische Custom-Encodings oder komplexe Mehrspalten-Layouts können unvollständigen Text liefern. Dank `PdfParser`-Trait kann die Implementierung in Phase 3 gezielt getauscht werden; zudem fängt der KI-Fallback Textlücken auf.
- **Keine Historie im MVP:** Da nichts gespeichert wird, sind asynchrone Langläufer-Jobs (`US-10`) noch nicht enthalten und folgen bei Bedarf über einen flüchtigen In-Memory-Cache mit TTL.
