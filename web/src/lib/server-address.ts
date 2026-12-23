/** The address as typed, ready to be kept: `maison.example.org/` → `https://maison.example.org`. */
export function fullAddress(typed: string): string {
  const url = typed.trim().replace(/\/+$/, "")
  return !url || url.includes("://") ? url : `https://${url}`
}

/** An address only this computer reaches. */
export function localOnly(server: string): boolean {
  try {
    const host = new URL(server).hostname
    return host === "localhost" || host.startsWith("127.") || host === "[::1]"
  } catch {
    return true
  }
}

/**
 * The address a phone is given: the public one, else the one this page is open at, else (open on the
 * server itself) the one of the local network.
 */
export function phoneAddress(
  known: { public_url?: string | null; lan_url?: string | null },
  page: string
): string {
  return known.public_url || (localOnly(page) && known.lan_url) || page
}
