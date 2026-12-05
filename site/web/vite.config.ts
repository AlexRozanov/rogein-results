import { defineConfig, type Plugin } from "vite";
import vue from "@vitejs/plugin-vue";

function telegramPreview(): Plugin {
  return {
    name: "telegram-preview",
    configureServer(server) {
      server.middlewares.use((req, res, next) => {
        const ua = String(req.headers["user-agent"] || "");
        if (!/TelegramBot|WhatsApp|facebookexternalhit|Facebot|Twitterbot|VKShare|Slackbot|Discordbot/i.test(ua)) {
          next();
          return;
        }
        const path = (req.url || "/").split("?")[0];
        if (
          path.startsWith("/api") ||
          path.startsWith("/media") ||
          path.startsWith("/@") ||
          path.startsWith("/src") ||
          path.startsWith("/node_modules") ||
          path.includes(".")
        ) {
          next();
          return;
        }
        const target = `http://127.0.0.1:18790/api/preview${path === "/" ? "" : path}`;
        fetch(target)
          .then(async (response) => {
            const body = Buffer.from(await response.arrayBuffer());
            res.statusCode = response.status;
            res.setHeader("content-type", response.headers.get("content-type") || "text/html; charset=utf-8");
            res.end(body);
          })
          .catch(() => next());
      });
    },
  };
}

export default defineConfig({
  plugins: [telegramPreview(), vue()],
  server: {
    port: 5174,
    proxy: {
      "/api": {
        target: "http://127.0.0.1:18790",
        changeOrigin: true,
      },
      "/media": "http://127.0.0.1:18790",
    },
  },
});
