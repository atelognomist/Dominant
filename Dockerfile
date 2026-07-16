# Build stage
FROM rust:1.79-slim AS builder

WORKDIR /app

# Copy the workspace
COPY Cargo.toml Cargo.lock ./
COPY crates/ crates/

# Build only the server binary in release mode
RUN cargo build --release --bin server

# Runtime stage
FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*

WORKDIR /app

# Copy the compiled binary
COPY --from=builder /app/target/release/server /app/server

# Copy GUI static files
COPY gui/ /app/gui/

# Render sets PORT env var automatically
ENV PORT=10000

EXPOSE 10000

CMD ["/app/server"]
