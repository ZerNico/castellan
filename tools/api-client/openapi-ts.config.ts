// The API's client, generated from the server's own description by `pnpm api`.

import { defineConfig } from "@hey-api/openapi-ts";

export default defineConfig({
  input: "./node_modules/.openapi.json",
  output: "../../apps/web/src/generated",
  plugins: [
    "@hey-api/client-fetch",
    "@hey-api/typescript",
    "@hey-api/sdk",
    "@tanstack/react-query",
  ],
});
