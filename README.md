# Canon

A markdown composition system with recursive imports.

Any markdown file can import any other file. Structure emerges from imports.

```markdown
{{path/to/file.md}}
```

## Installation

```bash
cargo install --path .
```

## Quick Start

```bash
# Build a document
canon build entry.md

# See import structure
canon tree entry.md

# Validate all imports resolve
canon validate entry.md

# Output to file
canon build entry.md -o output.md
```

## Import Syntax

| Syntax | Behavior |
|--------|----------|
| `{{file.md}}` | Import file (body only, no frontmatter) |
| `{{folder/}}` | Import `folder/_index.md` |
| `{{folder/*}}` | Import all files in folder (sorted) |
| `{{folder/**}}` | Import all files recursively |
| `{{file.md#section}}` | Import from heading to next same-level heading |
| `{{file.md#section\|inclusive}}` | Include the heading itself |
| `{{#anchor}}` | Self-reference (anchor in current file) |
| `{{code.ts}}` | Non-md files auto-wrapped in code fence |
| `{{file.md\|lines=50}}` | Limit to first 50 lines |
| `{{file.md\|words=500}}` | Limit to first 500 words |
| `{{file.md\|chars=2000}}` | Limit to first 2000 characters |

Combine options: `{{file.md#section|lines=20}}`

Paths are **relative to the importing file**.

## CLI Commands

### build

Compile a markdown file by expanding all imports.

```bash
canon build entry.md                    # Output to stdout
canon build entry.md -o output.md       # Output to file
canon build entry.md -L 2               # Limit depth (imports beyond become summaries)
canon build entry.md --format html      # Convert via pandoc
```

### tree

Visualize the import structure.

```bash
canon tree entry.md
```

Output:
```
entry.md (Project overview)
├── intro.md (Introduction)
├── sections/one.md (First section)
│   └── shared/note.md#tip
└── sections/two.md (Second section)
```

### validate

Check that all imports resolve without building.

```bash
canon validate entry.md
```

### context

Generate output optimized for AI/LLM context windows.

```bash
canon context entry.md -L 2    # 2 levels deep, rest as summaries
```

## Depth Control (-L)

The `-L` flag controls how deep imports are expanded:

- `-L 1`: Entry file content, imports shown as summaries
- `-L 2`: Entry + children expanded, grandchildren as summaries
- `-L 0` or omit: Full recursive expansion (unlimited)

When depth limit is reached, imports are replaced with their `summary` from frontmatter.

## File Format

Only one frontmatter field has special meaning:

```yaml
---
summary: "One-line description shown when this file is truncated"
---
```

Other frontmatter fields are ignored (passthrough for other tools).

## Examples

### Documentation site

```markdown
<!-- docs/index.md -->
# API Reference

{{endpoints/users.md}}
{{endpoints/posts.md}}

## Types
{{types.ts}}
```

### Modular content

```markdown
<!-- report.md -->
# Quarterly Report

{{sections/*}}

## Appendix
{{data/charts.md}}
```

### Extracting sections

```markdown
<!-- summary.md -->
Key points from the analysis:

{{full-report.md#conclusions}}
```

### Token-limited context

```markdown
<!-- context.md -->
# Project Overview
{{readme.md|lines=50}}

# Recent Changes
{{changelog.md|lines=30}}
```

### Self-referencing

```markdown
<!-- article.md -->
# Full Article

## Introduction
...

## Key Points
...

---
# TL;DR
{{#introduction|lines=5}}
{{#key-points}}
```

## How It Works

1. Parse the entry file, extract frontmatter and body
2. Find all `{{...}}` import patterns
3. Resolve paths relative to the importing file
4. For each import:
   - If at depth limit: use summary
   - If anchor specified: extract that section
   - If non-markdown: wrap in code fence
   - Apply any limits (lines/words/chars)
   - Recursively process imports in the result
5. Output the composed document

## Runaway Prevention

Two mechanisms prevent infinite loops:

1. **Depth limits**: Always use `-L` in production. At the limit, imports become summaries instead of expanding.

2. **Anchor-aware**: `file.md#a` and `file.md#b` are different targets. Same file with different anchors is not a cycle.

## Output Formats

Native output is markdown. Other formats require [pandoc](https://pandoc.org/):

```bash
canon build entry.md --format html
canon build entry.md --format pdf
canon build entry.md --format docx
```

## License

MIT
