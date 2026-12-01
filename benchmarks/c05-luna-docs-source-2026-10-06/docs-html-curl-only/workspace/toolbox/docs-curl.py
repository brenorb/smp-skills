#!/usr/bin/python3
import ipaddress, subprocess, sys
from urllib.parse import urlsplit, unquote
HOST="docs.simplicity-lang.org"
IPS=['185.199.108.153', '185.199.109.153', '185.199.110.153', '185.199.111.153']
def fail(message):
    print("docs-curl: " + message, file=sys.stderr)
    raise SystemExit(2)
if len(sys.argv) != 2:
    fail("usage: docs-curl https://docs.simplicity-lang.org/<regular-HTML-path>")
url=sys.argv[1]
parts=urlsplit(url)
path=unquote(parts.path or "/").lower()
if parts.scheme != "https" or parts.hostname != HOST or parts.username or parts.password or parts.port not in (None,443):
    fail("only HTTPS on " + HOST + " is permitted")
if parts.query or parts.fragment:
    fail("query strings and fragments are not fetched; request the canonical page URL")
if any(x in path for x in ("llms", "webmcp", "/mcp", ".well-known", ".txt", ".md", ".mdx", ".markdown")):
    fail("only regular HTML pages are permitted; llms, Markdown, MCP, and WebMCP paths are blocked")
if "\\" in path or any(seg == ".." for seg in path.split("/")):
    fail("non-canonical paths are blocked")
last=None
for ip in IPS:
    cmd=["/usr/bin/curl","--ipv4","--noproxy","*","--fail","--silent","--show-error","--max-redirs","0","--connect-timeout","15","--max-time","90","--include","--resolve",f"{HOST}:443:{ip}",url]
    env={"PATH":"/usr/bin:/bin:/usr/sbin:/sbin","HOME":"/var/empty","NO_PROXY":"*","no_proxy":"*"}
    result=subprocess.run(cmd,capture_output=True,text=True,env=env)
    if result.returncode:
        last=result.stderr.strip()
        continue
    header,sep,body=result.stdout.partition("\r\n\r\n")
    if not sep:
        header,sep,body=result.stdout.partition("\n\n")
    lines=header.splitlines()
    status=lines[0] if lines else ""
    ctype=next((line.split(":",1)[1].strip().lower() for line in lines if line.lower().startswith("content-type:")),"")
    if not status.startswith("HTTP/") or " 200 " not in status:
        fail("redirects and non-200 responses are not followed; received " + status)
    if not ctype.startswith("text/html"):
        fail("response is not regular HTML (Content-Type: " + (ctype or "missing") + ")")
    print("<!-- fetched from " + url + " | " + ctype + " -->")
    sys.stdout.write(body)
    raise SystemExit(0)
fail("docs host connection failed on pinned GitHub Pages addresses: " + str(last))
