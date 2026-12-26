import http.server, sys
class H(http.server.SimpleHTTPRequestHandler):
    def end_headers(s): s.send_header('Cache-Control', 'no-store'); super().end_headers()
    def log_message(s, *a): pass
    def do_POST(s):
        b = s.rfile.read(int(s.headers['Content-Length'])); open(sys.argv[1], 'ab').write(b + b'\n'); s.send_response(200); s.end_headers()
http.server.ThreadingHTTPServer(('127.0.0.1', 8099), H).serve_forever()
