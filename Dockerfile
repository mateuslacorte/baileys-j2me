FROM rust:1-bookworm AS rust-build
WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release --locked

FROM node:24-bookworm-slim AS node-build
RUN apt-get update && apt-get install -y --no-install-recommends git ca-certificates && rm -rf /var/lib/apt/lists/*
WORKDIR /app/node-bridge
COPY node-bridge/package*.json ./
RUN npm ci --omit=dev

FROM node:24-bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl tini && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=rust-build /build/target/release/baileys-j2me /app/baileys-j2me
COPY --from=node-build /app/node-bridge/node_modules /app/node-bridge/node_modules
COPY node-bridge /app/node-bridge
RUN mkdir -p /app/sessions && chown -R node:node /app
USER node
ENV PORT=8085 NODE_PATH=/usr/local/bin/node
EXPOSE 8085
HEALTHCHECK --interval=30s --timeout=5s --start-period=30s CMD curl -fsS http://127.0.0.1:8085/healthz || exit 1
ENTRYPOINT ["/usr/bin/tini", "-g", "--"]
CMD ["/app/baileys-j2me"]
