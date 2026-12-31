import { defineConfig, mergeConfig } from "vitest/config"
import vite from "./vite.config.ts"

export default defineConfig((env) =>
  mergeConfig(
    vite(env),
    defineConfig({
      test: {
        environment: "jsdom",
        include: ["src/**/*.test.ts"],
        setupFiles: ["src/test-setup.ts"],
      },
    })
  )
)
