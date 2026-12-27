// A real git server on this computer, over HTTPS.
import { execFileSync, spawn } from "node:child_process";
import { readFileSync } from "node:fs";
import { createServer } from "node:https";
import { join, resolve } from "node:path";

import { home } from "./harness.mjs";

export const git = (folder, ...args) =>
  execFileSync("git", ["-c", "user.name=T", "-c", "user.email=t@example.test", ...args], { cwd: folder, encoding: "utf8" });
const GIT_FOLDER = execFileSync("git", ["--exec-path"], { encoding: "utf8" }).trim();

/** Makes a certificate for this computer, for tests only. Returns the paths of its files. */
export function certificate() {
  const [key, cert] = [join(home, "key.pem"), join(home, "cert.pem")];
  const openssl = resolve(GIT_FOLDER, "../../bin/openssl.exe");
  execFileSync(openssl, ["req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2", "-subj", "/CN=localhost",
    "-addext", "subjectAltName=DNS:localhost", "-keyout", key, "-out", cert],
    { stdio: "ignore", env: { ...process.env, OPENSSL_CONF: resolve(GIT_FOLDER, "../../etc/ssl/openssl.cnf") } });
  return { key, cert };
}

/** Serves the repositories in `root`, and counts what it is asked. */
export async function serve(root) {
  const { key, cert } = certificate();
  const asked = [];
  const server = createServer({ key: readFileSync(key), cert: readFileSync(cert) }, (request, response) => {
    const url = new URL(request.url, "https://localhost");
    asked.push(url.pathname);
    if (url.pathname.startsWith("/private")) {
      response.writeHead(401, { "WWW-Authenticate": 'Basic realm="x"' }).end();
      return;
    }
    const child = spawn(join(GIT_FOLDER, "git-http-backend.exe"), [], {
      env: {
        ...process.env, GIT_PROJECT_ROOT: root, GIT_HTTP_EXPORT_ALL: "1", PATH_INFO: url.pathname,
        QUERY_STRING: url.search.slice(1), REQUEST_METHOD: request.method,
        CONTENT_TYPE: request.headers["content-type"] ?? "",
        HTTP_CONTENT_ENCODING: request.headers["content-encoding"] ?? "",
        GIT_PROTOCOL: request.headers["git-protocol"] ?? "",
      },
      stdio: ["pipe", "pipe", "ignore"],
    });
    request.pipe(child.stdin);
    const parts = [];
    child.stdout.on("data", (part) => parts.push(part));
    child.on("close", () => {
      const reply = Buffer.concat(parts);
      const end = reply.indexOf("\r\n\r\n");
      const headers = Object.fromEntries(reply.subarray(0, end).toString().split("\r\n").map((line) => line.split(/: (.*)/)));
      const { Status: status = "200", ...rest } = headers;
      response.writeHead(Number.parseInt(status), rest).end(reply.subarray(end + 4));
    });
  });
  await new Promise((done) => server.listen(0, "127.0.0.1", done));
  // MOTH's git trusts this server, and only through a checked certificate.
  Object.assign(process.env, {
    GIT_SSL_CAINFO: cert, GIT_CONFIG_COUNT: "1", GIT_CONFIG_KEY_0: "http.sslBackend", GIT_CONFIG_VALUE_0: "openssl",
  });
  return { asked, server, address: `https://localhost:${server.address().port}` };
}
