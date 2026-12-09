# 🤖 Dokumentation des KI-Einsatzes & Kritische Reflexion

**Projekt:** DocuPulse – Leichtgewichtige Document Processing API (PDF-zu-JSON)  
**Dokumentierte Phasen:** Phase 1 (Produktspezifikation) & Phase 2 (Softwarearchitektur)  

---

# Phase 1: Produktspezifikation & Anforderungsanalyse

**Eingesetzte KI-Anwendungen (Phase 1):**  
1. Exploration, Domänen-Schärfung & Generierung von User Stories / Akzeptanzkriterien  
2. Strukturierung funktionaler/nichtfunktionaler Anforderungen & MVP-Abgrenzung  
3. Qualitäts-Audit: Prüfung auf Widersprüche, Lücken und typische Requirements-Engineering-Fehler  

---

## 1. Übersicht & Methodik des KI-Einsatzes

Ausgangspunkt unseres Projekts war das bewusst offen formulierte Thema:
> *„Document Processing API: Dokumente hochladen, analysieren und strukturierte Daten extrahieren (ist mit Absicht nicht genau definiert).“*

Wir haben KI nicht als „blinden Textgenerator“ verwendet, sondern in einem **iterativen Mensch-KI-Prozess** (Prompt → KI-Entwurf → Kritische Prüfung durch das Team → Gezielte Korrektur). Dabei kam die KI in **drei unterschiedlichen Anwendungsbereichen** des Requirements Engineerings zum Einsatz:
1. **Anforderungs-Elicitation & User-Story-Generierung:** Ableitung konkreter Developer-Personas und testbarer User Stories (im Given-When-Then-Format) aus unserer groben Projektidee.
2. **Scoping & Priorisierung (MoSCoW):** Eingrenzung eines im Semester realistisch umsetzbaren MVPs („PDF rein → JSON raus“).
3. **Validierung & Widerspruchsprüfung:** Systematischer Abgleich gegen die Bewertungskriterien und „Typischen Fehler“ der Aufgabenstellung.

---

## 2. Ausgewählte Prompts, KI-Ergebnisse & Kritische Bewertung

### 💬 Schritt 1: Initiale Strukturierung der offenen Projektidee

#### Verwendeter Prompt (Auszug):
```text
Wir machen ein Projekt, in dem wir KI verwenden sollen.
Unser Thema -> Document Processing API: Dokumente hochladen, analysieren und strukturierte Daten extrahieren (ist mit Absicht nicht genau definiert).
Ziel: Aus einer groben Idee eine strukturierte und umsetzbare Produktspezifikation entwickeln.
```

#### Ergebnis der KI:
- Die KI erkannte, dass die Aufgabenstellung bewusst unterbestimmt war, und stellte gezielte Rückfragen zu Fachdomäne und Verarbeitungsmodus.
- Nach unserer Auswahl (*Flexible Developer API mit Standardprofil `invoice` + Custom JSON-Schema*) generierte die KI einen ersten kompletten Spezifikationsentwurf mit 11 User Stories, einer Python/FastAPI-Architektur, OCR-Pipelines und asynchroner Queue.

#### 🔍 Kritische Bewertung & Korrektur durch das Team:
- **Was gut war:** Die Strukturierung der Domäne (Kombination aus sofort nutzbarem `invoice`-Profil und flexiblem `schema`-Parameter) sowie die Gherkin-Akzeptanzkriterien (`Given/When/Then`) sparten enorm viel Zeit.
- **Was wir korrigieren mussten:** Der erste KI-Entwurf war für ein Semesterprojekt zu breit angelegt (unterstützte gleichzeitig Bilder, Scans, Webhooks und Datenbank-Konzepte) und legte ungefragt Python/FastAPI fest. Wir haben daraufhin aktiv gegengesteuert.

---

### 💬 Schritt 2: Fokussierung des MVPs & Technologische Ausrichtung auf Rust

#### Verwendeter Prompt (Wortlaut):
```text
Wir wollen zuerst einen MVP erstellen und definieren. Dafür wollen wir uns mal nur auf PDFs lesen können und als JSON ausgeben. Dafür wollen wir Rust verwenden.
- Zielgruppe: Wir denken Developer sind unsere Zielgruppe
- AI zur Anforderungsanalyse einsetzen: Bitte unterstütze uns hierbei
- Mindestens 8–10 User Stories erstellen
- Funktionale und nichtfunktionale Anforderungen definieren & priorisieren (Must/Should/Could)
- MVP-Scope festlegen: PDF lesen, JSON ausgeben
- Anforderungen auf Widersprüche und Unklarheiten prüfen
```

#### Ergebnis der KI:
- Komplette Überarbeitung der User Stories auf die Zielgruppe **Software-Entwickler** (Backend-, Frontend-, DevOps-Personas).
- Reduktion des Eingabeformats auf reine PDF-Dateien (`application/pdf`) und strikte JSON-Ausgabe.
- Identifikation wichtiger technischer Konflikte (z. B. *Statische Typisierung vs. dynamisches JSON-Schema zur Laufzeit* sowie *Synchrone PDF-Parser vs. asynchrone Server-Laufzeit*).

#### 🔍 Kritische Bewertung & Korrektur durch das Team:
- **Identifiziertes Problem 1 (Vermischung von Tech-Stack und Anforderungen):** Die KI war nach unserem Hinweis auf Rust „übereifrig“ und schrieb spezifische Rust-Bibliotheken (`axum`, `tokio`, `lopdf`) direkt in die fachlichen Anforderungen und definierte sogar `NFA-01: Tech-Stack = Rust`. Laut Aufgabenstellung (*„5. Typische Fehler vermeiden: Technologiewahl, bevor die Anforderungen verstanden wurden“*) ist genau das ein klassischer Fehler.
- **Identifiziertes Problem 2 (Zu viele Must-Haves):** Die KI stufte im zweiten Entwurf **8 von 10 User Stories** und fast alle funktionalen Anforderungen als `Must-Have` ein – inklusive eines komplexen Vision-/OCR-Fallbacks für gescannte PDFs.

---

### 💬 Schritt 3: KI-gestütztes Qualitäts-Audit & Widerspruchsprüfung gegen die Aufgabenstellung

#### Verwendeter Prompt:
```text
take a look at the instructions as well as what has already been done, is there something we are missing and needs to be done? is there something that can be improved before handing it in?
[+ Vollständige Aufgabenstellung & Bewertungskriterien]
```

#### Ergebnis der KI (Audit-Befunde):
Die KI führte einen systematischen Soll-Ist-Abgleich mit der Aufgabenstellung durch und deckte folgende Lücken und Schwachstellen auf:
1. **Fehlendes Deliverable `docs/mvp.md`:** Im ersten Prompt fehlte `docs/mvp.md` in der Aufzählung, weshalb der MVP-Scope nur als Unterkapitel in `docs/requirements.md` stand.
2. **Fehlende Kosten- & Abhängigkeitsanalyse:** Die Rahmenbedingung *„Externe APIs und Services sind erlaubt. Abhängigkeiten und Kosten müssen berücksichtigt werden“* war noch nicht explizit dokumentiert.
3. **Kritik an der eigenen Vorarbeit (Must-Have-Inflation & Tech-Bias):** Die KI erkannte beim Abgleich mit Abschnitt 5 (*„Typische Fehler vermeiden“*), dass zu viele Stories als `Must-Have` markiert waren und Rust-Crates von den eigentlichen Anforderungen getrennt werden müssen.

#### 🔍 Unsere Entscheidung & finale Korrektur:
Auf Rückfrage der KI sowie durch unsere eigene Architektur-Reflexion haben wir folgende verbindliche Entscheidungen getroffen und in allen Dokumenten umgesetzt:
- **Local-First Hybrid-Architektur statt reinem KI-Wrapper (`US-03`, `FA-04`, `FA-05`):** Uns fiel bei der Durchsicht auf, dass der ursprüngliche KI-Entwurf die gesamte semantische Informationsextraktion pauschal an eine externe Cloud-KI delegierte. Wir haben daher aktiv gegengesteuert und eine **eigene lokale semantische Informationsextraktion** (kontextuelle Schlüssel-Wert-Nachbarschaftsanalyse, Datums-/Währungs-/Betragsnormalisierung und Tabellen-/Positionsheuristik in Rust) in den verbindlichen MVP-Scope aufgenommen. Nur wenn das Ziel-Schema lokal nicht vollständig aufgelöst werden kann, greift die externe KI als Fallback (`extraction_source: "local"` vs. `"cloud_ai"`).
- **MVP-Abgrenzung (`docs/mvp.md`):** Wir behalten sowohl das Standardprofil (`profile=invoice`) als auch das benutzerdefinierte JSON-Schema (`schema`) sowie die zweistufige Hybrid-Extraktion im MVP (`Must-Have`), beschränken das MVP aber strikt auf **textbasierte PDFs**. Reine Bild-Scans ohne Textlayer werden im MVP lokal erkannt und sofort mit `HTTP 422 (EMPTY_TEXT_LAYER)` abgewiesen; der multimodale Vision-Fallback wandert als `Should-Have` (`US-08`) in die nächste Ausbaustufe.
- **Saubere MoSCoW-Verteilung:** Fokussierung auf **7 Must-Have User Stories** (`US-01` bis `US-07`), ergänzt durch **3 Should-Have** (`US-08` bis `US-10`) und **1 Could-Have** (`US-11`).
- **Externe API & Kostenschutz:** Durch den **Local-First Short-Circuit** verursachen strukturierte Standarddokumente 0 € API-Kosten und < 50 ms Latenz; für den Fallback-Pfad wird die **Google Gemini API (`gemini-2.5-flash`)** im kostenlosen Free-Tier genutzt, abgesichert durch lokale Pre-Checks, 10-MB-/5-Seiten-Limit und Offline-/Mock-Tests.
- **Trennung von Anforderung und Technologie:** In `docs/requirements.md` sind Anforderungen messbar und verhaltensbasiert formuliert (z. B. `< 50 ms` lokale Pipeline-Latenz, `< 50 MB` RAM im Leerlauf, `100 %` JSON-Konformität), während die Wahl von **Rust** in Kapitel 6 logisch aus diesen Qualitätsanforderungen abgeleitet wird.

---

## 3. Zusammenfassung: Wo wir KI-Vorschläge korrigiert haben

| Bereich | Ursprünglicher KI-Vorschlag | Menschliche Prüfung & Korrektur | Warum war die Korrektur wichtig? |
| :--- | :--- | :--- | :--- |
| **Extraktions-Architektur** | Reine Weitergabe des gesamten PDF-Textes an eine externe Cloud-KI für jedes Dokument. | **Zweistufige Local-First Hybrid-Pipeline (`US-03`, `FA-04`, `FA-05`)** eingeführt: Eigene lokale semantische Extraktion im RAM zuerst, externer KI-Call nur als Fallback. | Verhindert, dass das Projekt nur ein dünner API-Wrapper ist; senkt Latenz auf < 50 ms und API-Kosten auf 0 € für Standarddokumente. |
| **Must-Have-Priorisierung** | Fast alle Features inkl. Vision-Fallback für Scans und DevOps-RAM-Story als `Must-Have`. | Fokussiert auf **7 echte Must-Have-Stories** für den synchronen Hybrid-Durchstich; Vision-Fallback auf `Should-Have` (`US-08`) verschoben; RAM-Metrik rein als `NFA-02` geführt. | Vermeidet den Fehler *„Zu viele Must-have-Anforderungen“* und hält das MVP im Semester sicher machbar. |
| **Technologiewahl vs. Anforderungen** | Spezifische Rust-Crates (`lopdf`, `axum`) standen direkt in den User Stories; `Rust` war als `NFA-01` definiert. | Anforderungen fachlich & messbar formuliert; Rust als abgeleitete Architekturentscheidung in eigenem Abschnitt begründet. | Vermeidet den Fehler *„Technologiewahl, bevor die Anforderungen verstanden wurden“*. |
| **Widerspruch bei Request-Parametern** | `profile=invoice` und `schema={...}` standen unverbunden nebeneinander. | Explizite **XOR-Regel** ergänzt: Ein Request muss genau einen der beiden Parameter enthalten, sonst `HTTP 400`. | Schließt eine echte Spezifikationslücke für die spätere Implementierung und Tests. |
| **Externe API-Kosten & Fehlerpfade** | KI-API wurde als „Blackbox“ angenommen, die immer gerufen wird und immer antwortet. | Local-First Short-Circuit + lokalen Pre-Check (Magic-Bytes, Schema-Check, Textlayer-Check) vor den Fallback geschaltet + 15s Timeout & Kostenanalyse in `docs/mvp.md` ergänzt. | Verhindert unnötigen Token-Verbrauch und ermöglicht 100 % Offline-Verarbeitung für Standarddokumente. |

---

## 4. Kritische Reflexion des Projektteams (Phase 1)

### 4.1 Was hat durch den KI-Einsatz besonders gut funktioniert?
- **Große Zeitersparnis bei Strukturierung & Gherkin-Kriterien:** Aus einer sehr offenen Aufgabenstellung (*„Dokumente hochladen, analysieren und strukturierte Daten extrahieren“*) konnten wir im Dialog schnell ein präzises Produktkonzept entwickeln. Besonders beim Ausformulieren konsistenter, überprüfbarer **Given-When-Then-Akzeptanzkriterien** und konkreter HTTP-Fehlerfälle (`400`, `413`, `422`, `502`, `504`) hat die KI die Dokumentationsarbeit erheblich beschleunigt.
- **Aufdecken technischer Randfälle (Edge Cases):** Bei der Widerspruchsprüfung half die KI sehr effektiv dabei, frühzeitig auf Probleme hinzuweisen, die sonst erst beim Programmieren in Phase 2 aufgefallen wären – insbesondere die Frage, wie man statische Typisierung (für `profile=invoice`) mit dynamischer Laufzeit-Validierung (für `schema`) kombiniert und was bei PDFs ohne Textlayer passiert.

### 4.2 Wo lagen die Grenzen und Risiken der KI?
- **Tendenz zu Feature-Creep & Must-Have-Inflation:** Ohne klare menschliche Eingrenzung neigt die KI dazu, ein „perfektes Enterprise-Produkt“ zu spezifizieren und fast jede gute Idee als `Must-Have` einzustufen. Hätten wir den ersten Entwurf ungeprüft übernommen, wäre der Scope für ein einzelnes Semester zu groß geworden.
- **Vermischung von „Was“ (Anforderung) und „Wie“ (Implementierung):** Sobald wir erwähnten, dass wir das Projekt in Rust umsetzen möchten, formulierte die KI selbst fachliche Anforderungen plötzlich als Bibliotheks-Vorgaben. Erst durch unser gezieltes Review gegen die Aufgabenstellung haben wir Anforderung und Technologieentscheidung wieder sauber getrennt.

### 4.3 Fazit & Ausblick auf Phase 2
Die Verantwortung für den Scope und die Qualitätsmaßstäbe lag zu jedem Zeitpunkt beim Team: Die KI lieferte schnelle Entwürfe und strukturierte Analysen, während wir die strategischen Leitplanken (Fokus auf Entwickler, Beschränkung auf PDF-zu-JSON, eigene lokale semantische Informationsextraktion mit Hybrid-KI-Fallback, realistisches MVP mit 7 Must-Haves) gesetzt und geschärft haben.  
Für die nächste Projektphase bildet diese Spezifikation ein klares Fundament, auf dem Architektur, Datenmodell, Schnittstellen sowie später Rust-Boilerplate und automatisierte Integrationstests aufbauen können.

---

# Phase 2: Softwarearchitektur & Technisches Design

**Eingesetzte KI-Modelle & Rollen (Phase 2):**
- **Gemini 4 Neon (Planungs- & Architektur-Modell):** Analyse der Phase-1-Dokumente, Web-Recherche zu aktuellen Hosting-Tarifen (Stand 2026) und Rust-PDF-Bibliotheken, Ausarbeitung von drei Architekturvarianten, C4-Diagrammen, In-Memory-Datenmodell, REST-API-Spezifikation, Risikomatrix und drei Architecture Decision Records (ADRs) sowie kritische Selbstprüfung typischer Architekturfehler.
- **Execution-Agent (Ausführungsmodell):** Strukturierte Ausarbeitung und Verschriftlichung aller Phase-2-Deliverables (`docs/architecture.md`, `docs/hosting.md`, `docs/adr/README.md`, `ADR-001` bis `ADR-003`), Aktualisierung von `docs/ai-usage.md` und `README.md` sowie automatisierte Datei- und Link-Verifikation.
- **Subagents:** In Phase 2 wurden **keine separaten Subagents** eingesetzt. Da das Repository in dieser Phase noch aus einer überschaubaren Menge eng gekoppelter Spezifikationsdokumente besteht, hätte ein Aufsplitten auf mehrere Subagent-Kontexte das Risiko von Inkonsistenzen zwischen C4-Diagrammen, Datenmodell, API-Design und ADRs erhöht. Stattdessen wurden Recherche, Planung und Ausarbeitung zentral koordiniert.

---

## 5. Übersicht & Methodik des KI-Einsatzes in Phase 2

In Phase 2 wurde die KI gezielt entlang der drei zentralen architektonischen Aufgabenfelder eingesetzt:
1. **Entwicklung & Vergleich alternativer Architekturvarianten:** Systematische Gegenüberstellung von *Zustandslosem Modularem Monolith*, *Microservice-Architektur mit Queue* und *Serverless Functions (FaaS)* gegen die harten NFAs aus Phase 1 (`NFA-01` bis `NFA-07`).
2. **Technologie-, PDF-Crate- und Hosting-Evaluation (inkl. Live-Recherche):** Validierung konkreter Rust-Crates (`lopdf`, `pdf-extract`, `pdfium-render`, `pdf_oxide`) sowie aktueller 2026-Cloud-Tarife (Google Cloud Run, Render, Railway, Fly.io, Hetzner Cloud).
3. **Schwachstellen-, Risikoanalyse & kritisches Review:** Gezielte Suche nach typischen Architekturfehlern (Overengineering, False Positives der Heuristik, Memory-Spikes, Prompt Injection, unberücksichtigte API-Fehlerpfade).

---

## 6. Kritische Hinterfragung & Korrektur von AI-Vorschlägen (Phase 2)

Nicht jede naheliegende oder in Phase 1 vorweggenommene KI-Annahme hielt einer genauen technischen Überprüfung stand. Folgende Vorschläge wurden kritisch hinterfragt und gezielt korrigiert:

| Bereich | Ursprünglicher AI-/Vorentwurf | Kritische Prüfung & Erkenntnis | Finale Architekturentscheidung |
| :--- | :--- | :--- | :--- |
| **1. PDF-Textextraktion (`lopdf` allein)** | In Phase 1 war `lopdf` als naheliegendes Rust-Crate für das PDF-Parsing benannt worden. | Eine fachliche Überprüfung zeigte: `lopdf` ist ein Low-Level-Parser für rohe PDF-Objekte (Dictionaries/Streams), bietet aber **keine fertige Textextraktion** inkl. Font-Metriken und CMap-/ToUnicode-Decoding. Ein reiner `lopdf`-Einsatz würde im Semester viel fehleranfälligen Parser-Code erfordern. | Kombination aus **`lopdf`** (Magic-Bytes, Verschlüsselung, Seitenzahl) + **`pdf-extract`** (Textlayer), sauber entkoppelt hinter einem **`PdfParser`-Trait** ([ADR-003](adr/ADR-003-stateless-in-memory-zero-retention-and-dual-validation.md)), um bei exotischen PDFs später problemlos auf `pdf_oxide` oder `pdfium-render` wechseln zu können. |
| **2. Microservices / Sidecar & Redis-Queue** | KI-Standardmuster für Dokumenten-Pipelines schlugen eine Trennung in Rust-API-Gateway + Python-NLP/OCR-Worker + Redis-Queue vor (insbesondere im Hinblick auf `US-10`). | Diese Variante widerspricht direkt *Keep it Simple*, dem Semesterzeitrahmen sowie `NFA-01` (≤ 50 ms), `NFA-02` (≤ 50 MB RAM), `NFA-04` (keine Zwischenspeicherung) und `NFA-06` (< 80 MB Container). | **Zustandsloser Modularer Monolith in Rust** ([ADR-001](adr/ADR-001-modular-monolith-rust-axum.md)) mit `tokio::task::spawn_blocking` für CPU-Arbeit; spätere Async-Jobs (`US-10`) werden zunächst In-Process (`tokio::mpsc`) geplant. |
| **3. Ungeprüfter Local-First Short-Circuit & fehlender API-Key** | Frühe Ablaufentwürfe prüften bei Stufe 1 lediglich, ob ein Pflichtfeld irgendwie nicht-leer befüllt wurde, und gingen davon aus, dass Stufe 2 immer über einen gültigen `GEMINI_API_KEY` verfügt. | **Schwachstelle 1 (False Positives):** Eine Heuristik könnte eine Kundennummer fälschlich als `invoice_number` extrahieren und so den hilfreichen Gemini-Fallback blockieren. **Schwachstelle 2:** Ohne gesetzten API-Key würde ein Fallback-Versuch sonst unkontrolliert in `500` oder `502` laufen. | Einführung eines expliziten **`CompletenessCheck` mit Plausibilitätsregeln** (Datumsformat, ISO-Währung, Summen-Konsistenz) vor dem Short-Circuit sowie Definition des klaren Fehlercodes **`503 LLM_FALLBACK_UNAVAILABLE`** in [docs/architecture.md](architecture.md) & [ADR-002](adr/ADR-002-local-first-hybrid-extraction-and-gemini-fallback.md). |
| **4. Veraltete Hosting-Free-Tier-Annahmen** | Ältere Trainingsdaten empfahlen häufig **Fly.io** pauschal als „kostenlosen Hobby-Free-Tier“ für kleine Container. | Eine Web-Recherche zum Stand 2026 ergab, dass Fly.io den kostenlosen Hobby-Tarif für Neukunden eingestellt hat (Pay-as-you-go ab ca. 2 USD/Monat) und Hetzner die Einstiegspreise auf die CX23-Generation angepasst hat. | Faktenbasierter Vergleich in [docs/hosting.md](hosting.md): **Google Cloud Run** (Always-Free-Tier bis 2 Mio. Requests) als 0-€-Favorit (mit Kreditkarten-Hinweis) und **Render Free** als Alternative ohne Kreditkarte. |

---

## 7. Kritische Reflexion & Ausblick auf Phase 3 (Implementierung)

### 7.1 Was hat in Phase 2 besonders gut funktioniert?
- **Anforderungsgetriebene Traceability:** Durch das explizite Mapping von `US-01`–`US-07` und `NFA-01`–`NFA-07` auf Architekturkomponenten entstanden keine „schwebenden“ Infrastruktur-Komponenten (z. B. wurde bewusst auf jede Datenbank verzichtet).
- **Kombination aus Architektur-Synthese und Live-Faktenprüfung:** Das Hinterfragen älterer Crate- und Preisannahmen durch gezielte Recherche verhinderte, dass falsche Bibliotheksannahmen (`lopdf` als Textextractor) oder veraltete Hosting-Tarife in die Dokumentation wanderten.

### 7.2 Wo lagen Risiken beim KI-Einsatz?
- **Neigung zu „lehrbuchhaften“ Verteilungs-Mustern:** KI-Modelle tendieren bei Begriffen wie *Hybrid-Pipeline* oder *Async-Jobs* reflexartig zu Microservices, Message Brokers oder schweren Python-ML-Stacks. Erst die konsequente Prüfung gegen das < 80-MB-Image-Ziel und die < 50-ms-Latenz lenkte den Entwurf zurück auf einen schlanken modularen Monolithen.
- **Detailkonsistenz zwischen Text, Diagramm und Fehlercodes:** Fehlercodes, Parameterregeln (`profile` XOR `schema`) und Limits (10 MB, 5 Seiten, 20 Zeichen, 15 s Timeout) mussten über `docs/requirements.md`, `docs/mvp.md`, `docs/architecture.md`, `docs/hosting.md` und die ADRs hinweg aktiv abgeglichen werden.

### 7.3 Fazit & Übergang in Phase 3 (Implementierung)
Mit Abschluss von Phase 2 liegen eine umsetzungsreife modulare Struktur (`src/`-Layout), ein typsicheres In-Memory-Datenmodell, vollständige HTTP- und Fehlerverträge, drei begründete ADRs sowie ein konkreter Deployment-Plan vor. In **Phase 3 (Implementierung)** kann auf Basis dieser Spezifikation unmittelbar mit `Cargo.toml`, dem `PdfParser`- und `LlmClient`-Trait, der lokalen semantischen Engine und offline ausführbaren `cargo test`-Integrationstests begonnen werden.


---

# Phase 3: Implementierung (MVP)

**Eingesetzte KI-Anwendungsfälle (Phase 3):**
1. **Modulare Code- & API-Generierung:** Schrittweiser Aufbau von Konfiguration, Domänenmodellen, HTTP-Adapter (`axum`), `PureRustPdfParser`, `GeminiClient` und Hybrid-`Orchestrator` entlang der Phase-2-ADRs.
2. **Iterative Entwicklung einer komplexeren Funktion (`SemanticEngine`):** Zweistufige Ausarbeitung der lokalen semantischen Extraktion in separaten, testgetriebenen Commits (`4bf0778` für Normalizer & Rechnungs-Header, `1e85b14` für Positionstabelle, Netto/Brutto-Plausibilität und Custom-Schema-KV-Matching).
3. **Fehleranalyse & Bugfixing:** Diagnose und Behebung von Compiler-Lifetime-Fehlern (`E0106`), UTF-8-Slicing-Panic-Risiken (`schema_kv.rs`), schwacher Kalenderdatum-Validierung (`validation/mod.rs`) und PowerShell-Quoting-/BOM-Effekten beim `curl.exe`-Test.
4. **Code Review & Refactoring:** Gezieltes Sicherheits- und Qualitäts-Review nach Fertigstellung des Durchstichs (Commit `f242112`).

---

## 8. Methodik & Nachvollziehbarer Git-Prozess

Die Implementierung erfolgte bewusst **nicht** über einen einzigen großen Prompt („All-in-One-Generierung“), sondern in **kleinen, lokal getesteten und jeweils separat versionierten Meilensteinen**:

1. `924835f` – Projektsetup, `.gitignore`, `.env.example`, `AppConfig`, `GET /health` + Smoke-Tests
2. `6a8e92b` – Domänenmodelle, 12 `ErrorCode`s, duale Validierung & `POST /api/v1/extract` (Streaming-10-MB-Limit + XOR)
3. `3019e2b` – `PureRustPdfParser` (`lopdf` + `pdf-extract`) + synthetische PDF-Fixtures
4. `4bf0778` – Iteration 1 der `SemanticEngine`: DE/EN-Normalizer & Rechnungs-Header
5. `1e85b14` – Iteration 2 der `SemanticEngine`: Positionstabelle, Summen-Plausibilität & Custom-Schema-KV
6. `c9445bf` – `GeminiClient` (Interactions API mit `"store": false`) & Hybrid-`Orchestrator` + `wiremock`-Tests
7. `f242112` – Code-Review-, Bugfix- & Refactoring-Pass
8. `4115b6f` – Beispiel-PDFs (`examples/`) & Multi-Stage-`Dockerfile`

Vor jedem Commit wurden `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings` und `cargo test` ausgeführt.

---

## 9. Ausgewählte Prompts, Ergebnisse & Korrekturen von AI-Code

### Beispiel 1: Veraltetes KI-Modell & Schutz vor Server-Retention bei Gemini (Architektur-Review vor Milestone 5)

- **Kontext / Prompt-Ziel:** Implementierung des `GeminiClient` gemäß [docs/architecture.md](architecture.md) (dort ursprünglich mit `gemini-2.5-flash` und `generateContent`).
- **KI-Prüfung & Befund:** Bei der Abfrage der aktuellen Gemini-API-Dokumentation zeigte sich, dass `gemini-2.5-flash` ab 01.12.2026 als *deprecated* markiert ist und Anfragen auf `gemini-3.5-flash-lite` umgeleitet werden. Zudem speichert die moderne Interactions API (`/v1beta/interactions`) Anfragen standardmäßig kurzzeitig (1 Tag im Free-Tier), sofern nicht explizit `"store": false` gesetzt wird — was `NFA-04` (Zero Data Retention) berührt.
- **Finale Implementierung ([src/extractor/llm/gemini.rs](../src/extractor/llm/gemini.rs), `c9445bf`):**
  - Default-Modell auf `gemini-3.5-flash-lite` aktualisiert und über `GEMINI_MODEL` konfigurierbar gemacht.
  - Moderne Interactions API mit `response_format` (`mime_type: "application/json"`, `schema`) und explizitem **`"store": false`** eingesetzt.

---

### Beispiel 2: Iterative Entwicklung der `SemanticEngine` & Korrektur der Plausibilitätslogik

- **Prompt (Iteration 1 → Iteration 2):**
  ```text
  Implementiere Stufe 1 (SemanticEngine) in zwei Schritten:
  1) Normalizer (DE/EN Datum, Beträge, Währungen) und Rechnungs-Header ohne False Positives bei Kundennummern.
  2) Positionstabellen-Parser, CompletenessCheck mit Plausibilitätsprüfung und generisches Key-Value-Matching für Custom-Schemas.
  ```
- **Problem im ersten Entwurf / Korrektur:**
  1. **Netto- vs. Brutto-Positionen:** Eine naive Summenprüfung `sum(line_items) == total_amount` hätte Standardrechnungen im Format des `README.md`-Beispiels (`line_items` = 1.000,00 EUR netto, `tax_amount` = 190,00 EUR, `total_amount` = 1.190,00 EUR brutto) fälschlich als unplausibel eingestuft und unnötig an Gemini eskaliert.
  2. **Leeres `required` im Custom-Schema:** Bei einem benutzerdefinierten JSON-Schema ohne `required`-Array hätte die bloße Prüfung „alle `required`-Felder vorhanden“ sofort `true` ergeben und `{}` lokal zurückgegeben.
- **Unterschied in der finalen Umsetzung (`1e85b14`):**
  - `check_invoice_completeness_and_plausibility` prüft explizit `(items_sum - total).abs() <= 0.02` **oder** `tax_amount.is_some_and(|tax| (items_sum + tax - total).abs() <= 0.02)`.
  - `extract_custom_schema_draft` verlangt bei leerem `required`-Array mindestens einen lokal gematchten Property-Treffer (`matched_count > 0`) und anschließende Validierung durch `OutputValidator`.

---

### Beispiel 3: Fehleranalyse & Behebung eines Compiler-Fehlers und zweier Laufzeit-/Validierungsbugs

1. **Compiler-Fehler `E0106` in Milestone 1 (`src/config.rs`):**
   - **Ursache:** Die generierte Test-Hilfsfunktion `lookup_from(pairs: &[(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> + '_` versuchte, eine anonyme Lifetime `'_` an die zwei Input-Lifetimes des Slice/Element-Typs zu binden, obwohl die HashMap bereits in die Closure gemoved wurde (`'static`).
   - **Fix (`924835f`):** Lifetime-Parameter `+ '_` entfernt und `HashMap<&'static str, &'static str>` verwendet.
2. **UTF-8-Slicing-Panic-Risiko in AI-generiertem Parser-Code (Milestone 6 Review, `f242112`):**
   - **Ursache:** Die erste Version von `match_labeled_prefix` in [src/extractor/local/schema_kv.rs](../src/extractor/local/schema_kv.rs) prüfte `lower_line.starts_with(label)` auf dem kleingeschriebenen String und slicte anschließend die Originalzeile mit `&orig_line[label.len()..]`. Bei Unicode-Zeichen, deren UTF-8-Bytelänge sich beim Lowercasing ändert (z. B. `'ẞ'` 3 Bytes → `'ß'` 2 Bytes oder `'İ'` 2 Bytes → `'i\u{307}'` 3 Bytes), führt das Slicen mitten in einem Mehrbyte-Zeichen zu einem Laufzeit-Panic.
   - **Fix:** Umstellung von Byte-Offset-Slicing auf `split_kv_line` (`split_once(':')` / `split_once(" - ")`) mit anschließendem Vergleich auf dem getrennten Schlüssel-Substring + Regressionstest `handles_multibyte_uppercase_unicode_without_panicking`.
3. **Unvollständige Kalenderdatum-Prüfung (`2026-02-31`) & Empfänger-Verwechslung (`f242112`):**
   - **Ursache:** `is_valid_iso_date_syntax` in [src/validation/mod.rs](../src/validation/mod.rs) prüfte nur `1..=12` und `1..=31`, sodass ein LLM-Halluzinationsdatum wie `2026-02-31` durchgerutscht wäre. Außerdem hätte `extract_vendor` in [src/extractor/local/invoice.rs](../src/extractor/local/invoice.rs) eine Zeile `Kunde: Beta Client GmbH` vor dem eigentlichen Aussteller als `vendor` wählen können.
   - **Fix:** Strikte Kalenderprüfung via `chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d")`, Ergänzung von Empfänger-Präfixen (`kunde:`, `customer:`, `empfänger:`, `recipient:`) sowie Regressionstests für beide Fälle.
4. **Realer PDF-Test (`wordpress-pdf-invoice-plugin-sample.pdf`): Mehrzeilige Tabellenzeilen & fehlende Fallback-Eskalation:**
   - **Ursache:** Bei einem manuellen Postman-Test mit einer realen Beispielrechnung (`Sliced Invoices`) wurden alle 6 Kopffelder lokal korrekt erkannt, jedoch blieb `line_items` leer (`[]`), weil (a) der Tabellen-Header (`Hrs/Qty Service Rate/Price Adjust Sub Total`) und `0.00%`-Spalten sowie mehrzeilige Zeilen mit vorangestellter Menge (`1.00 Web Design\n... $85.00 0.00% $85.00`) nicht abgedeckt waren, und (b) `check_invoice_completeness_and_plausibility` ein leeres `line_items` auch dann als lokal vollständig akzeptierte, wenn im Dokument ein Tabellen-Header oder eine `Sub Total`-Zeile vorlag.
   - **Fix (`1080f57`):** Erweiterung des Tabellen-Parsers in [src/extractor/local/invoice.rs](../src/extractor/local/invoice.rs) um mehrzeilige Pufferung, Prozent-Token-Filterung und Leading-Quantity-Zeilen sowie eine Eskalationsregel: Erkennen eines Tabellen-Headers oder einer Zwischensummen-Zeile bei leerem `line_items` markiert `"line_items"` als fehlend und stößt sauber den Cloud-AI-Fallback an.
5. **Reale LG-Electronics-Rechnung & transiente Gemini-`503`-Fehler:**
   - **Ursache:** Bei einer deutschen LG-Electronics-Rechnung zeigte das PDF-Textlayer zwei reale Layout-Besonderheiten: (a) die Spaltenreihenfolge `STÜCKPREIS € | MENGE | GESAMTBETRAG €` (`PriceBeforeQty` statt `QtyBeforePrice`) und (b) einen spaltengetrennten Summenblock (6 Label-Zeilen gefolgt von 6 separaten Betragszeilen), wodurch Stage 1 auf Gemini eskalierte, während Google's API zeitweise mit `HTTP 503` antwortete.
   - **Fix:** Erkennung der Tabellenspaltenreihenfolge in `detect_table_column_order`, Ausschluss von `inkl./exkl. MwSt.`-Summenzeilen bei der Steuererkennung, Paarung spaltengetrennter Summenblöcke in `extract_stacked_summary` sowie kurze Backoff-Retries (`400 ms`, `1000 ms`) innerhalb des Timeout-Budgets bei transienten `503`/`429`-Antworten in [src/extractor/llm/gemini.rs](../src/extractor/llm/gemini.rs) inklusive sicherer Upstream-Fehlerzusammenfassung.

---

### Beispiel 4: Security-Härtung & Code-Refactoring (`6a8e92b`, `f242112`)

| Bereich | AI-Standardvorschlag | Gezielte menschliche Prüfung & Verbesserung |
| :--- | :--- | :--- |
| **JSON-Schema `$ref`-Sicherheit** | Standard-Dependency `jsonschema = "0.65"` | `default-features = false` in [Cargo.toml](../Cargo.toml) deaktiviert `resolve-http` und `resolve-file` und verhindert SSRF/Dateizugriffe durch untrusted Client-Schemas. |
| **HTTP `413` im JSON-Format** | Axum `DefaultBodyLimit::max(10 MB)` | `DefaultBodyLimit` liefert Plain-Text statt JSON; durch `DefaultBodyLimit::disable()` + manuelles `Content-Length`- und Chunk-Limit bleibt `NFA-03` (100 % JSON) gewahrt. |
| **Code-Duplikation & Robustheit** | 4 identische `match`-Blöcke in `extract_invoice_draft`; `read_text_field` für unbekannte Multipart-Felder | Refactored zu `insert_required_string`-Helper (`invoice.rs`) und `drain_bounded_field` ohne UTF-8-Zwang (`extract.rs`); rekursive Bereinigung von `$schema`/`$id` in `sanitize_schema_for_gemini` (`llm/mod.rs`). |

---

## 10. Kritische Reflexion (Phase 3)

### Was gut funktioniert hat
- **Kleine Meilensteine + Offline-TDD:** Das Aufteilen in kleine, fokussierte Commits verhinderte unüberschaubare Diffs. Jeder Baustein (`config`, `validation`, `pdf`, `local`, `llm`, `orchestrator`) war innerhalb von Sekunden über `cargo test` und `wiremock` überprüfbar.
- **Gezieltes Review gegen Security- & Spec-Kriterien:** Standard-KI-Vorschläge (wie `DefaultBodyLimit`, Standard-Features bei `jsonschema` oder Byte-Slicing nach `to_lowercase()`) hätten ohne gezieltes Review subtile Fehler oder Spec-Verletzungen verursacht.

### Grenzen & Herausforderungen
- **Heuristische Textextraktion bei PDFs:** Deterministische Heuristiken decken typische DE/EN-Rechnungen und KV-Dokumente sehr schnell (3–18 ms) ab, stoßen aber bei stark verschachtelten Mehrspalten-Layouts an Grenzen — hier greift das Architekturkonzept gezielt über Stufe 2 (`GeminiClient`).
- **Windows/PowerShell-Besonderheiten:** Beim Live-Test mit `curl.exe` zeigte sich, dass PowerShell verschachtelte JSON-Quotes bzw. `Set-Content -Encoding UTF8` (UTF-8-BOM) unterschiedlich behandelt. Entsprechende Hinweise wurden direkt in die Setup-Anleitung in [README.md](../README.md) aufgenommen.

### Ausblick auf Phase 4
Die funktionale MVP-Basis steht stabil, ist vollständig im Git-Repository versioniert und durch 44 automatisierte Offline-Tests sowie Live-Smoke-Tests verifiziert. In Phase 4 folgen systematische Testabdeckungs-Analysen, erweiterte Randfall-/Lasttests und eine abschließende Bewertung der Qualitätsziele.
