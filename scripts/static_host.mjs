#!/usr/bin/env node
/*
 * Minimal static host for the BikeCraft demo bundle.
 *
 * It intentionally has no API: it only serves files and sets the MIME types and
 * browser headers the ES module Worker and the WebAssembly engine require.
 * Node.js 18+ is enough; no npm dependencies.
 *
 * Usage:
 *   node serve-static.mjs [--port 8769] [--host 127.0.0.1] [--root .]
 */
import { createServer } from "node:http";
import { readFile, stat } from "node:fs/promises";
import { dirname, extname, join, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";

const argv = process.argv.slice(2);
function option(name, fallback) {
  const index = argv.indexOf(`--${name}`);
  if (index === -1) return fallback;
  const value = argv[index + 1];
  if (value === undefined || value.startsWith("--")) {
    console.error(`Missing value for --${name}`);
    process.exit(2);
  }
  return value;
}

const scriptDirectory = dirname(fileURLToPath(import.meta.url));
const root = resolve(option("root", scriptDirectory));
const host = option("host", process.env.HOST ?? "127.0.0.1");
const port = Number(option("port", process.env.PORT ?? "8769"));
if (!Number.isInteger(port) || port < 0 || port > 65535) {
  console.error("Invalid --port; expected 0..65535");
  process.exit(2);
}

const TYPES = new Map([
  [".html", "text/html; charset=utf-8"],
  [".js", "text/javascript; charset=utf-8"],
  [".mjs", "text/javascript; charset=utf-8"],
  [".css", "text/css; charset=utf-8"],
  [".json", "application/json; charset=utf-8"],
  [".wasm", "application/wasm"],
  [".svg", "image/svg+xml"],
  [".png", "image/png"],
  [".jpg", "image/jpeg"],
  [".jpeg", "image/jpeg"],
  [".webp", "image/webp"],
  [".ico", "image/x-icon"],
  [".woff", "font/woff"],
  [".woff2", "font/woff2"],
  [".ttf", "font/ttf"],
  [".txt", "text/plain; charset=utf-8"],
  [".map", "application/json; charset=utf-8"],
]);

// The engine runs in a module Worker and compiles WebAssembly, so the page
// needs 'wasm-unsafe-eval' and worker-src 'self'. Everything else stays local.
const CSP = [
  "default-src 'self'",
  "script-src 'self' 'wasm-unsafe-eval'",
  "style-src 'self' 'unsafe-inline'",
  "worker-src 'self'",
  "img-src 'self' data: blob:",
  "connect-src 'self'",
  "font-src 'self'",
  "object-src 'none'",
  "base-uri 'none'",
  "frame-ancestors 'none'",
].join("; ");

function headersFor(type, length) {
  return {
    "Content-Type": type,
    "Content-Length": String(length),
    "Cache-Control": "no-cache",
    "X-Content-Type-Options": "nosniff",
    "X-Frame-Options": "DENY",
    "Referrer-Policy": "no-referrer",
    "Cross-Origin-Resource-Policy": "same-origin",
    "Permissions-Policy": "camera=(), microphone=(), geolocation=()",
    "Content-Security-Policy": CSP,
  };
}

function sendText(response, status, message) {
  const body = Buffer.from(`${message}\n`, "utf8");
  response.writeHead(status, headersFor("text/plain; charset=utf-8", body.length));
  response.end(body);
}

async function resolveFile(url) {
  let pathname;
  try {
    pathname = decodeURIComponent(new URL(url, "http://localhost").pathname);
  } catch {
    return { status: 400 };
  }
  if (pathname.includes("\0")) return { status: 400 };
  const target = resolve(root, `.${pathname}`);
  if (target !== root && !target.startsWith(`${root}${sep}`)) return { status: 403 };
  let info;
  try {
    info = await stat(target);
  } catch {
    return { status: 404 };
  }
  if (info.isDirectory()) {
    const index = join(target, "index.html");
    try {
      info = await stat(index);
    } catch {
      return { status: 404 };
    }
    if (!info.isFile()) return { status: 404 };
    return { status: 200, file: index, size: info.size };
  }
  if (!info.isFile()) return { status: 404 };
  return { status: 200, file: target, size: info.size };
}

const server = createServer(async (request, response) => {
  if (!["GET", "HEAD"].includes(request.method ?? "GET")) {
    response.setHeader("Allow", "GET, HEAD");
    sendText(response, 405, "Method not allowed");
    return;
  }
  const resolved = await resolveFile(request.url ?? "/");
  if (resolved.status !== 200) {
    sendText(response, resolved.status, resolved.status === 404 ? "Not found" : "Request rejected");
    return;
  }
  let data;
  try {
    data = await readFile(resolved.file);
  } catch {
    sendText(response, 404, "Not found");
    return;
  }
  const type = TYPES.get(extname(resolved.file).toLowerCase()) ?? "application/octet-stream";
  response.writeHead(200, headersFor(type, data.length));
  response.end(request.method === "HEAD" ? undefined : data);
});

server.on("clientError", (_error, socket) => {
  socket.end("HTTP/1.1 400 Bad Request\r\nConnection: close\r\n\r\n");
});

server.listen(port, host, () => {
  const address = server.address();
  const shownHost = host === "0.0.0.0" || host === "::" ? "127.0.0.1" : host;
  console.log(`BikeCraft static demo: http://${shownHost}:${address.port}/`);
  console.log(`Serving: ${root}`);
});

for (const signal of ["SIGINT", "SIGTERM"]) {
  process.on(signal, () => server.close(() => process.exit(0)));
}
