/** Below this share of its size, a text would be hard to read: it goes on two lines instead. */
export const SMALLEST = 0.75

/** The share of its size at which a text `needed` pixels wide holds in `room`, and if it wraps. */
export function fitScale(needed: number, room: number) {
  if (room <= 0 || needed <= room) return { scale: 1, wrap: false }
  // A hair less, for the rounding of the letters.
  const scale = (room / needed) * 0.985
  return scale >= SMALLEST
    ? { scale, wrap: false }
    : { scale: SMALLEST, wrap: true }
}
