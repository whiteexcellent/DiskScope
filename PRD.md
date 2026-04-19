# DiskScope PRD

## Product statement

DiskScope is a lightweight desktop-first storage analysis tool that explains why a disk is full, which folders and file types are responsible, and which cleanup actions are safe.

## Target users

- Everyday Windows users running out of SSD space
- Gamers with large install folders
- Media-heavy users with downloads and video archives
- Developers with oversized project, cache, and build directories

## Core jobs to be done

1. Show the biggest space consumers fast.
2. Make folder and file size data easy to read.
3. Recommend safe cleanup paths without pushing risky deletion.

## Product principles

- Local-first: analysis runs on device.
- Trustworthy: risky paths are labeled, not hidden.
- Fast insight: first meaningful result arrives before the full scan finishes.
- Calm UI: dense information without dashboard noise.
- Safe by default: no automatic destructive cleanup in the MVP.

## MVP scope

### In

- Drive or folder selection
- Quick scan and full scan modes
- Largest folders view
- Largest files view with filters
- File type breakdown
- Suggestion cards for Downloads, Temp, Recycle Bin, old large files
- Scan history snapshots
- Safe Action Layer (Reveal in OS, Move to Trash, with Guard Levels)

### Out

- Automatic deletion
- Background resident service
- Hash-based duplicate finder
- Cloud sync
- Cross-platform parity beyond Windows-focused heuristics

## Primary screens

### Home

- Storage health summary
- Last scan recap
- Target picker
- Quick actions

### Scan results

- Summary metrics
- Treemap / hotspot view
- Folder tree
- Large files table
- File type distribution

### Suggestions

- Safe / review / avoid actions
- Estimated reclaimable size
- Reason and next step for each suggestion

### History

- Previous scan snapshots
- Growth / shrink trends
- Target comparisons

### Settings

- Default scan mode
- Minimum file threshold
- History retention
- System folder inclusion toggle

## Functional requirements

### Scanning engine

- Recursively enumerate a selected path.
- Aggregate folder sizes bottom-up.
- Track file count, folder count, inaccessible paths, and scan duration.
- Classify files by extension category.
- Stream progress back to UI.
- Avoid symlink and junction loops.

### Suggestion engine

- Detect stale installers and archives in `Downloads`.
- Flag oversized temp/cache content.
- Show Recycle Bin reclaimable size.
- Detect old, large media files for review.
- Attach a risk label and human-readable reason.

### History

- Store scan metadata and summary numbers.
- Allow comparing current vs previous snapshot for the same target.

## Non-functional requirements

- UI must remain responsive during scans.
- Partial results should be renderable before scan completion.
- Inaccessible paths should not crash the session.
- The app should work offline after installation.

## Success metrics

- Users identify the top storage consumer within 60 seconds.
- First meaningful scan insight appears in under 10 seconds for common user folders.
- Cleanup recommendations remain explainable and low-risk.
- UI stays smooth on mid-range Windows laptops.

## Technical direction

- Frontend: React + TypeScript
- Styling: Tailwind or token-driven CSS system
- Desktop shell: Tauri
- Local scan engine: Rust
- Persistence: SQLite

## Delivery phases

1. Product shell, routes, theme, target picker
2. Recursive scan engine and streamed progress
3. Results surfaces and filtering
4. Suggestion heuristics and risk labeling
5. History, comparisons, optimization
6. Duplicate finder and export workflows
