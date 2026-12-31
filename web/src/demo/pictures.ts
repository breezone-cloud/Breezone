// The pictures of the demonstration, drawn here: nobody's home, no file to load.

const night = () => {
  const h = new Date().getHours()
  return h < 7 || h >= 20
}

const svg = (w: number, h: number, inside: string) =>
  `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}">${inside}</svg>`

/** What a camera of the demonstration sees: the entrance, or the garden. */
export function cameraPicture(where: "door" | "garden") {
  const dark = night()
  const sky = dark ? ["#0b1220", "#1d2a44"] : ["#8fc3ee", "#dcecf8"]
  const grass = dark ? "#1b3327" : "#7fae6b"
  const wall = dark ? "#39415a" : "#efe6d8"
  const tree = (x: number, y: number, r: number) =>
    `<rect x="${x - r / 8}" y="${y}" width="${r / 4}" height="${r}" fill="${dark ? "#2a2320" : "#7a5a3e"}"/><circle cx="${x}" cy="${y - r / 3}" r="${r}" fill="${dark ? "#203c2f" : "#4f8a58"}"/>`
  const scene =
    where === "door"
      ? `<rect x="0" y="120" width="250" height="240" fill="${wall}"/><rect x="90" y="190" width="80" height="170" rx="3" fill="#4a68b8"/><circle cx="158" cy="280" r="4" fill="#e9edf8"/><rect x="190" y="200" width="40" height="55" fill="${dark ? "#ffd995" : "#9fc4dd"}"/><path d="M250 360 L640 300 L640 360Z" fill="${dark ? "#30343f" : "#c9c4ba"}"/>${tree(470, 250, 55)}${tree(575, 262, 38)}`
      : `<rect x="0" y="300" width="640" height="60" fill="${dark ? "#30343f" : "#c9a57c"}"/><rect x="330" y="225" width="220" height="50" rx="8" fill="${dark ? "#1f4a66" : "#58b6d8"}"/>${tree(90, 230, 60)}${tree(205, 215, 36)}<rect x="60" y="292" width="120" height="12" rx="4" fill="#e9edf8"/>`
  return svg(
    640,
    360,
    `<defs><linearGradient id="s" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${sky[0]}"/><stop offset="1" stop-color="${sky[1]}"/></linearGradient></defs><rect width="640" height="360" fill="url(#s)"/><rect y="200" width="640" height="160" fill="${grass}"/>${scene}`
  )
}

/** The cover of an invented album: two discs over a colour. */
export function cover(hue: number) {
  const c = (l: number, shift = 0) => `hsl(${(hue + shift) % 360} 60% ${l}%)`
  return `data:image/svg+xml,${encodeURIComponent(
    svg(
      300,
      300,
      `<rect width="300" height="300" fill="${c(24)}"/><circle cx="${90 + (hue % 90)}" cy="120" r="95" fill="${c(58, 30)}"/><circle cx="195" cy="${170 + (hue % 40)}" r="70" fill="${c(72, 70)}" opacity=".8"/>`
    )
  )}`
}
