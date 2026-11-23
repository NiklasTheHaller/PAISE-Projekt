# 🦀 DocuPulse – Document Processing API
> **Leichtgewichtige, typsichere REST-API für Software-Entwickler: PDF-Dokumente einlesen, semantisch analysieren und als strikt validiertes JSON ausgeben.**

[![Rust](https://img.shields.io/badge/Rust-1.75+-DEA584.svg?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Axum](https://img.shields.io/badge/Axum-0.7+-black.svg)](https://github.com/tokio-rs/axum)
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
        Gemini["Google Gemini API<br>(Gemini Flash, JSON-Modus)"]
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

## 5. Quickstart & Entwickler-Vorschau (Zielbild)

### 1. Synchroner PDF-Upload mit Standardprofil (`invoice`)
```bash
curl -X POST "http://localhost:8000/api/v1/extract" \
  -F "file=@rechnung.pdf" \
  -F "profile=invoice"
```

**Erwartete JSON-Antwort (`HTTP 200 OK`):**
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
    "total_amount": 1190.00,
    "tax_amount": 190.00,
    "line_items": [
      {
        "description": "Server Hosting Q4",
        "quantity": 1,
        "unit_price": 1000.00,
        "total": 1000.00
      }
    ]
  },
  "processing_time_ms": 18
}
```

### 2. Generische Extraktion mit benutzerdefiniertem JSON-Schema (`schema`)
```bash
curl -X POST "http://localhost:8000/api/v1/extract" \
  -F "file=@zertifikat.pdf" \
  -F 'schema={
        "type": "object",
        "properties": {
          "recipient": {"type": "string"},
          "course_name": {"type": "string"},
          "grade": {"type": "number"}
        },
        "required": ["recipient", "course_name"]
      }'
```

---

## 6. Projektstruktur & Deliverables (Phase 1 & Phase 2)

Alle Dokumente aus **Phase 1 (Produktspezifikation)** und **Phase 2 (Softwarearchitektur)** sind im Repository verlinkt:

```text
PAISE-Projekt/
│
├── README.md               # Projektüberblick: Idee, Problem, Zielgruppe & Projektziel
│
├── docs/
│   ├── requirements.md     # Phase 1: Detaillierte Anforderungen (11 User Stories, FA, NFA, MoSCoW)
│   ├── mvp.md              # Phase 1: MVP-Scope, Hybrid-Flow, API-Kosten & Abhängigkeiten
│   ├── architecture.md     # Phase 2: C4-Diagramme, Variantenvergleich, Tech-Stack, Datenmodell & API-Design
│   ├── hosting.md          # Phase 2: Hosting-Vergleich (Cloud Run, Render, Railway, Fly.io, Hetzner) & Kosten
│   ├── adr/                # Phase 2: Architecture Decision Records (ADR-001 bis ADR-003)
│   │   ├── README.md
│   │   ├── ADR-001-modular-monolith-rust-axum.md
│   │   ├── ADR-002-local-first-hybrid-extraction-and-gemini-fallback.md
│   │   └── ADR-003-stateless-in-memory-zero-retention-and-dual-validation.md
│   └── ai-usage.md         # Phase 1 & 2: Dokumentation des KI-Einsatzes, Korrekturen & kritische Reflexion
│
└── [Ab Phase 3: Cargo.toml, src/, tests/]
```

### Phase 1: Produktspezifikation & Anforderungsanalyse
- 📄 **[docs/requirements.md](docs/requirements.md):** Vollständige Anforderungsspezifikation, Personas, 11 User Stories mit überprüfbaren Given-When-Then-Akzeptanzkriterien, funktionale/nichtfunktionale Anforderungen und Widerspruchsprüfung.
- 🎯 **[docs/mvp.md](docs/mvp.md):** Klare Abgrenzung des MVP-Scopes (In-Scope vs. Out-of-Scope), Local-First-Hybrid-Pipeline, Kosten- und Abhängigkeitsanalyse für den externen Gemini-Fallback sowie Definition of Done.

### Phase 2: Softwarearchitektur & Technisches Design
- 🏗️ **[docs/architecture.md](docs/architecture.md):** Architekturüberblick, Variantenvergleich (Modularer Monolith vs. Microservices vs. FaaS), begründete Technologieauswahl, C4-Diagramme (Level 1–3), In-Memory-Datenmodell, REST-API- & Fehlerdesign sowie Risikoanalyse.
- ☁️ **[docs/hosting.md](docs/hosting.md):** Hosting-Vergleich (Google Cloud Run, Render, Railway, Fly.io, Hetzner), Gesamtkostenrechnung und Multi-Stage-Docker-Deployment-Konzept.
- 📑 **[docs/adr/](docs/adr/README.md):** Architecture Decision Records zu Architekturstil (`ADR-001`), Local-First Hybrid-Extraktion (`ADR-002`) und In-Memory-Verarbeitung / Pure-Rust PDF-Parsing / Dualer Validierung (`ADR-003`).

### Phasenübergreifende KI-Dokumentation
- 🤖 **[docs/ai-usage.md](docs/ai-usage.md):** Nachvollziehbare Dokumentation des KI-Einsatzes (inkl. Gemini 4 Neon und kritischer Überprüfung von KI-Vorschlägen) über Phase 1 und Phase 2 hinweg.
