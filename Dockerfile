# The bot without a window. `docker compose build` passes data/bundle as `bundle`.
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
COPY rust-toolchain.toml Cargo.toml Cargo.lock ./
COPY crates crates
COPY apps/desktop/src-tauri apps/desktop/src-tauri
COPY --from=web /src/apps/web/dist apps/web/dist
RUN cargo build --release -p coc-server

FROM debian:trixie-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends adb ca-certificates tzdata \
    && rm -rf /var/lib/apt/lists/*
COPY --from=server /src/target/release/coc-server /usr/local/bin/
COPY --from=bundle . /bundle
ENV COC_BIND=0.0.0.0:7450 COC_DATA=/data COC_BUNDLE=/bundle
VOLUME /data
EXPOSE 7450
CMD ["coc-server"]
