import { defineConfig } from "@playwright/test";
export default defineConfig({
  use: { channel: "chrome", baseURL: "http://127.0.0.1:8124" },
  webServer: {
    command: "python3 -m http.server 8124 --bind 127.0.0.1 --directory out",
    url: "http://127.0.0.1:8124",
    reuseExistingServer: !process.env.CI,
    stdout: "ignore",
    stderr: "ignore",
  },
});
