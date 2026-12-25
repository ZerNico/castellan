// The routes: a device's live page, or `/` to choose one, the attacks, the accounts with their
// settings, scripts, alerts and backups.

import { createRootRoute, createRoute, createRouter, Link } from "@tanstack/react-router";
import { SearchXIcon } from "lucide-react";
import { AccountsPage } from "./accounts/page";
import { AccountPage } from "./accounts/settings-page";
import { AttacksPage } from "./attacks/page";
import { GeneralPage } from "./general/page";
import { Layout } from "./layout";
import { LivePage } from "./live/page";
import { ScriptsPage } from "./scripts/page";
import { buttonClass } from "./ui/button";
import { Empty } from "./ui/empty";

type Adding = { add?: true; emulator?: string };

const root = createRootRoute({
  component: Layout,
  notFoundComponent: () => (
    <Empty picture={<SearchXIcon />} title="There's no such page">
      <Link to="/" className={buttonClass("primary")}>
        Back to Live
      </Link>
    </Empty>
  ),
});
const getParentRoute = () => root;
const live = { component: LivePage, staticData: { title: "Live" } };
const account = { component: AccountPage, staticData: { title: "Settings" } };
const general = { component: GeneralPage, staticData: { title: "General" } };
const scripts = { component: ScriptsPage, staticData: { title: "Scripts" } };
const stats = { component: AttacksPage, staticData: { title: "Stats" } };
const accounts = {
  component: AccountsPage,
  staticData: { title: "Accounts" },
  /** Whether the window to add a device is open, and the emulator that's chosen already. */
  validateSearch: ({ add, emulator }: Record<string, unknown>): Adding => ({
    ...(add ? { add: true } : {}),
    ...(add && typeof emulator === "string" ? { emulator } : {}),
  }),
};

const routeTree = root.addChildren([
  createRoute({ getParentRoute, path: "/", ...live }),
  createRoute({ getParentRoute, path: "/devices/$serial", ...live }),
  createRoute({ getParentRoute, path: "/accounts", ...accounts }),
  createRoute({ getParentRoute, path: "/accounts/$id", ...account }),
  createRoute({ getParentRoute, path: "/accounts/$id/$section", ...account }),
  createRoute({ getParentRoute, path: "/scripts", ...scripts }),
  createRoute({ getParentRoute, path: "/scripts/$id", ...scripts }),
  createRoute({ getParentRoute, path: "/stats", ...stats }),
  createRoute({ getParentRoute, path: "/general", ...general }),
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
