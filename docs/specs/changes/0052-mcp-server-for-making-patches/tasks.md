# CHG-0052 tasks: MCP server for making patches

Test first: each task lands its failing test (citing SPEC-SHARING-MCP), then the code.

- [x] 1. Docs: this change, SPEC-SHARING-MCP (draft), SHARING-0003 proposed with the owner's decisions.
- [x] 2. `mcp/` workspace package on the SDK (`@modelcontextprotocol/server`, `ext-apps`), `pnpm test:mcp`, lint and
      tsc cover it; `bd mcp` tool (stdio, inspect, selftest).
- [x] 3. Manifests: param `description` schema rule in codegen (fails first), then descriptions for all blocks.
- [x] 4. Resources: patch guide, block catalogue, per-block template (R3).
- [x] 5. `find_blocks` with filters and detail levels (R4).
- [x] 6. Engine bridge for Node and Workers: load a patch into the WASM engine, read connections (R5a).
- [x] 7. `validate_patch`: structural checks, engine connections, intended-vs-actual diff, share link (R5).
- [x] 8. `layout_patch` solver, engine-verified, reports what it couldn't place (R6).
- [x] 9. `/embed/p<token>` on the Worker (SPEC-PATCH-FORMAT-V2 R5b) with a `test:sharing` case.
- [x] 10. `show_patch` + `ui://` player resource (R7).
- [x] 11. `make_patch` prompt (R8).
- [x] 12. Worker `/mcp` route, rate limit, `test:sharing` case over HTTP (R1a).
- [x] 12a. The MCP Worker of its own, reached through the site's binding; no Stage blocks (R1a, R3a).
- [ ] 13. Staging deploy; owner tries it from Claude.ai.
- [ ] 14. Fold: spec active, ADR accepted, roadmap item done, `pnpm bd docs close CHG-0052 --apply`.
