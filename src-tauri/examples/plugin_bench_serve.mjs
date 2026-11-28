// Serves plugin files for the plugin bench (examples/plugin_bench.rs) like the app's
// deckplugin:// scheme: /<plugin uuid>/<file>?dl=<connect json>, where HTML pages get the
// connectElgatoStreamDeckSocket(...) call injected (same script as sdk_host/protocol.rs).
// A Node server is used because headless Edge reset connections to a hand-written one.
//
//   node plugin_bench_serve.mjs <plugins dir>   → prints "port <n>"
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { extname, join, normalize, sep } from "node:path";

const root = process.argv[2];
const MIME = {
  ".html": "text/html; charset=utf-8",
  ".htm": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".mjs": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".json": "application/json",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".jpg": "image/jpeg",
  ".jpeg": "image/jpeg",
  ".gif": "image/gif",
  ".webp": "image/webp",
  ".woff": "font/woff",
  ".woff2": "font/woff2",
  ".ttf": "font/ttf",
};

function inject(html, connect) {
  const script =
    `<script>(function(){var p=JSON.parse(${JSON.stringify(connect)});var tries=0;` +
    `function go(){if(typeof window.connectElgatoStreamDeckSocket==="function"){` +
    `window.connectElgatoStreamDeckSocket(p.port,p.uuid,p.event,p.info,p.actionInfo);}` +
    `else if(tries++<200){setTimeout(go,50);}}if(document.readyState==="complete")go();` +
    `else window.addEventListener("load",go);})();</script>`;
  const i = html.toLowerCase().lastIndexOf("</body>");
  return i < 0 ? html + script : html.slice(0, i) + script + html.slice(i);
}

const server = createServer(async (req, res) => {
  const url = new URL(req.url, "http://x");
  const [, plugin, ...rest] = url.pathname.split("/").map(decodeURIComponent);
  const base = join(root, `${plugin}.sdPlugin`);
  const file = normalize(join(base, ...rest));
  if (!plugin || !file.startsWith(base + sep)) {
    res.writeHead(404).end();
    return;
  }
  try {
    let body = await readFile(file);
    const type = MIME[extname(file).toLowerCase()] ?? "application/octet-stream";
    const dl = url.searchParams.get("dl");
    if (type.startsWith("text/html") && dl) body = Buffer.from(inject(body.toString("utf8"), dl));
    res.writeHead(200, { "Content-Type": type, "Access-Control-Allow-Origin": "*" }).end(body);
  } catch {
    res.writeHead(404).end();
  }
});
server.listen(0, "127.0.0.1", () => console.log(`port ${server.address().port}`));
