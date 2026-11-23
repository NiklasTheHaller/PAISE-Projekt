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

