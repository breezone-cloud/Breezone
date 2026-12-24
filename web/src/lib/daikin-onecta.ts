/** Daikin refuses localhost: an address nobody can have, whose page does not need to show. */
export const DAIKIN_REDIRECT = "https://192.0.2.1/breezone"

/** Where to give Breezone the right to reach an Onecta account, once the client id is typed. */
export function daikinAuthorizeUrl(
  values: Record<string, string>
): string | null {
  const id = values.client_id?.trim()
  if (!id) return null
  const query = new URLSearchParams({
    response_type: "code",
    client_id: id,
    redirect_uri: values.redirect_uri?.trim() || DAIKIN_REDIRECT,
    scope: "openid onecta:basic.integration offline_access",
  })
  return `https://idp.onecta.daikineurope.com/v1/oidc/authorize?${query}`
}
