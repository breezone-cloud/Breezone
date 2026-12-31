import "./index.css"
import { loadTranslation } from "@/lib/i18n"

// The application after its translation: its modules hold texts, translated as they load. The page
// asks for both at once (see `preloadStart` in vite.config.ts). Not awaited here: the application
// imports what this file holds, and would wait for it in turn.
void loadTranslation().then(() => import("@/start"))
