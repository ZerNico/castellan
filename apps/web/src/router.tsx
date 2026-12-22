// The routes: a device's live page, and `/` for the first one.

import { createRootRoute, createRoute, createRouter } from "@tanstack/react-router";
import { Layout } from "./layout";
import { LivePage } from "./live/page";

const root = createRootRoute({ component: Layout });

const routeTree = root.addChildren([
  createRoute({ getParentRoute: () => root, path: "/", component: LivePage }),
  createRoute({ getParentRoute: () => root, path: "/devices/$serial", component: LivePage }),
]);

export const router = createRouter({ routeTree });

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router;
  }
}
