# 🦀 DocuPulse – Document Processing API
> **Leichtgewichtige, typsichere REST-API für Software-Entwickler: PDF-Dokumente einlesen, semantisch analysieren und als strikt validiertes JSON ausgeben.**

[![Rust](https://img.shields.io/badge/Rust-1.85+-DEA584.svg?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Axum](https://img.shields.io/badge/Axum-0.8+-black.svg)](https://github.com/tokio-rs/axum)
[![Serde](https://img.shields.io/badge/Serde-JSON-orange.svg)](https://serde.rs/)
[![Gemini API](https://img.shields.io/badge/AI-Google_Gemini_Flash-4285F4.svg)](https://ai.google.dev/)

---

## 1. Problemstellung & Projektidee

### Problemstellung
In fast jedem modernen Softwareprojekt müssen unstrukturierte oder semi-strukturierte PDF-Dokumente (z. B. Rechnungen, Belege, Zertifikate, Formulare) in strukturierte JSON-Daten für Datenbanken, Microservices oder Web-Frontends überführt werden.  
Entwickler stehen dabei vor drei typischen Problemen:
1. **Klassische OCR-/Parser-Pipelines** sind starr, brechen bei kleinsten Layout-Änderungen und erfordern oft schwerfällige Deployments (> 1 GB Docker-Images mit komplexen Systemabhängigkeiten).
2. **Große Enterprise-Cloud-Dienste** (wie AWS Textract oder Google Document AI) sind teuer, komplex in der Integration und liefern meist unübersichtliche Geometrie-Bäume statt direkt nutzbarer Fachdaten.
3. **Direkte LLM-Aufrufe** liefern häufig unzuverlässige Text- oder Markdown-Antworten (` ```json ... ``` `) ohne harte Schema-Garantie, was in nachgelagerten Services zu Laufzeitfehlern führt.

### Projektidee
**DocuPulse** löst dieses Problem durch eine schlanke, entwicklerzentrierte **Document Processing REST-API** mit einer **zweistufigen Local-First Hybrid-Architektur**.  
Entwickler senden ein PDF-Dokument zusammen mit einem vordefinierten Profil (`profile=invoice`) oder einem eigenen JSON-Schema (`schema={...}`) an einen einzigen HTTP-Endpunkt (`POST /api/v1/extract`). DocuPulse prüft und parst das PDF lokal im Arbeitsspeicher, führt zuerst eine **lokale semantische Informationsextraktion** (kontextuelle Schlüssel-Wert-Erkennung, Datums-/Währungs-/Betragsnormalisierung und Positionsheuristiken in < 50 ms) durch und greift nur bei unvollständigen Ergebnissen oder komplexen Custom-Schemas auf einen **externen KI-Fallback (Google Gemini Flash)** zurück. Durch strikte Server-Validierung wird garantiert, dass ausschließlich **100 % wohlgeformtes, schema-konformes JSON** zurückgegeben wird.

---

## 2. Zielgruppe

DocuPulse richtet sich gezielt an **Software-Entwickler und API-Integratoren**:

- **Backend- & Microservice-Entwickler:** Benötigen eine verlässliche, typsichere Schnittstelle, um PDF-Dokumente ohne eigenen Parsing-Code in strukturierte JSON-Objekte für ihre Geschäftslogik umzuwandeln – im Idealfall komplett lokal ohne externe API-Latenzen.
- **Fullstack- & Frontend-Entwickler:** Wollen Nutzern im Browser das Hochladen eines PDFs ermöglichen, um Formulare (z. B. Rechnungsdaten) sofort automatisch vorauszufüllen.
- **DevOps- & Platform-Engineers:** Bevorzugen leichtgewichtige, zustandslose Services ohne Datenbank-Zwang, mit minimalem RAM-Verbrauch (< 50 MB) und ohne schwere lokale ML-Container (> 1 GB).

---

## 3. Projektziel & Mehrwert

Das Ziel des Projekts ist die Entwicklung einer **realistischen, im Semester vollständig umsetzbaren und testbaren API**, die folgenden Mehrwert bietet:

- **Fokussierter MVP-Durchstich („PDF rein → JSON raus“):** Ein klarer, synchroner REST-Endpunkt für textbasierte PDFs mit sofort nutzbarem Rechnungs-Profil (`invoice`) sowie dynamischer JSON-Schema-Unterstützung.
- **Zweistufige Hybrid-Extraktion (Local-First + Cloud-AI Fallback):** Standardisierte Dokumente werden direkt durch die lokale semantische Extraktions-Engine in < 50 ms und zu 0 € API-Kosten aufgelöst (`"extraction_source": "local"`), während komplexe oder unkonventionelle Dokumente nahtlos durch den Gemini-Fallback abgedeckt werden (`"extraction_source": "cloud_ai"`).
- **Strikte Schema- & Typgarantie:** Jede erfolgreiche API-Antwort (`HTTP 200`) ist garantiert valides JSON und entspricht dem angeforderten Schema – ohne Markdown-Reste oder Halluzinationen bei Datentypen.
- **Kostenschutz durch lokale Vorprüfung:** Korrupte Dateien, falsche Dateiformate oder leere Dokumente werden lokal abgefangen, **bevor** externe Ressourcen beansprucht werden.
- **Datenschutz (Zero Data Retention):** Alle Dokumente werden ausschließlich flüchtig im Arbeitsspeicher (In-Memory) verarbeitet und niemals auf der Festplatte persistiert; bei lokaler Extraktion verlassen 0 Bytes den Server.
- **Ressourcenschonende Umsetzung in Rust:** Durch die Implementierung mit `axum`, `tokio`, `serde` und `regex` erreicht der Service minimale Latenz und einen äußerst geringen Speicherbedarf.

---

## 4. Systemüberblick & Architektur

```mermaid
flowchart TD
    Developer["Client / Entwickler<br>(curl, Frontend, Service)"]

    subgraph DocuPulse["DocuPulse API Server (Rust / Axum)"]
        Router["HTTP Endpoint<br>POST /api/v1/extract"]
        Safety["Vorprüfung im RAM<br>Max. 10 MB & %PDF-"]
        TextExtract["PDF-Text-Parser<br>(Textlayer & Seitenzahl)"]
        LocalSem["Stufe 1: Lokale Extraktion<br>(Key-Value, Normalisierung, Tabellen)"]
        SchemaVal["JSON- & Schema-Validierung<br>(Serde / JSON-Schema)"]
    end

    subgraph ExternalAI["Stufe 2: KI-Fallback"]
        Gemini["Google Gemini API<br>(Interactions API / gemini-3.5-flash-lite)"]
    end

    Developer -->|"Multipart POST: PDF + profile/schema"| Router
    Router --> Safety
    Safety -->|"Ungültig / zu groß"| Error400["HTTP 400 / 413 Error"]
    Safety -->|"Valides PDF"| TextExtract
    TextExtract -->|"Kein Textlayer"| Error422["HTTP 422 Error<br>(Scan im MVP abgewiesen)"]
    TextExtract -->|"Extrahierter Text"| LocalSem
    LocalSem -->|"Vollständig & plausibel"| SchemaVal
    LocalSem -->|"Unvollständig / Custom Schema"| Gemini
    Gemini -->|"Roh-JSON"| SchemaVal
    SchemaVal -->|"Valides JSON (HTTP 200)"| Developer
    SchemaVal -.->|"Schema-Fehler (HTTP 422)"| Developer
    Error400 -.-> Developer
    Error422 -.-> Developer
```

---

## 5. Setup, Konfiguration & Quickstart (Phase 3 MVP)

### 5.1 Voraussetzungen
- **Lokal (empfohlen für Entwicklung & Tests):** Rust-Toolchain (`rustc` / `cargo`, Rust Edition 2024 – getestet mit `1.99.1`).
- **Optional (Container-Betrieb):** Docker.
- **Optional (Cloud-AI-Fallback):** Ein kostenloser API-Key aus Google AI Studio (`GEMINI_API_KEY`). **Die lokale Extraktion (`extraction_source: "local"`) sowie alle automatisierten Offline-Tests funktionieren vollständig ohne API-Key.**

### 5.2 Konfiguration (`.env`)
Vorlage kopieren und bei Bedarf anpassen:

```bash
cp .env.example .env
```

> Unter Windows PowerShell: `Copy-Item .env.example .env`

| Variable | Standardwert | Beschreibung |
| :--- | :--- | :--- |
| `HOST` | `0.0.0.0` | Bind-Adresse des HTTP-Servers |
| `PORT` | `8000` | HTTP-Port (`8080` im `Dockerfile`) |
| `LOG_LEVEL` | `info` | Log-Level für strukturierte JSON-Logs (`RUST_LOG` überschreibt dies bei Bedarf) |
| `MAX_CONCURRENT_REQUESTS` | `16` | Gleichzeitige `/api/v1/extract`-Requests (`ConcurrencyLimitLayer`, `>= 1`) |
| `GEMINI_API_KEY` | *(leer)* | Optionaler Google Gemini API-Key für Stufe-2-Fallback (`503`, falls leer & Fallback nötig) |
| `GEMINI_MODEL` | `gemini-3.5-flash-lite` | Verwendetes Gemini-Modell für den Fallback über die Interactions API |
| `GEMINI_API_BASE_URL` | `https://generativelanguage.googleapis.com` | Basis-URL der Gemini API |
| `GEMINI_TIMEOUT_SECS` | `15` | Timeout für Stufe-2-Fallback-Aufrufe in Sekunden (`>= 1`) |

### 5.3 Lokal starten & testen

```bash
# 1. Server lokal im Release-Modus starten (empfohlen für < 50 ms Latenz)
cargo run --release --bin docupulse

# Alternativ im Debug-Modus:
cargo run --bin docupulse

# 2. Alle Offline-Unit- und Integrationstests ausführen
cargo test

# 3. Beispiel-PDFs bei Bedarf neu generieren (liegen bereits unter examples/ vor)
cargo run --example generate_samples
```

### 5.4 Mit Docker starten (Multi-Stage-Container)

```bash
docker build -t docupulse:local .
docker run --rm -p 8080:8080 -e GEMINI_API_KEY="" docupulse:local
```

Im Container lauscht DocuPulse standardmäßig auf Port `8080`.

### 5.5 API-Demo mit den mitgelieferten Beispiel-PDFs

> **Hinweis für Windows PowerShell:** `curl` ist in PowerShell ein Alias für `Invoke-WebRequest`. Verwende unter PowerShell explizit `curl.exe` und beachte, dass PowerShell verschachtelte JSON-Anführungszeichen beim Weiterreichen an native Programme entfernen kann (für JSON-Schemas empfiehlt sich unter PowerShell `schema=<schema.json` ohne UTF-8-BOM oder die Übergabe via WSL/Git Bash).

#### 1. Health-Check (`GET /health`)
```bash
curl.exe -s http://localhost:8000/health
```

#### 2. Synchroner PDF-Upload mit Standardprofil (`profile=invoice`, lokal gelöst)
```bash
curl.exe -X POST "http://localhost:8000/api/v1/extract" \
  -F "file=@examples/rechnung.pdf" \
  -F "profile=invoice"
```

**Reproduzierte JSON-Antwort (`HTTP 200 OK`):**
```json
{
  "status": "success",
  "extraction_source": "local",
  "document": {
    "filename": "rechnung.pdf",
    "pages": 1
  },
  "data": {
    "currency": "EUR",
    "date": "2026-10-14",
    "invoice_number": "RE-2026-9812",
    "line_items": [
      {
        "description": "Server Hosting Q4",
        "quantity": 1.0,
        "total": 1000.0,
        "unit_price": 1000.0
      }
    ],
    "tax_amount": 190.0,
    "total_amount": 1190.0,
    "vendor": "Acme Cloud Services GmbH"
  },
  "processing_time_ms": 18
}
```

#### 3. Generische Extraktion mit benutzerdefiniertem JSON-Schema (`schema`)
```bash
curl -X POST "http://localhost:8000/api/v1/extract" \
  -F "file=@examples/zertifikat.pdf" \
  -F 'schema={"type":"object","properties":{"recipient":{"type":"string"},"course_name":{"type":"string"},"grade":{"type":"number"}},"required":["recipient","course_name"]}'
```

#### 4. Fehlerdiagnose bei Scan-PDF ohne Textlayer (`HTTP 422`)
```bash
curl.exe -X POST "http://localhost:8000/api/v1/extract" \
  -F "file=@examples/scan_leer.pdf" \
  -F "profile=invoice"
```

### 5.6 Fehlercodes im Überblick

| HTTP | `error_code` | Bedeutung |
| :--- | :--- | :--- |
| `400` | `INVALID_PARAMETERS` / `UNSUPPORTED_PROFILE` / `INVALID_SCHEMA` / `INVALID_PDF` / `ENCRYPTED_PDF` | Fehlerhafte Request-Parameter, ungültiges Schema oder defektes/verschlüsseltes PDF |
| `413` | `FILE_TOO_LARGE` | PDF-Upload überschreitet das 10-MB-Limit |
| `422` | `PAGE_LIMIT_EXCEEDED` / `EMPTY_TEXT_LAYER` / `SCHEMA_VALIDATION_FAILED` | > 5 Seiten, Scan ohne Textlayer (< 20 druckbare Zeichen) oder Schema-Verletzung |
| `502` | `UPSTREAM_AI_ERROR` | Fehlerhafte Antwort oder HTTP-Fehler von der Gemini API |
| `503` | `LLM_FALLBACK_UNAVAILABLE` | Lokale Extraktion unvollständig und `GEMINI_API_KEY` nicht gesetzt |
| `504` | `UPSTREAM_AI_TIMEOUT` | Gemini-Fallback überschreitet `GEMINI_TIMEOUT_SECS` (Standard: 15 s) |

---

## 6. Projektstruktur & Deliverables (Phase 1 bis Phase 3)

```text
PAISE-Projekt/
│
├── Cargo.toml / Cargo.lock        # Rust-Projektdefinition & gepinnte Abhängigkeiten
├── Dockerfile / .dockerignore     # Multi-Stage-Build (rust:1-slim-bookworm -> distroless)
├── .env.example                   # Dokumentierte Umgebungsvariablen (ohne Secrets)
├── README.md                      # Projektüberblick, Setup-, Konfigurations- & Startanleitung
│
├── src/
│   ├── main.rs                    # Bootstrap, .env, JSON-Tracing & Graceful Shutdown
│   ├── lib.rs                     # App-Wiring (Production- & Test-Builder)
│   ├── config.rs                  # Env-Konfiguration mit Secret-Redaction
│   ├── error.rs                   # Zentraler AppError & 12 ErrorCodes
│   ├── api/                       # HTTP-Adapter (GET /health, POST /api/v1/extract)
│   ├── domain/                    # Invoice, LineItem, Request/Response-DTOs
│   ├── pdf/                       # PdfParser-Trait & PureRustPdfParser (lopdf + pdf-extract)
│   ├── extractor/
│   │   ├── local/                 # Stufe 1: Normalizer, Invoice-Heuristik, Custom-Schema-KV
│   │   └── llm/                   # Stufe 2: LlmClient-Trait & GeminiClient (Interactions API)
│   ├── pipeline/                  # Hybrid-Orchestrator (spawn_blocking & Short-Circuit)
│   └── validation/                # Duale Validierung (Serde + Offline-JSON-Schema)
│
├── examples/                      # Generator + Demo-PDFs (rechnung.pdf, zertifikat.pdf, scan_leer.pdf)
├── tests/                         # Offline-Unit-, Parser-, API- und Hybrid-Integrationstests
│
└── docs/
    ├── requirements.md            # Phase 1: Anforderungen, 11 User Stories, MoSCoW
    ├── mvp.md                     # Phase 1: MVP-Scope, Hybrid-Flow & Kostenbetrachtung
    ├── architecture.md            # Phase 2: C4-Diagramme, Variantenvergleich, Datenmodell & API
    ├── hosting.md                 # Phase 2: Hosting-Vergleich & Container-Konzept
    ├── implementation.md          # Phase 3: Implementierungsüberblick, Entscheidungen & Abweichungen
    ├── adr/                       # Phase 2: ADR-001 bis ADR-003
    └── ai-usage.md                # Phase 1–3: Dokumentation des KI-Einsatzes & Reflexion
```

### Phase 1: Produktspezifikation & Anforderungsanalyse
- 📄 **[docs/requirements.md](docs/requirements.md):** Vollständige Anforderungsspezifikation, Personas, 11 User Stories mit überprüfbaren Given-When-Then-Akzeptanzkriterien, funktionale/nichtfunktionale Anforderungen und Widerspruchsprüfung.
- 🎯 **[docs/mvp.md](docs/mvp.md):** Klare Abgrenzung des MVP-Scopes (In-Scope vs. Out-of-Scope), Local-First-Hybrid-Pipeline, Kosten- und Abhängigkeitsanalyse für den externen Gemini-Fallback sowie Definition of Done.

### Phase 2: Softwarearchitektur & Technisches Design
- 🏗️ **[docs/architecture.md](docs/architecture.md):** Architekturüberblick, Variantenvergleich (Modularer Monolith vs. Microservices vs. FaaS), begründete Technologieauswahl, C4-Diagramme (Level 1–3), In-Memory-Datenmodell, REST-API- & Fehlerdesign sowie Risikoanalyse.
- ☁️ **[docs/hosting.md](docs/hosting.md):** Hosting-Vergleich (Google Cloud Run, Render, Railway, Fly.io, Hetzner), Gesamtkostenrechnung und Multi-Stage-Docker-Deployment-Konzept.
- 📑 **[docs/adr/](docs/adr/README.md):** Architecture Decision Records zu Architekturstil (`ADR-001`), Local-First Hybrid-Extraktion (`ADR-002`) und In-Memory-Verarbeitung / Pure-Rust PDF-Parsing / Dualer Validierung (`ADR-003`).

### Phase 3: Implementierung (MVP)
- ⚙️ **[docs/implementation.md](docs/implementation.md):** Überblick über die umgesetzten Module, technischen Entscheidungen, Sicherheitsmaßnahmen sowie dokumentierte Abweichungen gegenüber Phase 2.

### Phasenübergreifende KI-Dokumentation
- 🤖 **[docs/ai-usage.md](docs/ai-usage.md):** Nachvollziehbare Dokumentation des KI-Einsatzes (inkl. Prompts, Korrekturen, Bugfixing und Refactoring) über Phase 1, Phase 2 und Phase 3 hinweg.
