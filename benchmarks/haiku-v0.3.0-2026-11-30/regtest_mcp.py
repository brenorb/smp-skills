#!/usr/bin/env python3
"""closed_book_mcp with one change: `simplex test` may start the local regtest.

The sandbox profile still denies every network address except localhost.
"""
import sys
import types
from pathlib import Path

scripts = Path(__file__).resolve().parents[2] / 'scripts'
src = (scripts / 'restricted_cli_broker.py').read_text()
start = src.index("        if name=='simplex' and 'test' in argv")
end = src.index("        executable=workspace")
broker = types.ModuleType('restricted_cli_broker')
exec(compile(src[:start] + src[end:], 'restricted_cli_broker', 'exec'), broker.__dict__)
sys.modules['restricted_cli_broker'] = broker

server = (scripts / 'closed_book_mcp.py').read_text()
server = server.replace('Simplex ordinary tests require --no-simplex. ', '')
server = server.replace('network/install/regtest', 'network/install')
exec(compile(server, 'closed_book_mcp', 'exec'), {'__name__': '__main__', '__file__': str(scripts / 'closed_book_mcp.py')})
