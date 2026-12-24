/** Where Google sends the code: the address its guide gives, declared in the OAuth client. */
const REDIRECT = "https://www.google.com"

/** Where to let Breezone reach the thermostats, once the project and the client id are typed. */
export function nestAuthorizeUrl(
  values: Record<string, string>
): string | null {
  const id = values.client_id?.trim()
  const project = values.project_id?.trim()
  if (!id || !project) return null
  const query = new URLSearchParams({
    redirect_uri: REDIRECT,
    access_type: "offline",
    prompt: "consent",
    client_id: id,
    response_type: "code",
    scope: "https://www.googleapis.com/auth/sdm.service",
  })
  return `https://nestservices.google.com/partnerconnections/${encodeURIComponent(project)}/auth?${query}`
}
