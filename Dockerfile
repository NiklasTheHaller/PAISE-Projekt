# Stage 1: Build release binary
FROM rust:1-slim-bookworm AS builder
WORKDIR /app

COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release --locked --bin docupulse

# Stage 2: Minimal distroless runtime image (< 80 MB)
FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=builder /app/target/release/docupulse /usr/local/bin/docupulse

ENV HOST=0.0.0.0
ENV PORT=8080
EXPOSE 8080

ENTRYPOINT ["/usr/local/bin/docupulse"]
