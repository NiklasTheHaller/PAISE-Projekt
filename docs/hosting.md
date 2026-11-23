# Hosting-Vergleich & Betriebsstrategie: DocuPulse

Projekt: DocuPulse - Leichtgewichtige Document Processing API (PDF-zu-JSON)
Phase: 2 - Softwarearchitektur & Technisches Design
Bezug: [docs/architecture.md](architecture.md), [docs/mvp.md](mvp.md) (`NFA-01`, `NFA-02`, `NFA-04`, `NFA-06`)
Stand: November 2026

## 1. Hosting-Anforderungen aus der Architektur

Da DocuPulse als zustandsloser Monolith in Rust läuft, sind die Anforderungen an das Hosting sehr gering:

- **Laufzeit:** Einzelner Linux-Container (Docker / OCI), keine Datenbank, kein Message Broker.
- **Ressourcen (`NFA-02`, `NFA-06`):** < 50 MB RAM im Leerlauf (ca. 15-30 MB) und Container-Image < 80 MB; 256-512 MB Instanzen reichen problemlos für parallele 10-MB-Uploads.
- **Latenz & Kaltstart (`NFA-01`):** Lokale Verarbeitung <= 50 ms; das Rust-Binary startet bei Scale-to-Zero typischerweise in < 150 ms.
- **Datenschutz (`NFA-04`):** Reine In-Memory-Verarbeitung, bevorzugt in einer EU-Region mit automatischem HTTPS.
- **Konfiguration & Budget:** Unterstützung für Umgebungsvariablen (`GEMINI_API_KEY`, `PORT`, `LOG_LEVEL`) und möglichst 0,00 €/Monat für Entwicklung und Live-Demo.

## 2. Vergleich von 5 Hosting-Optionen

Stand 2026 wurden fünf verbreitete Hosting-Plattformen für kleine Docker-Container verglichen:

| Kriterium | Google Cloud Run | Render | Railway | Fly.io | Hetzner Cloud (CX23) |
| :--- | :--- | :--- | :--- | :--- | :--- |
| Modell | Serverless Container | Managed PaaS | Managed PaaS | Edge Micro-VMs | Linux-VPS (Self-Managed) |
| Free-Tier (2026) | Always-Free: 2 Mio. Requests, 180.000 vCPU-s, 360.000 GiB-s/Monat | Free Web Service: 750 h/Monat, 5 GB Egress | Free Plan: 1 USD/Monat Credit | Kein Free-Tier für Neukunden | Kein Free-Tier |
| Always-On (kleinste Instanz) | Pay-per-Use (mit Scale-to-Zero bei wenig Last 0 USD) | 7 USD/Monat (512 MB RAM, 0,5 vCPU) | 5 USD/Monat Hobby-Plan (inkl. 5 USD Credit) | Ca. 2,02-2,19 USD/Monat (256 MB RAM, exkl. Egress) | Ca. 5,49-5,99 €/Monat exkl. MwSt. (2 vCPU, 4 GB RAM) |
| Kaltstart | Scale-to-Zero, < 150 ms bei Rust | Free-Tier schläft nach 15 Min. -> ~50-60 s Wake-up | Free-Tier schläft bei Inaktivität / Limit | Mit Auto-Stop < 1 s; Always-On ohne | Kein Kaltstart (24/7 aktiv) |
| EU-Standort | Ja (`europe-west3`, Frankfurt) | Ja (Frankfurt) | Begrenzt (je nach Plan/Cluster) | Ja (`fra`, Frankfurt) | Ja (Falkenstein / Nürnberg) |
| Kreditkarte nötig? | Ja (Billing-Account) | Nein (für Free-Tier) | Nein (für Free-Plan) | Ja | Ja / SEPA / PayPal |
| Betriebsaufwand | Sehr gering (Managed HTTPS, CLI/CI) | Sehr gering (Git-Push, Managed TLS) | Sehr gering (Git-Push / Docker) | Gering-Mittel (`fly.toml` + `flyctl`) | Hoch (OS, Firewall, TLS selbst pflegen) |

Kurze Einordnung:
- **Google Cloud Run:** Technisch die beste Passung für den zustandslosen Rust-Container. Das Always-Free-Kontingent deckt das gesamte Semester zu 0,00 € in Frankfurt (`europe-west3`), erfordert aber eine hinterlegte Zahlungsmethode.
- **Render:** Die beste Option ohne Kreditkarte für schnelle Git-Deploys. Vor einer Live-Demo muss der Free-Tier-Service einmal aufgeweckt werden (15-Minuten-Sleep-Timer); der 7-USD-Starter-Tarif umgeht das im Produktivbetrieb.
- **Railway:** Profitiert durch sekundengenaue Abrechnung vom geringen RAM-Verbrauch (~30 MB), der kostenlose 1-USD-Rahmen reicht aber nur für gelegentliche Tests.
- **Fly.io:** Bietet mit ~2-3 USD/Monat in Frankfurt (`fra`) den günstigsten Always-On-Einstieg, hat aber kein Free-Tier mehr.
- **Hetzner Cloud:** Liefert mit dem `CX23` (4 GB RAM, 20 TB Traffic) am meisten Leistung pro Euro und volle EU-Souveränität, lohnt sich wegen des Wartungsaufwands aber erst bei dauerhafter Last.

## 3. Gesamtkostenrechnung (Hosting + Gemini API)

Externe API-Kosten fallen laut [docs/mvp.md](mvp.md) nur im Fallback-Pfad (`extraction_source: "cloud_ai"`) an. Lokal aufgelöste Dokumente verursachen 0,00 € Token-Kosten.

### Szenario A: Semesterprojekt, Entwicklung & Demo
- **Traffic:** ca. 200-500 Requests/Monat (mind. 70 % lokal gelöst); Integrationstests laufen offline gegen `MockLlmClient` (`NFA-07`).
- **Hosting:** 0,00 €/Monat (Cloud Run Always-Free oder Render Free-Tier bzw. lokales Docker).
- **Gemini API (`gemini-2.5-flash`):** 0,00 €/Monat (Google AI Studio Free-Tier).
- **Summe:** 0,00 €/Monat.

### Szenario B: Kleiner Produktivbetrieb (10.000 Dokumente / Monat)
- **Traffic:** 7.000 Standardrechnungen lokal (0 Tokens) und 3.000 Dokumente über Gemini-Fallback (nur Textlayer, ca. 1.000-2.000 Input-Tokens pro Call).
- **Hosting:** Bei Cloud Run (Scale-to-Zero) weiterhin 0,00 €, da 10.000 Requests und ca. 3.000 s Laufzeit (10.000 x 0,3 s) weit unter dem Freikontingent bleiben. Bei Always-On-Instanzen (Render Starter, Railway Hobby, Hetzner CX23) ca. 5,00-7,00 €/Monat.
- **Gemini API (Paid Tier):** Bei 3.000 reinen Text-Requests im niedrigen einstelligen Euro-Bereich.
- **Summe:** ca. 1-2 €/Monat (Cloud Run) bzw. ca. 6-9 €/Monat (Always-On PaaS/VPS).

## 4. Container- & Deployment-Konzept

Für `NFA-06` (Image < 80 MB) wird ein Multi-Stage-Dockerfile genutzt:

```dockerfile
# Stage 1: Build (nur zur Compile-Zeit)
FROM rust:1.82-slim-bookworm AS builder
WORKDIR /app
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release --locked

# Stage 2: Minimales Runtime-Image (~25-40 MB)
FROM gcr.io/distroless/cc-debian12
COPY --from=builder /app/target/release/docupulse /usr/local/bin/docupulse
ENV PORT=8080
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/docupulse"]
```

Durch `reqwest` mit `rustls-tls` und Pure-Rust-PDF-Crates braucht das Runtime-Image weder System-OpenSSL noch Python oder C++-Bibliotheken und bleibt bei ca. 25-40 MB.

## 5. Empfehlung

1. **Cloud-Deployment: Google Cloud Run (`europe-west3`, Frankfurt)** - 0,00 € durch das Always-Free-Kontingent, EU-Standort, automatisches HTTPS und schnelle Kaltstarts.
2. **Ohne Kreditkarte / Abgabe-Demo: Render Free-Tier + lokales Docker** - schneller Start aus dem Git-Repository (mit kurzem Aufwecken vor der Demo) oder lokal reproduzierbar via `docker run -p 8080:8080 -e GEMINI_API_KEY=... docupulse`.
3. **Produktivbetrieb mit EU-Datensouveränität: Hetzner Cloud (`CX23`)** - planbare Kosten (~6 €/Monat für 4 GB RAM) und volle Kontrolle über den Serverstandort Deutschland.
