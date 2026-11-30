#!/usr/bin/env node
/*
 * Minimal static host for the BikeCraft online bundle.
 *
 * It intentionally has no API: it only serves files and sets the MIME types and
 * browser headers the ES module Worker and the WebAssembly engine require.
 * Node.js 18+ is enough; no npm dependencies.
 *
 * When the served folder has a _headers file (the bundle does), its rules are
 * the response headers, so a local run uses the same policy as the static
 * host that publishes the bundle. Supported subset: path lines with "*"
 * wildcards and indented "Name: value" or "! Name" lines. _headers itself
 * is never served.
 *
 * Usage:
 *   node serve-static.mjs [--port 8769] [--host 127.0.0.1] [--root .] [--log-requests]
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

const logRequests = argv.includes("--log-requests");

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
  "form-action 'self'",
].join("; ");

const DEFAULT_HEADERS = {
  "Cache-Control": "no-cache",
  "X-Content-Type-Options": "nosniff",
  "X-Frame-Options": "DENY",
  "Referrer-Policy": "no-referrer",
  "Cross-Origin-Resource-Policy": "same-origin",
  "Permissions-Policy": "camera=(), microphone=(), geolocation=()",
  "Content-Security-Policy": CSP,
};

async function loadHeaderRules() {
  let text;
  try {
    text = await readFile(join(root, "_headers"), "utf8");
  } catch {
    return null;
  }
  const rules = [];
  for (const line of text.split(/\r?\n/)) {
    if (!line.trim() || line.trim().startsWith("#")) continue;
    if (!/^\s/.test(line)) {
      const pattern = line.trim();
      if (!pattern.startsWith("/")) {
        console.error(`Unsupported _headers path: ${pattern}`);
        process.exit(2);
      }
      const source = pattern.split("*").map((part) => part.replace(/[.+?^${}()|[\]\\]/g, "\\$&")).join(".*");
      rules.push({ match: new RegExp(`^${source}$`), headers: [] });
      continue;
    }
    const directive = line.trim();
    if (rules.length && directive.startsWith("! ")) {
      rules.at(-1).headers.push([directive.slice(2), null]);
      continue;
    }
    const separator = line.indexOf(":");
    if (!rules.length || separator === -1) {
      console.error(`Invalid _headers line: ${line}`);
      process.exit(2);
    }
    rules.at(-1).headers.push([line.slice(0, separator).trim(), line.slice(separator + 1).trim()]);
  }
  return rules;
}

const headerRules = await loadHeaderRules();

function headersFor(pathname, type, length) {
  const headers = { "Content-Type": type, "Content-Length": String(length) };
  if (headerRules === null) return Object.assign(headers, DEFAULT_HEADERS);
  for (const rule of headerRules) {
    if (!rule.match.test(pathname)) continue;
    for (const [name, value] of rule.headers) {
      if (value === null) delete headers[name];
      else headers[name] = Object.hasOwn(headers, name) ? `${headers[name]}, ${value}` : value;
    }
  }
  return headers;
}

function requestPathname(url) {
  try {
    return new URL(url, "http://localhost").pathname;
  } catch {
    return "/";
  }
}

function sendText(request, response, status, message) {
  const body = Buffer.from(`${message}\n`, "utf8");
  response.writeHead(status, headersFor(requestPathname(request.url ?? "/"), "text/plain; charset=utf-8", body.length));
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
  if (target === join(root, "_headers")) return { status: 404 };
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
  if (logRequests) {
    // One line per request, for tests that prove which paths reach the host.
    response.on("finish", () => console.log(`REQUEST ${request.method} ${request.url} ${response.statusCode}`));
  }
  if (!["GET", "HEAD"].includes(request.method ?? "GET")) {
    response.setHeader("Allow", "GET, HEAD");
    sendText(request, response, 405, "Method not allowed");
    return;
  }
  const resolved = await resolveFile(request.url ?? "/");
  // Match the bundle's Workers Static Assets 404-page policy, including nested URLs.
  const file = resolved.status === 404 ? join(root, "404.html") : resolved.file;
  if (!file) {
    sendText(request, response, resolved.status, "Request rejected");
    return;
  }
  let data;
  try {
    data = await readFile(file);
  } catch {
    sendText(request, response, 404, "Not found");
    return;
  }
  const type = TYPES.get(extname(file).toLowerCase()) ?? "application/octet-stream";
  response.writeHead(resolved.status, headersFor(requestPathname(request.url ?? "/"), type, data.length));
  response.end(request.method === "HEAD" ? undefined : data);
});

server.on("clientError", (_error, socket) => {
  socket.end("HTTP/1.1 400 Bad Request\r\nConnection: close\r\n\r\n");
});

server.listen(port, host, () => {
  const address = server.address();
  const shownHost = host === "0.0.0.0" || host === "::" ? "127.0.0.1" : host;
  console.log(`BikeCraft online: http://${shownHost}:${address.port}/`);
  console.log(`Serving: ${root}`);
});

for (const signal of ["SIGINT", "SIGTERM"]) {
  process.on(signal, () => server.close(() => process.exit(0)));
}
