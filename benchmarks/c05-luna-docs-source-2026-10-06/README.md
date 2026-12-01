# C05 Luna documentation access cohort

Two fresh parallel runs use gpt-6-luna at high reasoning effort with no skills and the same pre-provisioned offline CLI bundle as the prior no-skill docs run. Neither has a benchmark deadline; the HTML-only crawl may continue beyond an hour.

| Run | Permitted docs access | Status |
|---|---|---|
| `docs-full` | Official docs host; HTML and machine-readable docs resources allowed | Running · `01a11300-5a61-7443-8eec-d3a3a5804a3a` |
| `docs-html-curl-only` | Official docs host; regular HTML responses only through pinned-host curl helper | Running · `01a11300-5cb2-7430-a7e3-a4c84cfe52fe` |

Both runs use independent workspaces and receive the same C05 request. The HTML-only helper rejects non-doc hosts, `llms*`, `.txt`, Markdown, MCP/WebMCP paths, redirects, query strings, and non-HTML responses. The regular command sandbox denies child network by default. Codex's other shell/browser tools remain available at app level, so task instructions and the final transcript need auditing for access compliance.
