# Architecture Decision Records (ADRs)

Dieses Verzeichnis hält die zentralen Architekturentscheidungen von DocuPulse im MADR-Format fest. Jedes ADR dokumentiert Kontext, betrachtete Alternativen, Entscheidung und Trade-offs.

| ID | Titel | Status | Datum | Relevante Anforderungen |
| :--- | :--- | :--- | :--- | :--- |
| [ADR-001](ADR-001-modular-monolith-rust-axum.md) | Zustandsloser Modularer Monolith in Rust (`axum` + `tokio`) | Accepted | 2026-11-23 | `US-01`, `NFA-01`, `NFA-02`, `NFA-06`, `NFA-07` |
| [ADR-002](ADR-002-local-first-hybrid-extraction-and-gemini-fallback.md) | Zweistufige Local-First Hybrid-Extraktion mit `LlmClient`-Trait & Gemini-Fallback | Accepted | 2026-11-23 | `US-03`, `FA-04`, `FA-05`, `NFA-01`, `NFA-05`, `NFA-07` |
| [ADR-003](ADR-003-stateless-in-memory-zero-retention-and-dual-validation.md) | Zustandslose In-Memory-Verarbeitung, Pure-Rust PDF-Parsing & Duale Validierung | Accepted | 2026-11-23 | `US-02`, `US-04` bis `US-06`, `FA-02`, `FA-03`, `FA-08`, `FA-10`, `NFA-03`, `NFA-04` |
