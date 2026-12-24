// The routes: a device's live page, or `/` to choose one, the attacks, the configs and
// the devices.

import { createRootRoute, createRoute, createRouter, Link } from "@tanstack/react-router";
import { AttacksPage } from "./attacks/page";
import { ConfigPage } from "./config/page";
import { DevicesPage } from "./devices/page";
import { Layout } from "./layout";
import { LivePage } from "./live/page";
import { ScriptsPage } from "./scripts/page";
import { buttonClass } from "./ui/button";

const root = createRootRoute({
  component: Layout,
  notFoundComponent: () => (
    <div className="grid justify-items-center gap-3 py-16 text-center">
      <p className="text-muted">There&apos;s no such page</p>
      <Link to="/" className={buttonClass("primary")}>
        Back to Live
      </Link>
    </div>
  ),
});
const getParentRoute = () => root;
const live = { component: LivePage, staticData: { title: "Live" } };
const config = { component: ConfigPage, staticData: { title: "Config" } };
const scripts = { component: ScriptsPage, staticData: { title: "Scripts" } };
const attacks = { component: AttacksPage, staticData: { title: "Attacks" } };
const devices = {
  component: DevicesPage,
  staticData: { title: "Devices" },
  /** Whether the window to add one is open. */
  validateSearch: ({ add }: { add?: unknown }): { add?: true } => (add ? { add: true } : {}),
};

const routeTree = root.addChildren([
  createRoute({ getParentRoute, path: "/", ...live }),
  createRoute({ getParentRoute, path: "/devices/$serial", ...live }),
  createRoute({ getParentRoute, path: "/config", ...config }),
  createRoute({ getParentRoute, path: "/config/$id", ...config }),
  createRoute({ getParentRoute, path: "/config/$id/$section", ...config }),
  createRoute({ getParentRoute, path: "/scripts", ...scripts }),
  createRoute({ getParentRoute, path: "/scripts/$id", ...scripts }),
  createRoute({ getParentRoute, path: "/attacks", ...attacks }),
  createRoute({ getParentRoute, path: "/devices", ...devices }),
]);

export const router = createRouter({ routeTree });

declare module "@tanstack/react-router" {
  interface Register {
    router: typeof router;
  }
  interface StaticDataRouteOption {
    title?: string;
  }
}
