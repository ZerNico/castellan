# The bot without a window.
FROM node:24-slim AS web
WORKDIR /src
RUN corepack enable
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml ./
COPY apps/web/package.json apps/web/
COPY tools/api-client/package.json tools/api-client/
RUN pnpm install --frozen-lockfile --filter @castellan/web
COPY apps/web apps/web
RUN pnpm -C apps/web build

FROM rust:1.95-slim-trixie AS server
WORKDIR /src
RUN apt-get update && apt-get install -y --no-install-recommends g++ pkg-config libssl-dev ca-certificates
COPY .cargo .cargo
COPY rust-toolchain.toml Cargo.toml Cargo.lock ./
COPY tools/touchd.sh tools/
COPY crates crates
COPY apps/desktop/src-tauri apps/desktop/src-tauri
COPY --from=web /src/apps/web/dist apps/web/dist
RUN tools/touchd.sh && cargo build --release -p coc-server

FROM debian:trixie-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends adb ca-certificates tzdata \
    && rm -rf /var/lib/apt/lists/*
COPY --from=server /src/target/release/castellan-server /usr/local/bin/
ENV CASTELLAN_BIND=0.0.0.0:7450 CASTELLAN_DATA=/data CASTELLAN_DOCKER=1
VOLUME /data
EXPOSE 7450
HEALTHCHECK --start-period=5m CMD ["castellan-server", "health"]
CMD ["castellan-server"]
