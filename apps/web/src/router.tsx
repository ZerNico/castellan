// The routes: a device's live page, or `/` to choose one, the attacks, the configs and
// the devices.

import { createRootRoute, createRoute, createRouter } from "@tanstack/react-router";
import { AttacksPage } from "./attacks/page";
import { ConfigPage } from "./config/page";
import { DevicesPage } from "./devices/page";
import { Layout } from "./layout";
import { LivePage } from "./live/page";
import { ScriptsPage } from "./scripts/page";

const root = createRootRoute({ component: Layout });

const routeTree = root.addChildren([
  createRoute({ getParentRoute: () => root, path: "/", component: LivePage }),
  createRoute({ getParentRoute: () => root, path: "/devices/$serial", component: LivePage }),
  createRoute({ getParentRoute: () => root, path: "/config", component: ConfigPage }),
  createRoute({ getParentRoute: () => root, path: "/config/$id", component: ConfigPage }),
  createRoute({
    getParentRoute: () => root,
    path: "/config/$id/$section",
    component: ConfigPage,
  }),
  createRoute({ getParentRoute: () => root, path: "/scripts", component: ScriptsPage }),
  createRoute({ getParentRoute: () => root, path: "/scripts/$id", component: ScriptsPage }),
  createRoute({ getParentRoute: () => root, path: "/attacks", component: AttacksPage }),
  createRoute({ getParentRoute: () => root, path: "/devices", component: DevicesPage }),
]);

export const router = createRouter({ routeTree });

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router;
  }
}
