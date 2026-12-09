"""Servidor auxiliar de laboratório. Não exponha à Internet."""
import argparse
import html
import os
import re
import shutil
import tempfile
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import urlsplit, unquote, quote

parser = argparse.ArgumentParser()
parser.add_argument('--port', type=int, default=9001)
parser.add_argument('--id', default='A')
parser.add_argument('--root', type=Path, default=Path('storage'))
parser.add_argument('--delay-ms', type=int, default=0)
args = parser.parse_args()
root = args.root.resolve()
root.mkdir(parents=True, exist_ok=True)

class Handler(BaseHTTPRequestHandler):
    protocol_version = 'HTTP/1.1'
    disable_nagle_algorithm = True
    def respond(self, status, length, content_type='application/octet-stream'):
        self.send_response(status)
        self.send_header('Content-Length', str(length))
        self.send_header('Content-Type', content_type)
        self.send_header('X-Upstream-Id', args.id)
        # Erros de PUT e GET/HEAD com corpo podem deixar bytes de entrada pendentes.
        if (self.command == 'PUT' and status >= 400
                or self.command in ('GET', 'HEAD') and (
                    self.headers.get('Transfer-Encoding')
                    or self.headers.get_all('Content-Length', ['0']) != ['0'])):
            self.close_connection = True
        if self.close_connection:
            self.send_header('Connection', 'close')
        self.end_headers()
    def path_for_file(self):
        path = unquote(urlsplit(self.path).path)
        if not path.startswith('/files/'):
            return None
        name = path[len('/files/'):]
        if not re.fullmatch(r'[A-Za-z0-9_.-]+', name) or name in ('.', '..'):
            return None
        target = root / name
        return target if not target.is_symlink() else None
    def get(self, body):
        path = urlsplit(self.path).path
        if path != '/health':
            time.sleep(args.delay_ms / 1000)
        if path in ('/', '/health'):
            if path == '/health':
                data = b'OK\n'; mime = 'text/plain'
            else:
                links = ''.join(f'<li><a href="/files/{quote(f.name)}">{html.escape(f.name)}</a></li>' for f in sorted(root.iterdir()) if f.is_file() and not f.name.startswith('.upload-'))
                data = f'<!doctype html><meta charset="utf-8"><h1>Upstream {html.escape(args.id)}</h1><ul>{links}</ul>'.encode(); mime = 'text/html; charset=utf-8'
            self.respond(200, len(data), mime)
            if body: self.wfile.write(data)
            return
        target = self.path_for_file()
        if not target or not target.is_file():
            self.respond(404, 0); return
        try:
            with target.open('rb') as f:
                self.respond(200, os.fstat(f.fileno()).st_size)
                if body: shutil.copyfileobj(f, self.wfile, 64 * 1024)
        except (BrokenPipeError, ConnectionResetError):
            pass
    def do_GET(self): self.get(True)
    def do_HEAD(self): self.get(False)
    def do_PUT(self):
        target = self.path_for_file()
        if target is None: self.respond(400, 0); return
        lengths = self.headers.get_all('Content-Length', [])
        if self.headers.get('Transfer-Encoding') or len(lengths) != 1 or not re.fullmatch(r'[0-9]+', lengths[0]):
            self.respond(400, 0); return
        remaining = int(lengths[0])
        if remaining > 4 * 1024**3: self.respond(413, 0); return
        temp = None
        try:
            with tempfile.NamedTemporaryFile(dir=root, prefix='.upload-', delete=False) as f:
                temp = Path(f.name)
                while remaining:
                    chunk = self.rfile.read(min(remaining, 64 * 1024))
                    if not chunk: self.respond(400, 0); return
                    f.write(chunk); remaining -= len(chunk)
            os.replace(temp, target)
            self.respond(201, 0)
        except (BrokenPipeError, ConnectionResetError):
            pass
        finally:
            if temp: temp.unlink(missing_ok=True)

if __name__ == '__main__':
    ThreadingHTTPServer(('0.0.0.0', args.port), Handler).serve_forever()
