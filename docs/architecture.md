# Softwarearchitektur: DocuPulse

Projekt: DocuPulse - Leichtgewichtige Document Processing API (PDF-zu-JSON)
Phase: 2 - Softwarearchitektur & Technisches Design
Architekturstil: Zustandsloser Modularer Monolith mit leichtgewichtiger Hexagonal-Struktur (Ports & Adapters)
Stand: November 2026

## 1. Architekturüberblick & Ziele

Die Architektur leitet sich direkt aus den Anforderungen in [docs/requirements.md](requirements.md) und [docs/mvp.md](mvp.md) ab. DocuPulse nimmt PDFs entgegen, extrahiert strukturierte Daten ohne Datenbank oder Festplattenpersistenz und liefert validiertes JSON zurück.

### 1.1 Leitprinzipien

1. **Modularer Monolith statt verteilter Dienste:** "Modularer Monolith" beschreibt hier die Deployment-Einheit: Eine einzelne kompilierte Rust-Anwendung in einem Container deckt alle MVP-Anforderungen ohne Broker- oder Cluster-Overhead ab.
2. **Local-First Hybrid-Extraktion:** Jedes gültige PDF durchläuft zuerst eine lokale Extraktion im Arbeitsspeicher (< 50 ms, 0 € API-Kosten). Nur wenn Pflichtfelder fehlen oder unplausibel sind, greift der Fallback auf die Google Gemini API (`gemini-2.5-flash`).
3. **Zero Data Retention:** PDF-Bytes, extrahierter Text und JSON-Antworten liegen ausschließlich im Arbeitsspeicher des jeweiligen Requests und werden danach freigegeben (`Drop`).
4. **Leichtgewichtige Hexagonal-Struktur (Ports & Adapters):** Im Inneren der Anwendung bleiben Domäne und Pipeline unabhängig von Frameworks: `api` dient als eingehender HTTP-Adapter, `domain` und `pipeline` bilden den Kern, und `PdfParser` sowie `LlmClient` kapseln als ausgehende Ports austauschbare Adapter für Offline-Tests (< 5 s) und spätere Erweiterungen (`US-08` bis `US-11`).

### 1.2 Anforderungs-Traceability

| Anforderung | Inhalt / Zielwert | Architekturmechanismus |
| :--- | :--- | :--- |
| `US-01`, `FA-01` | Synchroner Upload `POST /api/v1/extract`, `GET /health` | `axum`-Router mit `Multipart`-Extractor und Health-Handler |
| `US-02`, `FA-02`, `FA-03` | Magic-Byte-Check (`%PDF-`), kein Passwort, max. 5 Seiten, mind. 20 Zeichen | Vorgelagerter `PureRustPdfParser` in `tokio::task::spawn_blocking` |
| `US-03`, `FA-04`, `FA-05` | Lokale Extraktion zuerst, Gemini-Fallback nur bei Lücken | Zweistufiger `pipeline::Orchestrator` mit Plausibilitätsprüfung |
| `US-04`, `US-05`, `FA-06`, `FA-07` | `profile=invoice` XOR `schema={...}` | Exklusivitätsprüfung im Request-Parser, `ExtractionTarget`-Enum |
| `US-06`, `FA-08`, `NFA-03` | Valides, schema-konformes JSON ohne Markdown-Reste | Duale Validierung (`serde` für `Invoice`, `jsonschema` für Custom-Schemas) |
| `US-07`, `FA-09` | Einheitliches Fehlerformat (`400`, `413`, `422`, `502`, `503`, `504`) | Zentraler `AppError`-Typ mit `axum::response::IntoResponse` |
| `FA-10`, `NFA-04` | Zero Data Retention (0 Bytes auf Disk oder in Logs) | In-Memory-Verarbeitung (`bytes::Bytes`), kein Disk-I/O, datenfreie Logs |
| `NFA-01` | Lokale Pipeline-Latenz <= 50 ms (1-5 Seiten) | Native Rust-Binary, lineare `regex`-DFAs, kein Netzwerk-Hop |
| `NFA-02`, `NFA-06` | Idle-RAM <= 50 MB, Container-Image < 80 MB | Statische Rust-Binary ohne VM/GC, Multi-Stage-Docker (~25-40 MB) |
| `NFA-05` | 15 s Timeout für KI-Fallback, kein Blockieren | `reqwest`-Timeout (15 s) + non-blocking `tokio`-Tasks + `spawn_blocking` |
| `NFA-07` | Offline-Lauffähigkeit & Mock-Tests < 5 s | `LlmClient`-Trait mit `MockLlmClient`; `GEMINI_API_KEY` optional |

## 2. Vergleich von Architekturvarianten

Für die Systemstruktur wurden drei Varianten gegen die Anforderungen aus Phase 1 verglichen.

### 2.1 Untersuchte Varianten

- **Variante A - Zustandsloser Modularer Monolith (Ausgewählt):** Eine kompilierte Rust-Anwendung (`axum` + `tokio`) in einem einzelnen Container, intern per Ports & Adapters in die Module `api`, `pipeline`, `pdf`, `extractor::local`, `extractor::llm`, `validation` und `domain` gegliedert.
- **Variante B - Microservices mit Message Queue:** Aufteilung in Rust/Go-API-Gateway, Python-PDF/NLP-Service und separaten AI-Worker hinter RabbitMQ oder Redis.
- **Variante C - Serverless Functions (FaaS):** Aufteilung auf Cloud-Funktionen (z. B. AWS Lambda + API Gateway) für Vorprüfung, lokale Extraktion und Gemini-Fallback.

### 2.2 Variantenvergleich

| Kriterium | Variante A: Modularer Monolith | Variante B: Microservices + Queue | Variante C: Serverless (FaaS) |
| :--- | :--- | :--- | :--- |
| Lokale Latenz (`NFA-01`: <= 50 ms) | Sehr gut (5-25 ms, In-Process) | Schlecht (60-200+ ms, IPC + Queue) | Instabil (Cold Starts 200 ms-2 s) |
| RAM & Image (`NFA-02`, `NFA-06`) | ~15-30 MB RAM, ~30 MB Image | > 400 MB (Python-Runtime + Broker) | Schwer messbar, Paket-Limits |
| Entwicklungs- & Betriebsaufwand | Gering (1 Repo, 1 Build) | Hoch (Broker, Compose/K8s, Tracing) | Mittel-Hoch (IAM, Vendor-Lock-in) |
| Datenschutz / RAM (`NFA-04`) | Alles im Prozess-RAM | Zwischenpuffer im Message Broker | Kollision mit 6-MB-Lambda-Limit |
| Offline-Testbarkeit (`NFA-07`) | Sehr gut (< 5 s per Traits) | Aufwendig (Testcontainer nötig) | Schwierig (Cloud-Emulatoren) |
| Erweiterbarkeit (`US-08`-`US-11`) | Gut (`tokio::mpsc` für `US-10`) | Sehr hoch (Worker getrennt) | Gut (Event-Trigger) |

### 2.3 Entscheidung & Trade-offs

Ausgewählt wurde **Variante A (Zustandsloser Modularer Monolith in Rust)**. Sie erfüllt als einzige Variante alle harten NFAs (`NFA-01`, `NFA-02`, `NFA-06`, `NFA-07`) ohne Infrastruktur-Overhead. Variante C scheitert bereits am 10-MB-Upload-Limit (`FA-01`), weil viele FaaS-Gateways synchrone Payloads auf 6 MB begrenzen. Variante B würde durch Serialisierung und einen Message Broker mehr Latenz, Speicherbedarf und Betriebsaufwand erzeugen als im Semesterprojekt sinnvoll ist.

Trade-offs von Variante A:
- **Keine getrennte Skalierung pro Stufe:** PDF-Parsing und API-Server teilen sich CPU und RAM. Da der Service zustandslos ist, lässt sich bei Bedarf einfach der gesamte Container horizontal skalieren.
- **Rust-Typsystem:** Erfordert zu Beginn mehr Modellierungsaufwand (`Send + Sync`, Ownership) als Python, verhindert dafür aber Laufzeit- und Speicherfehler.
- **Erweiterung für `US-10` (Async Jobs):** Für PDFs bis 25 Seiten reicht zunächst ein interner Worker (`tokio::sync::mpsc` + begrenzter In-Memory-Status). Falls später Persistenz nötig wird, greift die Trait-Grenze.

## 3. Technologieauswahl

| Kategorie | Gewählte Technologie | Begründung | Verworfene Alternative |
| :--- | :--- | :--- | :--- |
| Sprache & Runtime | Rust (1.75+) + Tokio | Erfüllt `NFA-01`, `NFA-02` und `NFA-04` (sofortiges `Drop` ohne GC). `spawn_blocking` hält die Event-Loop frei. | Python / FastAPI: ~80-150 MB Basis-RAM, größere Images, GIL bei CPU-Arbeit. |
| Web-Framework | Axum (0.7+) + Tower | Typsichere Extraktoren (`Multipart`), `RequestBodyLimitLayer` (10 MB) und `ConcurrencyLimitLayer`. | Actix-Web: ähnlich schnell, nutzt aber das `tower`-Ökosystem weniger durchgängig. |
| PDF-Parsing | `lopdf` + `pdf-extract` hinter `PdfParser`-Trait | Reines Rust ohne C/C++-Bibliotheken hält das Image klein (`NFA-06`) und vereinfacht Cross-Compiling. | `pdfium-render`: höhere Genauigkeit, bündelt aber ~15-20 MB native C++-Libs. `lopdf` allein: kein fertiges CMap-Text-Decoding. |
| Lokale Extraktion | `regex` + `chrono` | `regex` arbeitet mit endlichen Automaten in linearer Zeit O(n) (Schutz vor ReDoS) für schnelle DE/EN-Heuristiken (`FA-04`). | Lokale ONNX/NLP-Modelle: 100-500 MB Gewichte sprengen `NFA-02` und `NFA-06`. |
| Validierung | `serde`, `serde_json`, `jsonschema` | `serde` prüft das feste `Invoice`-Profil zur Compile-Zeit, `jsonschema` (Draft 7 / 2020-12) dynamische Schemas zur Laufzeit (`NFA-03`). | Manuelle `Value`-Prüfung: zu fehleranfällig bei verschachtelten Schemas. |
| KI-Client | `reqwest` (`rustls-tls`) + Gemini (`gemini-2.5-flash`) | `rustls-tls` vermeidet System-OpenSSL; 15 s Timeout (`NFA-05`); `responseMimeType: "application/json"`; hinter `LlmClient` testbar. | OpenSSL-`reqwest`: erschwert Minimal-Container. Offizielle SDKs: für Rust nicht verfügbar. |
| Logging | `tracing` + `tracing-subscriber` | Strukturierte JSON-Logs (`request_id`, `status`, `extraction_source`, `processing_time_ms`) ohne Nutzdaten (`NFA-04`). | `println!` / `log`: keine Async-Spans über `spawn_blocking` hinweg. |
| Datenbank | Keine im MVP | Erfüllt `FA-10`, `NFA-04` und den Scope in `docs/mvp.md`. | PostgreSQL / SQLite / Redis: unnötig und datenschutzkritisch. |

## 4. Architekturdiagramme (C4-Modell)

### 4.1 C4 Level 1 - System Context

Zeigt DocuPulse als System im Zusammenspiel mit Aufrufern und der externen Gemini API.

```mermaid
flowchart LR
    Client["Client / Entwickler<br>(curl, Backend, Frontend)"]
    DocuPulse["DocuPulse API<br>(PDF-zu-JSON REST-API)"]
    Gemini["Google Gemini API<br>(gemini-2.5-flash)"]

    Client -->|"HTTPS POST Multipart<br>PDF + profile XOR schema"| DocuPulse
    DocuPulse -->|"HTTPS POST (nur Fallback)<br>Text + Teil-Treffer + Schema"| Gemini
    Gemini -->|"JSON-Antwort"| DocuPulse
    DocuPulse -->|"HTTP 200 JSON oder Fehler"| Client
```

### 4.2 C4 Level 2 - Container

Zeigt den einzelnen zustandslosen Container ohne Festplatten- oder Datenbank-Persistenz.

```mermaid
flowchart TD
    Client["Client / Aufrufendes System"]

    subgraph Host["Container Runtime (Cloud Run / Docker < 80 MB)"]
        App["DocuPulse Server (Rust Binary)<br>Axum HTTP (Port 8080/8000, max. 10 MB)<br>Verarbeitung nur im RAM"]
        Env["Env-Variablen<br>GEMINI_API_KEY (optional), PORT, LOG_LEVEL"]
    end

    Gemini["Google Gemini API<br>(generativelanguage.googleapis.com)"]

    Client -->|"HTTPS (REST / JSON)"| App
    Env -.->|"Start-Konfiguration"| App
    App -->|"HTTPS + rustls (15 s Timeout)<br>nur im Fallback-Pfad"| Gemini
```

### 4.3 C4 Level 3 - Components

Zeigt die interne Modulaufteilung, die Trait-Grenzen (`PdfParser`, `LlmClient`) und die Auslagerung auf `spawn_blocking`.

```mermaid
flowchart TD
    Client["HTTP Client"] --> Router["api::router<br>GET /health, POST /api/v1/extract"]

    subgraph API["API-Schicht (Async Tokio)"]
        Router --> Multipart["api::multipart<br>Max. 10 MB, XOR-Check"]
        Multipart --> ErrorMapper["api::error<br>AppError -> HTTP + JSON"]
    end

    Multipart --> Orchestrator["pipeline::Orchestrator<br>Hybrid-Steuerung & Zeitmessung"]

    subgraph PDF["PDF-Adapter (spawn_blocking)"]
        PdfTrait["pdf::PdfParser (Trait)"]
        PureRustPdf["pdf::PureRustPdfParser<br>lopdf + pdf-extract (<= 5 Seiten, >= 20 Zeichen)"]
        PdfTrait -.-> PureRustPdf
    end

    subgraph LocalEngine["Stufe 1: Lokale Extraktion (spawn_blocking)"]
        LocalSem["extractor::local::SemanticEngine<br>DE/EN-Labels, Normalisierung, Tabellen"]
        Plausibility["pipeline::CompletenessCheck<br>Pflichtfelder & Plausibilität"]
    end

    subgraph Fallback["Stufe 2: KI-Fallback (Async Tokio)"]
        LlmTrait["extractor::llm::LlmClient (Trait)"]
        GeminiClient["GeminiClient (reqwest + rustls)"]
        MockClient["MockLlmClient (Offline-Tests)"]
        LlmTrait -.-> GeminiClient
        LlmTrait -.-> MockClient
    end

    Validator["validation::OutputValidator<br>serde (Invoice) / jsonschema"]

    Orchestrator -->|"1. PDF-Bytes"| PdfTrait
    Orchestrator -->|"2. Textlayer"| LocalSem
    LocalSem --> Plausibility
    Plausibility -->|"Vollständig (Short-Circuit)"| Validator
    Plausibility -->|"Unvollständig / Custom Schema"| LlmTrait
    GeminiClient -->|"HTTPS POST"| GeminiAPI["Google Gemini API"]
    LlmTrait -->|"Roh-JSON"| Validator
    Validator -->|"Valides JSON"| Router
    Validator -.->|"Fehler"| ErrorMapper
```

### 4.4 Modulstruktur & Geplantes Repository-Layout

| Modul | Verantwortlichkeit |
| :--- | :--- |
| `api::router` & `api::multipart` | Routing, 10-MB-Stream-Limit, XOR-Prüfung (`profile` vs. `schema`) und Schema-Syntaxcheck (`INVALID_SCHEMA`). |
| `api::error` | Einheitliches Mapping von `AppError` auf HTTP-Statuscodes und `ErrorResponse`-JSON. |
| `pipeline::Orchestrator` | Steuert den Ablauf (`PdfParser` -> `SemanticEngine` -> `CompletenessCheck` -> optional `LlmClient` -> `OutputValidator`) und misst `processing_time_ms`. |
| `pdf::PdfParser` | Prüft `%PDF-`-Header, Verschlüsselung, Seitenzahl (1-5) und Textlänge (>= 20 druckbare Zeichen) in `spawn_blocking`. |
| `extractor::local::SemanticEngine` | DE/EN-Label-Matching, Normalisierung von Datum (`YYYY-MM-DD`), Beträgen (`1190.00`) und Währungen (`EUR`), Positions-Heuristik und Key-Value-Matching. |
| `extractor::llm::LlmClient` | Sendet extrahierten Text, lokale Teil-Treffer und Ziel-Schema mit 15 s Timeout an Gemini. Ohne `GEMINI_API_KEY` meldet der Client `LlmFallbackUnavailable`. |
| `validation::OutputValidator` | Validiert das Ergebnis gegen `Invoice` (`serde`) bzw. das kompilierte `jsonschema`-Objekt (`NFA-03`). |

```text
src/
  main.rs                 # Bootstrap, Tokio-Runtime, Tracing, graceful shutdown
  config.rs               # Env-Config (PORT, GEMINI_API_KEY, MAX_CONCURRENT_REQUESTS)
  error.rs                # AppError & ErrorCode -> HTTP-Status-Mapping
  api/
    mod.rs                # Axum Router & Tower Middleware-Stack
    health.rs             # GET /health Handler
    extract.rs            # POST /api/v1/extract Multipart-Handler & XOR-Check
  domain/
    mod.rs
    invoice.rs            # Invoice & LineItem Structs (profile=invoice)
    request.rs            # ExtractionRequest, ExtractionTarget, ExtractionProfile
    response.rs           # ExtractionResponse, ExtractionSource, DocumentMeta, ErrorResponse
  pipeline/
    mod.rs
    orchestrator.rs       # Zweistufiger Hybrid-Router & Completeness/Plausibility-Check
  pdf/
    mod.rs                # PdfParser Trait & ParsedDocument
    pure_rust.rs          # Implementierung mit lopdf + pdf-extract
  extractor/
    mod.rs
    local/
      mod.rs              # SemanticEngine
      normalizer.rs       # Datum, Währung, Zahlenformate (DE/EN)
      invoice.rs          # Rechnungs- & Tabellen-Heuristiken
      schema_kv.rs        # Generisches Key-Value-Matching für Custom-Schemas
    llm/
      mod.rs              # LlmClient Trait
      gemini.rs           # GeminiClient (reqwest + rustls)
  validation/
    mod.rs                # Dualer Validator (Invoice + jsonschema)
tests/
  fixtures/               # Synthetische Test-PDFs (Rechnungen, Scans, korrupte Dateien)
  integration_extract.rs  # Offline-API-Tests mit MockLlmClient (< 5 s)
```

## 5. Datenmodell (In-Memory)

Im MVP gibt es keine Datenbank (`FA-10`, `NFA-04`). Das Datenmodell beschreibt ausschließlich die flüchtigen Request-, Domänen- und Response-Objekte im Arbeitsspeicher.

### 5.1 Klassendiagramm

```mermaid
classDiagram
    class ExtractionRequest {
        +String filename
        +Bytes pdf_bytes
        +ExtractionTarget target
    }

    class ExtractionTarget {
        <<enumeration>>
        Profile(ExtractionProfile)
        CustomSchema(Value)
    }

    class ExtractionProfile {
        <<enumeration>>
        Invoice
    }

    class ParsedDocument {
        +String filename
        +u32 page_count
        +String raw_text
    }

    class LocalExtractionDraft {
        +Value partial_data
        +Vec~String~ missing_required_fields
        +bool is_complete_and_plausible
    }

    class Invoice {
        +String invoice_number
        +String date
        +String vendor
        +String currency
        +f64 total_amount
        +Option~f64~ tax_amount
        +Vec~LineItem~ line_items
    }

    class LineItem {
        +String description
        +f64 quantity
        +f64 unit_price
        +f64 total
    }

    class ExtractionResponse {
        +String status
        +ExtractionSource extraction_source
        +DocumentMeta document
        +Value data
        +u64 processing_time_ms
    }

    class ExtractionSource {
        <<enumeration>>
        Local
        CloudAi
    }

    class DocumentMeta {
        +String filename
        +u32 pages
    }

    class ErrorResponse {
        +String status
        +ErrorCode error_code
        +String message
    }

    ExtractionRequest *-- ExtractionTarget
    ExtractionTarget --> ExtractionProfile
    ExtractionRequest ..> ParsedDocument : geparst zu
    ParsedDocument ..> LocalExtractionDraft : Stufe 1
    LocalExtractionDraft ..> Invoice : bei Profile Invoice
    Invoice *-- "0..*" LineItem
    ExtractionResponse *-- ExtractionSource
    ExtractionResponse *-- DocumentMeta
```

Hinweis: Die 12 Werte von `ErrorCode` sind in Abschnitt 6.3 vollständig aufgelistet.

### 5.2 Feldspezifikation

#### Standardprofil `Invoice` (`profile=invoice`, `US-04`)

| Feld | JSON-Typ | Pflicht | Regel |
| :--- | :--- | :--- | :--- |
| `invoice_number` | `string` | Ja | Nicht-leer (z. B. `"RE-2026-9812"`) |
| `date` | `string` | Ja | ISO-8601 `YYYY-MM-DD` (normalisiert aus z. B. `14.10.2026`) |
| `vendor` | `string` | Ja | Nicht-leerer Name des Ausstellers/Lieferanten |
| `currency` | `string` | Ja | 3-stelliger ISO-4217-Code in Großbuchstaben (`"EUR"`, `"USD"`, `"CHF"`) |
| `total_amount` | `number` | Ja | Endbetrag (`>= 0`) |
| `tax_amount` | `number \| null` | Ja (nullable) | Steuerbetrag oder `null` (z. B. bei Kleinunternehmern) |
| `line_items` | `array<LineItem>` | Ja | Array von Positionen (leer `[]`, falls keine Einzelpositionen existieren) |

#### Objekt `LineItem`

| Feld | JSON-Typ | Pflicht | Regel |
| :--- | :--- | :--- | :--- |
| `description` | `string` | Ja | Positionsbeschreibung (nicht leer) |
| `quantity` | `number` | Ja | Menge (`> 0`, Standard `1` falls implizit) |
| `unit_price` | `number` | Ja | Einzelpreis |
| `total` | `number` | Ja | Gesamtpreis der Position (`~ quantity * unit_price`) |

#### Erfolgsantwort `ExtractionResponse` (`US-01`)

| Feld | JSON-Typ | Beschreibung |
| :--- | :--- | :--- |
| `status` | `string` | Immer `"success"` |
| `extraction_source` | `string` | `"local"` (Stufe 1) oder `"cloud_ai"` (Stufe 2) |
| `document.filename` | `string` | Dateiname aus dem Upload (Fallback `"document.pdf"`) |
| `document.pages` | `integer` | Seitenanzahl (`1` bis `5` im MVP) |
| `data` | `object` | Validiertes `Invoice`- oder Schema-Objekt |
| `processing_time_ms` | `integer` | Gesamte Verarbeitungsdauer in ms (`> 0`) |

### 5.3 Post-MVP Ausblick (`US-10` Async-Jobs)

Für spätere Dokumente bis 25 Seiten lässt sich ein temporäres In-Memory-Objekt `ExtractionJob` ergänzen (`job_id: Uuid`, `status: Queued | Processing | Completed | Failed`, `created_at: DateTime<Utc>`, `expires_at` als TTL).

## 6. Schnittstellen & API-Design

Beide MVP-Endpunkte antworten mit `Content-Type: application/json`.

### 6.1 `GET /health`

Liveness- und Readiness-Probe für Container-Orchestrierer.

Response (`200 OK`):
```json
{
  "status": "ok",
  "service": "docupulse",
  "version": "0.1.0",
  "llm_fallback_configured": true
}
```
`llm_fallback_configured` zeigt an, ob `GEMINI_API_KEY` gesetzt ist, ohne den Schlüssel preiszugeben.

### 6.2 `POST /api/v1/extract`

Synchroner Endpunkt (`multipart/form-data`) zum Hochladen und Extrahieren eines PDFs.

| Feld | Typ | Pflicht | Regeln |
| :--- | :--- | :--- | :--- |
| `file` | Binary (`application/pdf`) | Ja | Max. 10 MB, max. 5 Seiten, Magic-Bytes `%PDF-`, unverschlüsselt, >= 20 druckbare Zeichen |
| `profile` | String | XOR mit `schema` | Vordefiniertes Profil, im MVP nur `"invoice"` |
| `schema` | JSON-String | XOR mit `profile` | Gültiges JSON-Schema (Draft 7 / 2020-12) vom Typ `"object"` |

XOR-Regel: Es muss genau eines der Felder `profile` oder `schema` gesendet werden. Werden beide oder keines übergeben, antwortet der Server sofort mit `400 INVALID_PARAMETERS`.

#### Beispiel 1: Lokale Extraktion (`profile=invoice`, ohne KI-Aufruf)
```json
{
  "status": "success",
  "extraction_source": "local",
  "document": {
    "filename": "rechnung.pdf",
    "pages": 1
  },
  "data": {
    "invoice_number": "RE-2026-9812",
    "date": "2026-10-14",
    "vendor": "Acme Cloud Services GmbH",
    "currency": "EUR",
    "total_amount": 1190.0,
    "tax_amount": 190.0,
    "line_items": [
      {
        "description": "Server Hosting Q4",
        "quantity": 1,
        "unit_price": 1000.0,
        "total": 1000.0
      }
    ]
  },
  "processing_time_ms": 18
}
```

#### Beispiel 2: Custom-Schema (`schema={...}`, mit KI-Fallback)
```json
{
  "status": "success",
  "extraction_source": "cloud_ai",
  "document": {
    "filename": "zertifikat.pdf",
    "pages": 1
  },
  "data": {
    "recipient": "Max Mustermann",
    "course_name": "AI-Driven Software Engineering",
    "grade": 1.3
  },
  "processing_time_ms": 842
}
```

### 6.3 Einheitliches Fehlerformat & Statuscodes

Alle Fehler (`4xx` und `5xx`) liefern `{"status": "error", "error_code": "<CODE>", "message": "<Detailbeschreibung>"}` (`US-07`, `FA-09`):

| HTTP-Status | `error_code` | Auslöser | Pipeline-Phase |
| :--- | :--- | :--- | :--- |
| `400 Bad Request` | `INVALID_PARAMETERS` | Fehlendes `file`, beide/keines von `profile` und `schema`, kaputtes Multipart | API / Request-Check |
| `400 Bad Request` | `UNSUPPORTED_PROFILE` | Unbekannter Profilname (MVP erlaubt nur `"invoice"`) | API / Request-Check |
| `400 Bad Request` | `INVALID_SCHEMA` | `schema` ist kein valides JSON oder kein gültiges Schema (Draft 7 / 2020-12) | API / Request-Check |
| `400 Bad Request` | `INVALID_PDF` | Datei startet nicht mit `%PDF-` oder PDF-Struktur ist defekt | PDF-Validierung (lokal) |
| `400 Bad Request` | `ENCRYPTED_PDF` | PDF ist passwortgeschützt oder verschlüsselt | PDF-Validierung (lokal) |
| `413 Payload Too Large` | `FILE_TOO_LARGE` | Upload überschreitet 10 MB (`DefaultBodyLimit`) | HTTP / Multipart-Stream |
| `422 Unprocessable Entity` | `PAGE_LIMIT_EXCEEDED` | PDF hat im MVP mehr als 5 Seiten | PDF-Validierung (lokal) |
| `422 Unprocessable Entity` | `EMPTY_TEXT_LAYER` | Extrahierter Text hat < 20 druckbare Zeichen (Bild-Scan) | PDF-Textextraktion (lokal) |
| `422 Unprocessable Entity` | `SCHEMA_VALIDATION_FAILED` | Ergebnis verletzt auch nach Fallback das Ziel-Schema (`US-06`) | Output-Validierung |
| `502 Bad Gateway` | `UPSTREAM_AI_ERROR` | Gemini liefert HTTP-Fehler (`401`, `429`, `5xx`) oder unerwartete Antwort | Stufe 2 KI-Fallback |
| `503 Service Unavailable` | `LLM_FALLBACK_UNAVAILABLE` | Lokale Extraktion unvollständig und kein `GEMINI_API_KEY` konfiguriert | Hybrid-Router |
| `504 Gateway Timeout` | `UPSTREAM_AI_TIMEOUT` | Gemini antwortet nicht innerhalb von 15 Sekunden (`NFA-05`) | Stufe 2 KI-Fallback |

### 6.4 Post-MVP Schnittstellen (`Should-Have` / `Could-Have`)

- `GET /swagger-ui` & `GET /api-docs/openapi.json` (`US-09`): OpenAPI-Doku aus den Rust-DTOs via `utoipa`.
- `POST /api/v1/jobs` & `GET /api/v1/jobs/{job_id}` (`US-10`): Asynchrone Verarbeitung für Dokumente bis 25 Seiten (`202 Accepted`).
- Optionale Parameter (`US-08`, `US-11`): `enable_vision=true` für Scans, `include_grounding=true` für Seitenangaben, `webhook_url` für Callbacks.

## 7. Qualität, Security & Erweiterbarkeit

### 7.1 Security by Design
- **Untrusted Files:** Hartes 10-MB-Stream-Limit, `%PDF-`-Prüfung und Abweisung verschlüsselter oder defekter Dateien vor jeder Weiterverarbeitung.
- **ReDoS-Schutz:** Die Crate `regex` nutzt endliche Automaten ohne Backtracking und garantiert lineare Laufzeit O(n).
- **Prompt-Injection-Schutz:** Im Gemini-Prompt wird PDF-Text per Delimiter klar vom System-Prompt getrennt (inklusive Anweisung, Dokument-Instruktionen zu ignorieren). Zusätzlich erzwingen `responseMimeType: "application/json"` und `OutputValidator`, dass nur schema-konformes JSON ausgeliefert wird.
- **Secrets & Datenschutz:** `GEMINI_API_KEY` wird nur über Umgebungsvariablen geladen und nie geloggt. Logs speichern ausschließlich Metadaten (`request_id`, `pages`, `extraction_source`, `processing_time_ms`, `error_code`).

### 7.2 Performance & Concurrency
- **Non-blocking Event-Loop:** PDF-Parsing und lokale Heuristiken laufen über `tokio::task::spawn_blocking`, sodass `GET /health` und parallele Requests reaktionsfähig bleiben.
- **Lastbegrenzung:** `tower::limit::ConcurrencyLimitLayer` (z. B. max. 16 gleichzeitige `/extract`-Requests) schützt kleine Container (256-512 MB RAM) vor OOM-Kills.

### 7.3 Erweiterbarkeit
- **Scan-/Vision-Fallback (`US-08`):** `LlmClient` lässt sich um `extract_from_pdf_bytes(...)` erweitern; bei `EMPTY_TEXT_LAYER` steuert ein Flag, ob `422` zurückgeht oder Vision übernimmt.
- **Parser-Austausch:** Hinter `PdfParser` lässt sich `pdf-extract` bei Bedarf gegen `pdf_oxide` oder `pdfium-render` tauschen, ohne API- oder Pipeline-Code anzufassen.

## 8. Risikoanalyse & Gegenmaßnahmen

| # | Risiko / Schwachstelle | Auswirkung | Gegenmaßnahme |
| :--- | :--- | :--- | :--- |
| 1 | `pdf-extract` liefert bei komplexen CMaps oder Spalten unsortierten Text | Lokale Extraktion schlägt fehl | Whitespace-Normalisierung; automatischer Gemini-Fallback bei Lücken; Austauschbarkeit via `PdfParser`-Trait. |
| 2 | False Positives in der lokalen Heuristik | Falscher Wert (z. B. Kundennummer) verhindert den KI-Fallback | `CompletenessCheck` prüft Format (ISO-Datum, ISO-Währung) und Summenkonsistenz (`line_items` vs. `total_amount`) und weicht bei Zweifeln auf Gemini aus. |
| 3 | Fehlender `GEMINI_API_KEY` im Fallback | Serverabsturz oder unspezifischer `500`-Fehler | Kontrolliertes `503 LLM_FALLBACK_UNAVAILABLE`; lokaler Pfad bleibt komplett nutzbar (`NFA-07`). |
| 4 | RAM-Spitzen bei parallelen 10-MB-Uploads | OOM-Kill im 256-512-MB-Container | 10-MB-Limit beim Streaming, `ConcurrencyLimitLayer` und Freigabe der PDF-Bytes direkt nach `PdfParser` (vor dem 15-s-KI-Call). |
| 5 | Gemini Free-Tier Rate Limits (`HTTP 429`) oder Netzausfall | Fallback bricht ab | 15 s Timeout (`504`), Mapping auf `502 UPSTREAM_AI_ERROR` und geringerer API-Bedarf durch den lokalen Short-Circuit. |

Grundsatzentscheidungen aus dieser Architektur sind zusätzlich in [docs/adr/](adr/README.md) festgehalten.
