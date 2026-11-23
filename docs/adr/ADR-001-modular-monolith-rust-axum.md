# ADR-001: Zustandsloser Modularer Monolith in Rust (`axum` + `tokio`)

- Status: Accepted
- Datum: 2026-11-23
- Phase: 2 - Softwarearchitektur
- Bezug zu Anforderungen: `US-01`, `NFA-01` (<= 50 ms lokale Latenz), `NFA-02` (<= 50 MB RAM), `NFA-06` (< 80 MB Image), `NFA-07` (Offline-Tests < 5 s)

## Kontext

DocuPulse braucht für den MVP-Durchstich eine schlanke, schnelle Backend-API, die ein kleines Team im Semesterrahmen komplett umsetzen und testen kann. CPU-lastige Arbeit (PDF-Textextraktion, Regex-Heuristiken) muss dabei sauber von Netzwerk-I/O (HTTP-Server, Gemini-Fallback) getrennt bleiben, damit `GET /health` und parallele Anfragen nicht blockieren.

## Betrachtete Optionen

1. **Zustandsloser Modularer Monolith in Rust (`axum` + `tokio` + `spawn_blocking`):** Eine kompilierte Binary mit getrennten internen Modulen (`api`, `pipeline`, `pdf`, `extractor`, `validation`) und Trait-Schnittstellen.
2. **Microservice-Architektur (Rust API-Gateway + Python PDF/NLP-Service + Redis/RabbitMQ):** Trennung der Pipeline-Schritte über Netzwerk- und Queue-Grenzen.
3. **Serverless Functions (FaaS, z. B. AWS Lambda):** Aufteilung in einzelne Cloud-Funktionen pro Verarbeitungsschritt.
4. **Modularer Monolith in Python (`FastAPI`):** Schnelleres Prototyping, aber höherer Basis-Speicherbedarf (~100+ MB RAM), größere Images und langsamere Text-Schleifen.

## Entscheidung

Gewählt wird **Option 1: Zustandsloser Modularer Monolith in Rust (`axum` + `tokio`)**.

- Die Anwendung wird als ein einzelner Service gebaut (Deployment als modularer Monolith) und folgt intern einer leichtgewichtigen Hexagonal-Struktur (Ports & Adapters): `api` fungiert als HTTP-Adapter, `domain` und `pipeline` importieren weder `axum` noch `reqwest` direkt, und `PdfParser` sowie `LlmClient` kapseln als ausgehende Ports externe Bibliotheken bzw. APIs. Auf mehrschichtige Clean-Architecture-Abstraktionen (separate Interactor- und Presenter-DTOs pro Schicht) wird im MVP bewusst verzichtet, um Overhead zu vermeiden.
- CPU-gebundene Schritte (PDF-Prüfung, Textextraktion, lokale Heuristiken) laufen über `tokio::task::spawn_blocking`, damit die asynchrone Event-Loop frei bleibt.
- `tower-http` übernimmt Querschnittsthemen wie das 10-MB-Body-Limit (`RequestBodyLimitLayer`), `ConcurrencyLimitLayer` und `TraceLayer`.

## Konsequenzen & Trade-offs

### Vorteile
- Die harten NFAs werden eingehalten: Idle-RAM liegt bei ca. 15-30 MB (`NFA-02`), das Multi-Stage-Docker-Image bei ca. 25-40 MB (`NFA-06`) und die lokale Verarbeitung im niedrigen Millisekundenbereich (`NFA-01`).
- Geringer Betriebs- und Entwicklungsaufwand: ein Repository, ein Build (`cargo build`), schnelle Offline-Tests (`cargo test` in < 5 s), kein Broker oder verteiltes Tracing.
- Das 10-MB-PDF-Limit (`FA-01`) wird direkt unterstützt, während viele FaaS-Gateways synchrone Payloads auf 6 MB begrenzen.

### Nachteile & Risiken
- **Keine getrennte Skalierung pro Pipeline-Stufe:** PDF-Parsing und API-Routing laufen im selben Prozess. Da der Service zustandslos ist, lässt sich bei Last einfach der gesamte Container horizontal replizieren.
- **Rust-Lernkurve und Kompilierzeit:** Strenge Typ- und Thread-Prüfungen (`Send + Sync`, Ownership) verlangen zu Beginn ein sauberes Moduldesign; im MVP wird deshalb auf komplexe Makro- oder Lifetime-Konstrukte verzichtet.
- **Async-Jobs (`US-10`, Post-MVP):** Größere Dokumente werden zunächst über einen internen Worker (`tokio::mpsc`) verarbeitet, statt direkt einen externen Broker einzuführen.
