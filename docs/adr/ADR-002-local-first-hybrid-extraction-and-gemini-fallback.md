# ADR-002: Zweistufige Local-First Hybrid-Extraktion mit `LlmClient`-Trait & Gemini-Fallback

- Status: Accepted
- Datum: 2026-11-23
- Phase: 2 - Softwarearchitektur
- Bezug zu Anforderungen: `US-03`, `FA-04`, `FA-05`, `NFA-01` (<= 50 ms), `NFA-05` (15 s Timeout), `NFA-07` (Offline-Tests)

## Kontext

DocuPulse soll kein reiner API-Wrapper für ein Cloud-LLM sein. Standarddokumente (wie reguläre Rechnungen) sollen schnell und kostenlos lokal im Speicher verarbeitet werden, während ungewöhnliche Layouts und beliebige JSON-Schemas (`schema`) flexibel über ein LLM abgedeckt werden. Zudem muss die gesamte Pipeline offline und ohne API-Kosten testbar sein (`NFA-07`).

## Betrachtete Optionen

1. **Zweistufige Local-First Hybrid-Pipeline mit Plausibilitätsprüfung + `LlmClient`-Trait:**
   - Stufe 1: Lokale `SemanticEngine` (`regex` + `chrono` + Kontext-/Tabellenheuristik) und `CompletenessCheck` mit Short-Circuit bei vollständigen, plausiblen Pflichtfeldern (`extraction_source: "local"`).
   - Stufe 2: Asynchroner `LlmClient`-Call an Google Gemini (`gemini-2.5-flash`) mit 15 s Timeout, `rustls-tls` und `responseMimeType: "application/json"` (`extraction_source: "cloud_ai"`).
2. **Reiner Cloud-KI-Wrapper:** Jedes Dokument direkt an Gemini senden. Wenig Code, aber 1-4 s Latenz pro Request, laufende Token-Kosten und volle externe Abhängigkeit.
3. **Lokales Small Language Model / ONNX im Container:** Volle Offline-Fähigkeit, aber 500 MB bis 4 GB Image-Größe und mehrere Hundert MB bis GB RAM-Bedarf.

## Entscheidung

Gewählt wird **Option 1: Zweistufige Local-First Hybrid-Pipeline mit `LlmClient`-Trait**.

- **Stufe 1 läuft immer zuerst:** Nach der Textextraktion führt `SemanticEngine` deterministische Schlüssel-Wert-, Synonym-, Normalisierungs- und Tabellenheuristiken aus.
- **Plausibilitätsprüfung vor Short-Circuit:** `CompletenessCheck` prüft nicht nur auf nicht-leere Felder, sondern auch auf gültiges ISO-Datum, gültigen 3-stelligen Währungscode und konsistente Betragssummen. Nur wenn alles passt, entfällt der KI-Aufruf.
- **Gezielter Fallback auf Stufe 2:** Fehlen Pflichtfelder oder schlägt die Plausibilitätsprüfung fehl, sendet `GeminiClient` (hinter `LlmClient`, 15 s Timeout) den Text zusammen mit bereits erkannten Feldern und dem Ziel-Schema an Gemini. Fehlt `GEMINI_API_KEY`, antwortet die API kontrolliert mit `503 LLM_FALLBACK_UNAVAILABLE`.
- **Testbarkeit:** Integrationstests injizieren `MockLlmClient`, sodass beide Pfade offline und deterministisch in < 5 s geprüft werden.

## Konsequenzen & Trade-offs

### Vorteile
- Standardrechnungen kosten 0,00 € und bleiben lokal unter 50 ms (`NFA-01`).
- Im lokalen Pfad verlassen 0 Bytes der Nutzdaten den Server (`NFA-04`).
- Über den `LlmClient`-Trait lässt sich Gemini später gegen einen anderen Provider oder ein internes Modell (z. B. Ollama) austauschen.

### Nachteile & Risiken
- **Pflegeaufwand für lokale Regeln:** Deutsche und englische Rechnungsformate variieren stark; ungewöhnliche Layouts werden aber vom Gemini-Fallback abgefangen, ohne dass Requests fehlschlagen.
- **False Positives in der Heuristik:** Ein falsch erkanntes Feld (z. B. Kundennummer statt Rechnungsnummer) könnte den Fallback blockieren. Strenge Label-Nachbarschaftsregeln und Plausibilitätschecks verhindern das und leiten im Zweifel an Stufe 2 weiter.
- **Prompt Injection im PDF-Text:** Manipulierter Text im Dokument könnte versuchen, das LLM umzulenken. System-Instruktion und Dokumenttext werden per Delimiter getrennt, und die Ausgabe durchläuft immer die serverseitige Schema-Validierung (`US-06`).
