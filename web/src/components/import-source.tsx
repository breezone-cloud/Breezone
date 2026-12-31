import { Archive, Database } from "lucide-react"
import { IMPORT_SOURCES, type ImportSource } from "@/lib/import-sources"

/** The boxes a home can be moved from. */
export function ImportSources({
  onChoose,
}: {
  onChoose: (source: ImportSource) => void
}) {
  return (
    <div className="grid gap-3 sm:grid-cols-2">
      {IMPORT_SOURCES.map((s) => (
        <button
          key={s.id}
          type="button"
          onClick={() => onChoose(s.id)}
          className="flex items-start gap-3.5 rounded-2xl border border-border/60 bg-muted/30 p-4 text-left transition-colors outline-none hover:border-primary/60 focus-visible:ring-3 focus-visible:ring-ring/50"
        >
          <span className="grid size-10 flex-none place-items-center rounded-xl bg-muted text-foreground">
            {s.kind === "archive" ? (
              <Archive className="size-5" />
            ) : (
              <Database className="size-5" />
            )}
          </span>
          <span className="min-w-0">
            <span className="block font-medium">{s.name}</span>
            <span className="block text-sm text-muted-foreground">
              {s.text}
            </span>
          </span>
        </button>
      ))}
    </div>
  )
}
