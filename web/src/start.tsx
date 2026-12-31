import { StrictMode } from "react"
import { createRoot } from "react-dom/client"
import { QueryClientProvider } from "@tanstack/react-query"

import App from "./App.tsx"
import { CrashScreen } from "@/components/crash-screen"
import { ThemeProvider } from "@/components/theme-provider.tsx"
import { TooltipProvider } from "@/components/ui/tooltip"
import { Toaster } from "@/components/ui/sonner"
import { browserStorage, keepAnswers } from "@/lib/kept-answers"
import { queryClient } from "@/lib/query-client"
import { applyPalette, storedPalette } from "@/lib/palette"
import { reloadOnce } from "@/lib/stale-page"

applyPalette(storedPalette())
window.addEventListener("vite:preloadError", () => void reloadOnce())

async function start() {
  // The demonstration of the site: the server is in the page (left out of any other build).
  if (import.meta.env.MODE === "demo") (await import("@/demo")).startDemo()
  else await keepAnswers(queryClient, browserStorage())

  createRoot(document.getElementById("root")!).render(
    <StrictMode>
      <ThemeProvider defaultTheme="dark">
        <QueryClientProvider client={queryClient}>
          <TooltipProvider delayDuration={300}>
            <CrashScreen>
              <App />
            </CrashScreen>
            <Toaster position="top-center" richColors />
          </TooltipProvider>
        </QueryClientProvider>
      </ThemeProvider>
    </StrictMode>
  )
}

void start()
