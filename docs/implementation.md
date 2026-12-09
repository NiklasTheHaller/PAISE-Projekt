# Implementierungsdokumentation: DocuPulse (Phase 3)

**Projekt:** DocuPulse – Leichtgewichtige Document Processing API (PDF-zu-JSON)  
**Phase:** 3 – Implementierung (MVP)  
**Bezug:** [docs/requirements.md](requirements.md), [docs/mvp.md](mvp.md), [docs/architecture.md](architecture.md), [ADR-001](adr/ADR-001-modular-monolith-rust-axum.md)–[ADR-003](adr/ADR-003-stateless-in-memory-zero-retention-and-dual-validation.md)  
**Stand:** Dezember 2026

---

## 1. Implementierungsüberblick & MVP-Abdeckung

In Phase 3 wurde das in Phase 1 definierte MVP (**`US-01` bis `US-07`**, **`FA-01` bis `FA-10`**) auf Basis des modularen Monolithen aus Phase 2 vollständig in Rust (`edition = "2024"`) implementiert. Erweiterungen außerhalb des MVP-Scopes (`US-08` Vision-Fallback, `US-09` Swagger-UI, `US-10` Async-Jobs, `US-11` Grounding/Webhooks) wurden bewusst zurückgestellt, um den Kern-Durchstich („PDF rein → validiertes JSON raus“) stabil, schlank und vollständig überprüfbar umzusetzen.

| Anforderung | Implementierungsnachweis | Status |
| :--- | :--- | :--- |
| `US-01`, `FA-01` | `GET /health` in [src/api/health.rs](../src/api/health.rs), `POST /api/v1/extract` in [src/api/extract.rs](../src/api/extract.rs) | Umgesetzt |
| `US-02`, `FA-02`, `FA-03` | `PureRustPdfParser` in [src/pdf/pure_rust.rs](../src/pdf/pure_rust.rs) (`%PDF-`, Verschlüsselung, `<= 5` Seiten, `>= 20` druckbare Zeichen) | Umgesetzt |
| `US-03`, `FA-04`, `FA-05` | `SemanticEngine` ([src/extractor/local/](../src/extractor/local/mod.rs)) + `Orchestrator` ([src/pipeline/orchestrator.rs](../src/pipeline/orchestrator.rs)) | Umgesetzt |
| `US-04`, `FA-06` | `Invoice`/`LineItem` ([src/domain/invoice.rs](../src/domain/invoice.rs)) + `extract_invoice_draft` ([src/extractor/local/invoice.rs](../src/extractor/local/invoice.rs)) | Umgesetzt |
| `US-05`, `FA-07` | XOR-Prüfung (`profile` vs. `schema`), `compile_custom_schema` ([src/validation/mod.rs](../src/validation/mod.rs)) + `schema_kv` ([src/extractor/local/schema_kv.rs](../src/extractor/local/schema_kv.rs)) | Umgesetzt |
| `US-06`, `FA-08`, `NFA-03` | `OutputValidator` in [src/validation/mod.rs](../src/validation/mod.rs) (Serde + `jsonschema`, Markdown-Fence-Bereinigung) | Umgesetzt |
| `US-07`, `FA-09` | `AppError` & alle 12 `ErrorCode`-Varianten in [src/error.rs](../src/error.rs) + JSON-Fallback-Handler | Umgesetzt |
| `FA-10`, `NFA-04` | Reine In-Memory-Verarbeitung (`bytes::Bytes`, kein Temp-File-I/O), datenfreie JSON-Logs, `"store": false` bei Gemini | Umgesetzt |
| `NFA-01`, `NFA-05`, `NFA-07` | Release-Latenz 3–18 ms (live gemessen), `reqwest`-Timeout 15 s (`504`), Offline-Tests `< 2 s` ohne Internet/API-Key | Umgesetzt |

---

## 2. Architekturkonformität & Modulstruktur

Die Umsetzung folgt der leichtgewichtigen Hexagonal-Struktur (Ports & Adapters) aus [docs/architecture.md](architecture.md) und [ADR-001](adr/ADR-001-modular-monolith-rust-axum.md):

- **Eingehender HTTP-Adapter (`src/api/`):** `mod.rs`, `health.rs`, `extract.rs` kapseln `axum`-Routing, `ConcurrencyLimitLayer`, `TraceLayer` und Streaming-Multipart-Parsing. Die Geschäftslogik kennt keine HTTP-Typen.
- **Domäne & Fehlervertrag (`src/domain/`, `src/error.rs`):** Enthält `Invoice`, `LineItem`, `ExtractionRequest`, `ExtractionTarget`, `LocalExtractionDraft`, `ExtractionResponse`, `ErrorResponse` und `AppError`.
- **Pipeline (`src/pipeline/orchestrator.rs`):** `Orchestrator` implementiert `ExtractionService` und verbindet die Ports `PdfParser`, `SemanticEngine` und `LlmClient`.
- **Ausgehender Port `PdfParser` (`src/pdf/`):** `PureRustPdfParser` nutzt `lopdf` für Struktur-/Verschlüsselungs-/Seitenzahlprüfung und `pdf-extract` (mit `catch_unwind`-Schutz und `lopdf::Document::extract_text` als Fallback) in `tokio::task::spawn_blocking`.
- **Stufe 1 – Lokale semantische Extraktion (`src/extractor/local/`):**
  - `normalizer.rs`: DE/EN-Datumsformate via `chrono::NaiveDate`, DE/EN-Beträge (`1.190,00`, `$1,190.00`, `1.190,-`) und Währungs-Normalisierung (`EUR`, `USD`, `CHF`, `GBP`).
  - `invoice.rs`: Rechnungsnummern-, Datums-, Aussteller-, Steuer-, Gesamtbetrags- und Positionstabellen-Heuristik inklusive Netto+Steuer/Brutto-Plausibilitätsprüfung vor dem Short-Circuit.
  - `schema_kv.rs`: Generisches Schlüssel-Wert-Matching mit DE/EN-Synonymen und Typkonvertierung (`string`, `number`, `integer`, `boolean`) für benutzerdefinierte Schemas.
- **Stufe 2 – Cloud-AI-Fallback (`src/extractor/llm/`):** `GeminiClient` implementiert `LlmClient` mit `reqwest` (`rustls-tls`) und `UnconfiguredLlmClient` liefert deterministisch `503 LLM_FALLBACK_UNAVAILABLE`, wenn kein `GEMINI_API_KEY` gesetzt ist.
- **Validierung (`src/validation/mod.rs`):** Duale Prüfung über `serde` (`Invoice` + strikte Kalenderdatum-/Währungs-/Betragsregeln) sowie `jsonschema` (`Draft 7` / `2020-12`).

---

## 3. Wesentliche technische Entscheidungen

1. **SSRF-sichere Schema-Validierung (`jsonschema` ohne Default-Features):**
   In `Cargo.toml` wird `jsonschema = { version = "0.65", default-features = false }` eingebunden. Dadurch sind `resolve-http` und `resolve-file` deaktiviert — ein Client kann über `$ref` im hochgeladenen Schema weder lokale Dateien noch interne Netzwerkziele abfragen. Zusätzlich begrenzt `MAX_SCHEMA_BYTES` (64 KiB) die Schema-Größe vor dem Parsing.
2. **Garantiertes JSON-Fehlerformat bei `413 FILE_TOO_LARGE`:**
   Statt Axums eingebautes `DefaultBodyLimit` zu verwenden (welches bei Überschreitung eine Plain-Text-Antwort liefert), wird das Standard-Body-Limit auf `/api/v1/extract` deaktiviert und das 10-MB-Limit explizit über `Content-Length`-Vorprüfung sowie während des Chunk-Streamings (`while let Some(chunk) = field.chunk().await`) geprüft. So bleibt `NFA-03` (100 % `application/json`) auch bei zu großen Uploads erfüllt und es werden nie mehr als 10 MB im RAM gepuffert.
3. **Sicheres Konfigurations- und Secret-Handling (`src/config.rs`):**
   `AppConfig` implementiert `std::fmt::Debug` manuell und ersetzt `gemini_api_key` stets durch `"[REDACTED]"`. Die Methode `AppConfig::from_lookup` trennt das Einlesen der Umgebungsvariablen von der Validierung, sodass Unit-Tests ohne `unsafe { std::env::set_var(...) }` (verboten/unsafe in Rust 2024) deterministisch laufen.
4. **Prompt-Injection-Schutz & Zero Data Retention im Fallback (`src/extractor/llm/`):**
   Dokumenttext wird in `<DOCUMENT_TEXT>...</DOCUMENT_TEXT>`-Delimitern vom `system_instruction`-Teil isoliert; gleichzeitig setzt `GeminiClient` `"store": false` auf jedem Request an die Interactions API und loggt bei Fehlern ausschließlich HTTP-Statuscodes, niemals Dokumentinhalte oder API-Keys.
5. **ReDoS-Schutz & nicht-blockierende Ausführung:**
   Alle regulären Ausdrücke nutzen `std::sync::LazyLock<regex::Regex>` (endliche Automaten mit linearer Laufzeit $O(n)$). CPU-gebundene Schritte (`PdfParser`, `SemanticEngine`) laufen in `tokio::task::spawn_blocking`; die rohen `Bytes` des PDFs werden unmittelbar nach Abschluss von `PdfParser::parse` gedroppt, noch bevor ein bis zu 15 s dauernder Netzwerkaufruf startet.

---

## 4. Bewusste Abweichungen von der Phase-2-Architektur

Alle während der Implementierung notwendigen Anpassungen gegenüber [docs/architecture.md](architecture.md) und den ADRs sind hier transparent festgehalten:

1. **Gemini-Modell & API-Endpunkt (`gemini-2.5-flash` → `gemini-3.5-flash-lite` + Interactions API):**
   In Phase 2 war `gemini-2.5-flash` über `generateContent` geplant. Da `gemini-2.5-flash` zum 01.12.2026 als *deprecated* eingestuft wurde (automatisches Routing auf `gemini-3.5-flash-lite`), verwendet die Implementierung standardmäßig **`gemini-3.5-flash-lite`** (konfigurierbar über `GEMINI_MODEL`) und die moderne **Gemini Interactions API** (`POST /v1beta/interactions` mit `response_format` und `"store": false`). Die Schnittstelle bleibt hinter dem `LlmClient`-Trait gekapselt.
2. **Zusätzliche `src/lib.rs` neben `src/main.rs`:**
   Phase 2 listete im Dateibaum nur `src/main.rs`. Um Offline-Integrationstests (`tests/integration_extract.rs`) direkt mit injiziertem `MockLlmClient` gegen den echten Axum-Router ausführen zu können (`build_app_with_services`), wurde `src/lib.rs` als Bibliothekskern ergänzt; `src/main.rs` bleibt ein schlanker Binary-Einstiegspunkt.
3. **Abgestimmte `lopdf`-Version (`0.42` statt aktuellstem Major-Release):**
   `pdf-extract 0.12.1` hängt intern von `lopdf 0.42` ab. Durch explizites Pinnen auf `lopdf = "0.42"` (mit `default-features = false`) werden doppelte `lopdf`-Versionen im Abhängigkeitsbaum sowie unnötiger Binary-Bloat vermieden.
4. **Mindestwert `processing_time_ms >= 1`:**
   Da die lokale Extraktion in Rust bei kompakten PDFs unter 1 ms dauern kann (`elapsed.as_millis() == 0`), wird `processing_time_ms` via `.max(1)` auf mindestens `1` ms gesetzt, um das Akzeptanzkriterium `Integer > 0` aus `US-01` strikt einzuhalten.
5. **Erweiterte Plausibilitätsregeln im `CompletenessCheck`:**
   - Bei `profile=invoice` akzeptiert die Summenprüfung sowohl `sum(line_items) ≈ total_amount` (Brutto-Positionen) als auch `sum(line_items) + tax_amount ≈ total_amount` (Netto-Positionen wie im Beispiel in `README.md`).
   - Bei `schema={...}` ohne `required`-Array verhindert eine Mindestabdeckung (`matched_properties > 0`), dass Stufe 1 ein leeres `{}` lokal kurzschließt statt den Cloud-AI-Fallback auszulösen.
6. **Aktualisierte Container-Basis (`Dockerfile`):**
   Statt `rust:1.82-slim-bookworm` aus [docs/hosting.md](hosting.md) nutzt das `Dockerfile` `rust:1-slim-bookworm` im Builder-Stage und `gcr.io/distroless/cc-debian12:nonroot` als unprivilegiertes Runtime-Image, passend zu Rust Edition 2024 und der lokalen `Cargo.lock`-Version.

---

## 5. Sicherheitsprüfung & Verifikation

- **Statische Analyse & Formatierung:** `cargo fmt --all -- --check` und `cargo clippy --all-targets -- -D warnings` laufen fehler- und warnungsfrei.
- **Automatisierte Tests (`cargo test`):** 44 Tests (25 Unit-Tests inkl. `wiremock`-Tests für `GeminiClient`, 6 API-Validierungstests, 2 Health-Smoke-Tests, 5 PDF-Parser-Tests, 6 End-to-End-Hybrid-Integrationstests) laufen vollständig offline und deterministisch in unter 2,5 Sekunden (`NFA-07`).
- **Live-Verifikation (Release-Binary `target/release/docupulse.exe`):**
  - `GET /health` → `HTTP 200`, `llm_fallback_configured: false`.
  - `POST /api/v1/extract` mit `examples/rechnung.pdf` + `profile=invoice` → `HTTP 200`, `"extraction_source": "local"`, `processing_time_ms: 18` (`NFA-01` ≤ 50 ms erfüllt).
  - `POST /api/v1/extract` mit `examples/zertifikat.pdf` + Custom-Schema → `HTTP 200`, `"extraction_source": "local"`, `processing_time_ms: 3`.
  - `POST /api/v1/extract` mit `examples/scan_leer.pdf` + `profile=invoice` → `HTTP 422`, `error_code: "EMPTY_TEXT_LAYER"`.
- **Docker-Verifikation (`NFA-06`):**
  - `docker build -t docupulse:local .` erfolgreich durchgeführt; resultierende Image-Größe: **62,8 MB** (unter dem Zielwert `< 80 MB` aus `NFA-06`).
  - Container-Smoke-Test (`docker run -d --rm -p 18080:8080 docupulse:local`) verifiziert: `GET /health` → `HTTP 200`, `POST /api/v1/extract` mit `examples/rechnung.pdf` (`profile=invoice`) → `HTTP 200` (`"extraction_source": "local"`, `processing_time_ms: 7`), `examples/scan_leer.pdf` → `HTTP 422` (`EMPTY_TEXT_LAYER`).

---

## 6. Bekannte Grenzen & Ausblick auf Phase 4

- **Live-Gemini-Test ohne API-Key:** Da aktuell kein `GEMINI_API_KEY` hinterlegt ist, wurde der Cloud-Fallback in Phase 3 gegen `wiremock` (HTTP-Protokoll-, Header-, `"store": false`-, `502`- und `504`-Tests) sowie `MockLlmClient` verifiziert; ein Live-Test mit echtem API-Key kann jederzeit per `.env` nachgeholt werden.
- **Phase 4 (Qualitätssicherung & Tests):** Aufbauend auf der vorhandenen Offline-Testbasis werden in Phase 4 systematische Testmatrizen, Grenzwert-/Fuzz-Tests für komplexe PDF-Layouts, Lasttests (`ConcurrencyLimitLayer`) sowie detaillierte Speicher- und Latenzmessungen ergänzt und ausgewertet.
