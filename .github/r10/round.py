"""round.py firefox|chrome PLAN: opens each page of the plan in a browser with a new profile, and keeps what probe.js reports."""
import gzip, http.server, json, os, shutil, signal, subprocess, sys, tempfile, threading, time

browser, plan = sys.argv[1:3]
here = os.path.dirname(os.path.abspath(__file__))
TYPES = {".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm", ".json": "application/json"}
packed, got, done = {}, [], threading.Event()
PACE = 1e6  # bytes a second, as over a middling line

for build in ("r9", "r10"):
    for package in ("vau", "culture"):
        page = f"site/{build}/{package}/index.html"
        html = open(page).read()
        at = html.index('<script type="module">')
        shutil.copy(f"{here}/probe.js", f"site/{build}/{package}/probe.js")
        open(page, "w").write(html[:at] + '<style>#game { width: 160px !important; height: 100px !important }</style><script src="./probe.js"></script>\n' + html[at:])
    shutil.copy("web/programs.json", f"site/{build}/programs.json")


class Site(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *a):
        pass

    def do_GET(self):
        path = self.path.split("?")[0]
        path = "site" + (path + "index.html" if path.endswith("/") else path)
        if ".." in path or not os.path.isfile(path):
            self.send_response(404); self.send_header("Content-Length", "0"); self.end_headers(); return
        if path not in packed:
            packed[path] = gzip.compress(open(path, "rb").read(), 6)
        body = packed[path]
        time.sleep(0.05)
        self.send_response(200)
        self.send_header("Content-Type", TYPES.get(os.path.splitext(path)[1], "application/octet-stream"))
        self.send_header("Content-Encoding", "gzip")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        for i in range(0, len(body), 16384):
            self.wfile.write(body[i:i + 16384]); time.sleep(16384 / PACE)

    def do_POST(self):
        got.append(json.loads(self.rfile.read(int(self.headers["Content-Length"])))); done.set()
        self.send_response(200); self.send_header("Content-Length", "0"); self.end_headers()


server = http.server.ThreadingHTTPServer(("127.0.0.1", 8123), Site)
threading.Thread(target=server.serve_forever, daemon=True).start()

PREFS = """user_pref("media.autoplay.default", 0);
user_pref("media.autoplay.blocking_policy", 0);
user_pref("browser.shell.checkDefaultBrowser", false);
user_pref("datareporting.policy.dataSubmissionEnabled", false);
user_pref("browser.aboutwelcome.enabled", false);
user_pref("webgl.force-enabled", true);
"""


def visit(url, limit):
    profile = tempfile.mkdtemp()
    if browser == "firefox":
        open(profile + "/user.js", "w").write(PREFS)
        argv = ["firefox", "--no-remote", "--profile", profile, url]
    else:
        argv = ["google-chrome", f"--user-data-dir={profile}", "--no-first-run", "--no-default-browser-check", "--no-sandbox",
                "--autoplay-policy=no-user-gesture-required", "--enable-unsafe-swiftshader", "--window-size=1280,800", url]
    done.clear(); n = len(got)
    p = subprocess.Popen(argv, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
    done.wait(limit)
    os.killpg(p.pid, signal.SIGKILL); p.wait(); time.sleep(1); shutil.rmtree(profile, ignore_errors=True)
    return got[-1] if len(got) > n else {"timeout": url}


def show(r):
    if "timeout" in r:
        return "NO ANSWER " + r["timeout"]
    line = f"{r['tag']:28} heard {r['heard']} ms, words {r['words']}, wasm {r['wasm']}, {r['game']} {r['why'] or ''}"
    if r["secs"] and r["heard"] is not None:
        sound = {int(k): v for k, v in r["work"].get("1", {}).items()}
        tens = lambda d: [round(sum(d.get(i, 0) for i in range(a, a + 10)) / 10) for a in range(0, r["secs"] // 10 * 10, 10)]
        pics = {int(k): v for k, v in r["pics"].items()}
        line += f" | holes {len(r['holes'])} = {sum(h[1] for h in r['holes'])} ms | sound ms/s mean {round(sum(sound.values()) / r['secs'])} dearest ten {max(tens(sound))} | fewest pictures {min(tens(pics))}"
        line += f" | dB {round(min(r['db'][1:-1]))}..{round(max(r['db'][1:-1]))}"
    return line + (f" | OOPS {r['oops'][:3]}" if r["oops"] else "")


song = lambda b, g, n, tag, secs, nexts=0: (f"/{b}/vau/?--genre&{g}&--seed&{n}#{tag}-{b},{secs},{nexts}", secs)
piece = lambda b, name, secs: (f"/{b}/culture/?{name}#{name}-{b},{secs},0", secs)
both = lambda f, flip: [f(b) for b in (("r10", "r9") if flip else ("r9", "r10"))]
PLANS = {
    "phonk3": sum((both(lambda b: song(b, "trap", 3, "phonk3", 129), i % 2) for i in range(3)), []),
    "cold": sum((both(lambda b: song(b, g, n, f"cold-{g}{n}", 0), i % 2) for i in range(4) for g, n in (("thall", 84), ("trap", 3))), []),
    "next": sum((both(lambda b: song(b, g, n, f"next-{g}{n}", 72, 5), i % 2) for i, (g, n) in enumerate((("trap", 3), ("dubstep", 10), ("living", 97)))), []),
    "culture": sum((both(lambda b: piece(b, p, 40), i % 2) for i, p in enumerate(("pysanka", "rushnyk", "tserkva", "sri-yantra", "lapidaria", "meander", "stele", "karnak", "knotwork", "shanshui", "kintsugi", "wampum"))), []),
}
os.makedirs("out", exist_ok=True)
for url, secs in PLANS[plan]:
    r = visit("http://127.0.0.1:8123" + url, 200 + secs)
    print(show(r), flush=True)
    open(f"out/{browser}-{plan}.jsonl", "a").write(json.dumps(r) + "\n")
