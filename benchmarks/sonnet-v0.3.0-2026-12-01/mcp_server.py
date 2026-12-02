#!/usr/bin/env python3
"""closed_book_mcp with two changes: `simplex install` works (from a local mirror) and `simplex test --fuzz` is allowed. No network either way."""
import sys, types
from pathlib import Path
scripts = Path(__file__).resolve().parents[2] / 'scripts'
src = (scripts / 'restricted_cli_broker.py').read_text()
src = src.replace("any(x in argv for x in ['install','regtest'])", "'regtest' in argv").replace("'--no-simplex' not in argv:", "'--no-simplex' not in argv and '--fuzz' not in argv:")
src = src.replace('Use offline ordinary tests: simplex test --no-simplex.', 'Use simplex test --no-simplex or simplex test --fuzz.')
broker = types.ModuleType('restricted_cli_broker'); exec(compile(src, 'broker', 'exec'), broker.__dict__); sys.modules['restricted_cli_broker'] = broker
server = (scripts / 'closed_book_mcp.py').read_text().replace('Simplex ordinary tests require --no-simplex.', 'Tests run with --no-simplex or --fuzz.').replace('network/install/regtest', 'network/regtest')
exec(compile(server, 'server', 'exec'), {'__name__': '__main__', '__file__': str(scripts / 'closed_book_mcp.py')})
