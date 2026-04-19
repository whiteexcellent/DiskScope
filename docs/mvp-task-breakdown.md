# MVP Task Breakdown

## Track 1: Product shell

1. Create the desktop-oriented workspace layout.
2. Add navigation for Home, Results, Suggestions, History, Settings.
3. Define design tokens and responsive rules.
4. Add target picker and scan mode switch.

## Track 2: Scan engine

1. Define command contract between frontend and native layer.
2. Implement recursive traversal with loop protection.
3. Emit progress payloads with counts and timings.
4. Build category mapping and folder aggregation.
5. Persist a completed `ScanSession`.

## Track 3: Results experience

1. Render storage summary strip.
2. Render treemap hotspot panel.
3. Render folder tree workspace.
4. Render searchable large file list.
5. Render file type distribution.

## Track 4: Suggestions

1. Encode path heuristics for Downloads, Temp, Recycle Bin.
2. Add risk labeling rules.
3. Surface explanation-first suggestion cards.
4. Add open folder / inspect actions before any delete flow.

## Track 5: History and comparison

1. Save scan snapshots.
2. Load recent targets on Home.
3. Compare a target with its previous scan.
4. Show trend deltas and reclaimable growth.

## Acceptance criteria for v0.1

- User can choose a target and start a scan.
- User sees progress and partial counts while the scan runs.
- User reaches a result screen with top folders, top files, and file types.
- User sees at least three explainable cleanup suggestions.
- User can reopen the latest scan summary after restarting the app.
