import "./styles.css";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { RouterProvider } from "@tanstack/react-router";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { Login } from "./login";
import { router } from "./router";

// The server tells what changed, so nothing gets old by itself.
const queries = new QueryClient({ defaultOptions: { queries: { staleTime: Infinity } } });

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <QueryClientProvider client={queries}>
      <Login>
        <RouterProvider router={router} />
      </Login>
    </QueryClientProvider>
  </StrictMode>,
);
