# Roadmap

What is next, not what shipped (the releases and git history have that). Open work lives in
[`docs/specs/changes/`](../specs/README.md); ideas here become a change when they are planned.

## To do (not yet planned)
- **Patches from a newer BlokDust** (owner; spec to write first): a gallery patch saved with blocks or settings an
  older app or plugin doesn't have. Show only patches the user's version can play, or let OPEN say "This was created
  with a newer version of BlokDust. Update BlokDust first."; as the last resort, a patch that can't be loaded opens a
  blank stage and the message bar says it couldn't be loaded (no silent empty world). Settings it doesn't know are
  already dropped (SPEC-PATCH-FORMAT-V2 R3); unknown block types still refuse the patch.
- **Usage analytics follow-ups** (SHARING-0010): plugin page events through the editor bridge, a `plugin_error`
  event, D1 roll-ups for data older than three months, events for the Stage block, labels, video export, accounts and
  the gallery.
- **v1 tutorial** (the Tour): not ported; its button stays hidden and the `launch-tutorial` UI check stays KNOWN.

## Deferred or rejected
- **MCP App** (deferred): MCP server, layout solver, validate/render, in-chat player; done when "dreamy synth with
  slow filter" produces a valid, audible patch in Claude and ChatGPT.
- Custom DSP blocks: rejected (SCOPE-0001). MP4 social previews: deferred until funded (SHARING-0002).
