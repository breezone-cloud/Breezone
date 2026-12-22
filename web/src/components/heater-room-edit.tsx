import { useState } from "react"
import { useMutation, useQueryClient } from "@tanstack/react-query"
import { Pencil } from "lucide-react"
import { toast } from "sonner"
import { Button } from "@/components/ui/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { api } from "@/lib/api"
import { errorText } from "@/lib/format"
import type { HeaterRoom } from "@/lib/heaters"
import { t } from "@/lib/i18n"

function EditForm({ room, onDone }: { room: HeaterRoom; onDone: () => void }) {
  const qc = useQueryClient()
  const [name, setName] = useState(room.name)
  const [heaters, setHeaters] = useState<Record<number, string>>({})
  const save = useMutation({
    mutationFn: async () => {
      const to = name.trim()
      if (room.room && to && to !== room.room.name)
        await api.updateRoom(room.room.id, {
          name: to,
          position: room.room.position,
        })
      for (const d of room.heaters) {
        const typed = heaters[d.id]?.trim()
        // Emptied: the name its hardware gives again.
        if (typed !== undefined && typed !== d.name)
          await api.updateDevice(d.id, { name: typed || null })
      }
    },
    onSuccess: () => {
      toast.success(t("Pièce mise à jour"))
      onDone()
    },
    onError: (e) => toast.error(errorText(e)),
    onSettled: () => {
      qc.invalidateQueries({ queryKey: ["rooms"] })
      qc.invalidateQueries({ queryKey: ["devices"] })
    },
  })
  return (
    <form
      className="grid gap-4"
      onSubmit={(e) => {
        e.preventDefault()
        save.mutate()
      }}
    >
      {room.room && (
        <div className="grid gap-2">
          <Label htmlFor="room-name">{t("Nom de la pièce")}</Label>
          <Input
            id="room-name"
            value={name}
            maxLength={60}
            required
            onChange={(e) => setName(e.target.value)}
          />
        </div>
      )}
      {room.heaters.map((d, i) => (
        <div key={d.id} className="grid gap-2">
          <Label htmlFor={`heater-${d.id}`}>
            {room.heaters.length > 1
              ? t("Nom du radiateur {n}", { n: i + 1 })
              : t("Nom du radiateur")}
          </Label>
          <Input
            id={`heater-${d.id}`}
            value={heaters[d.id] ?? d.name}
            maxLength={60}
            onChange={(e) =>
              setHeaters((h) => ({ ...h, [d.id]: e.target.value }))
            }
          />
        </div>
      ))}
      <DialogFooter>
        <Button type="submit" disabled={save.isPending}>
          {t("Enregistrer")}
        </Button>
      </DialogFooter>
    </form>
  )
}

/** « Personnaliser » of the page of a room, as on the page of a zone (administrators). */
export function EditHeaterRoom({ room }: { room: HeaterRoom }) {
  const [open, setOpen] = useState(false)
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger asChild>
        <Button variant="outline" size="sm">
          <Pencil /> {t("Personnaliser")}
        </Button>
      </DialogTrigger>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t("Personnaliser la pièce")}</DialogTitle>
          <DialogDescription>
            {t(
              "Le nom de la pièce change partout où elle apparaît. L'ordre et l'icône des pièces se règlent dans Réglages › Pièces."
            )}
          </DialogDescription>
        </DialogHeader>
        <EditForm room={room} onDone={() => setOpen(false)} />
      </DialogContent>
    </Dialog>
  )
}
