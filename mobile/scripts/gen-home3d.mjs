// Makes what the app draws the 3D home with, into composeResources/files/home3d: the compiled
// materials (*.filamat) and the models of the devices (devices.glb, taken from the web).
//
//   MATC=/path/to/matc node mobile/scripts/gen-home3d.mjs
//
// matc comes with the release of Filament the app uses (filament-kmp 0.12 wraps Filament 1.82.0):
// https://github.com/google/filament/releases. Another version makes files the app cannot read.
// Without MATC, only the models are made. Needs `npm ci` in web/.
import { execFileSync } from "node:child_process"
import { mkdirSync, statSync } from "node:fs"
import { dirname, join } from "node:path"
import { fileURLToPath } from "node:url"

const here = dirname(fileURLToPath(import.meta.url))
const out = join(here, "../shared/src/commonMain/composeResources/files/home3d")
mkdirSync(out, { recursive: true })

const SURFACES = [
  { name: "matter", kind: 0, blending: "opaque", both: false },
  { name: "cut", kind: 1, blending: "masked", both: true },
  { name: "picture", kind: 2, blending: "masked", both: true },
  { name: "glass", kind: 3, blending: "fade", both: true },
]
const COLOR = "{ type : float4, name : color }"
const PICTURE = `${COLOR}, { type : sampler2d, name : picture }`

const { MATC } = process.env
if (MATC) {
  const matc = (name, source, more = []) => {
    const file = join(out, `${name}.filamat`)
    const apis = ["-a", "opengl", "-a", "vulkan", "-a", "metal"]
    const without = "skinning,vsm,fog,ssr,stereo,motionVectors"
    execFileSync(MATC, ["-p", "mobile", ...apis, "-S", "-V", without, ...more, "-o", file, join(here, "home3d", source)], {
      stdio: "inherit",
    })
    console.log(`${name}.filamat: ${Math.round(statSync(file).size / 1024)} KB`)
  }
  for (const s of SURFACES)
    matc(s.name, "surface.mat", [
      `-DKIND=${s.kind}`,
      `-TNAME=${s.name}`,
      `-TBLENDING=${s.blending}`,
      `-TBOTH=${s.both}`,
      `-TCOLOR=${s.kind === 2 ? PICTURE : COLOR}`,
    ])
  for (const name of ["halo", "spot", "air", "drop"]) matc(name, `${name}.mat`)
}

execFileSync("node", [join(here, "../../web/scripts/home3d-devices.mjs"), join(out, "devices.glb")], { stdio: "inherit" })
