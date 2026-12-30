#!/usr/bin/env python3
"""
TaxCraft Local HTTPS Server (TLS 1.2/1.3, Zero External Dependencies)
Generates a local ECDSA P-256 TLS certificate with SANs (localhost, 127.0.0.1, ::1)
into web/certs/ (gitignored) and serves the client-side WASM app over HTTPS.
"""

import http.server
import os
import pathlib
import socketserver
import ssl
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
DIST_DIR = ROOT / "web" / "dist"
CERTS_DIR = ROOT / "web" / "certs"
CERT_FILE = CERTS_DIR / "localhost.crt"
KEY_FILE = CERTS_DIR / "localhost.key"
PORT = int(os.environ.get("TAXCRAFT_HTTPS_PORT", "8443"))
HOST = os.environ.get("TAXCRAFT_HTTPS_HOST", "127.0.0.1")


def ensure_tls_cert() -> None:
    CERTS_DIR.mkdir(parents=True, exist_ok=True)
    if CERT_FILE.exists() and KEY_FILE.exists():
        return
    print(f"==> Generating local ECDSA P-256 TLS certificate in {CERTS_DIR} ...")
    subprocess.run(
        [
            "openssl",
            "req",
            "-x509",
            "-newkey",
            "ec",
            "-pkeyopt",
            "ec_paramgen_curve:prime256v1",
            "-keyout",
            str(KEY_FILE),
            "-out",
            str(CERT_FILE),
            "-days",
            "365",
            "-nodes",
            "-subj",
            "/CN=localhost/O=TaxCraft Local Dev",
            "-addext",
            "subjectAltName=DNS:localhost,IP:127.0.0.1,IP:::1",
        ],
        check=True,
    )
    os.chmod(KEY_FILE, 0o600)


class TaxCraftHandler(http.server.SimpleHTTPRequestHandler):
    extensions_map = {
        **http.server.SimpleHTTPRequestHandler.extensions_map,
        ".wasm": "application/wasm",
        ".js": "application/javascript; charset=utf-8",
        ".svg": "image/svg+xml",
        ".json": "application/manifest+json; charset=utf-8",
    }

    def __init__(self, *args, **kwargs):
        super().__init__(*args, directory=str(DIST_DIR), **kwargs)

    def end_headers(self):
        self.send_header("Strict-Transport-Security", "max-age=63072000; includeSubDomains")
        self.send_header("X-Content-Type-Options", "nosniff")
        self.send_header("X-Frame-Options", "DENY")
        self.send_header("Referrer-Policy", "no-referrer")
        self.send_header(
            "Content-Security-Policy",
            "default-src 'self'; script-src 'self' 'unsafe-inline' 'wasm-unsafe-eval'; "
            "style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; "
            "connect-src 'self'; object-src 'none'; base-uri 'self'; frame-ancestors 'none'",
        )
        super().end_headers()


class ThreadingHTTPServer(socketserver.ThreadingMixIn, http.server.HTTPServer):
    daemon_threads = True
    allow_reuse_address = True


def main() -> None:
    if not (DIST_DIR / "index.html").exists():
        print(f"ERROR: {DIST_DIR / 'index.html'} not found. Run ./web/build-web.sh first.", file=sys.stderr)
        sys.exit(1)

    ensure_tls_cert()
    httpd = ThreadingHTTPServer((HOST, PORT), TaxCraftHandler)
    ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    ctx.minimum_version = ssl.TLSVersion.TLSv1_2
    ctx.load_cert_chain(certfile=str(CERT_FILE), keyfile=str(KEY_FILE))
    httpd.socket = ctx.wrap_socket(httpd.socket, server_side=True)

    print(f"TaxCraft HTTPS WebApp listening on https://localhost:{PORT} (TLS cert: {CERT_FILE})")
    print("Zero-cloud privacy: all tax calculations, PDFs, and Argon2id/AES-256-GCM vaults run 100% in your browser WASM.")
    try:
        httpd.serve_forever()
    except KeyboardInterrupt:
        print("\nShutting down TaxCraft HTTPS server.")


if __name__ == "__main__":
    main()
