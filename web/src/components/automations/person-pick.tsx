import { useQuery } from "@tanstack/react-query"
import { api } from "@/lib/api"
import { t } from "@/lib/i18n"
import { Pick } from "./fields"

/** Anyone, or someone who tells whether they are home. */
export function PersonPick({
  user,
  onChange,
}: {
  user: string | undefined
  onChange: (user: string | undefined) => void
}) {
  const presence = useQuery({ queryKey: ["presence"], queryFn: api.presence })
  const names = new Set((presence.data?.people ?? []).map((p) => p.username))
  // The one chosen stays shown, even when they no longer tell it.
  if (user) names.add(user)
  if (names.size === 0) return null
  return (
    <Pick
      value={user === undefined ? "" : `@${user}`}
      onChange={(v) => onChange(v === "" ? undefined : v.slice(1))}
      options={[
        ["", t("N'importe qui")],
        ...[...names].map((n): [string, string] => [`@${n}`, n]),
      ]}
      className="w-full lg:w-44"
    />
  )
}
