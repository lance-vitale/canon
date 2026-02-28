---
summary: "A repeatable process for building with consistency"
---
# Process

## The Build Cycle

Every build follows the same cycle, whether you're making a table or a mobile app:

1. **Measure** — Understand the constraints
2. **Plan** — Decide how pieces fit together
3. **Execute** — Do the work
4. **Verify** — Check against the plan
5. **Adjust** — Fix what's wrong

Then repeat.

## Measurement

> Measure twice, cut once.

This isn't just about rulers. Measurement means understanding:

- What problem you're solving
- Who you're solving it for
- What success looks like

## Planning

A good plan is:

- **Complete enough** to start
- **Flexible enough** to adapt
- **Simple enough** to remember

{{../shared/principles.md#simplicity}}

## Execution

This is where most time goes, but it's actually the easiest part—if you've measured and planned well.

### The Craftsman's Loop

```
while not done:
    do smallest useful increment
    verify it works
    if broken:
        fix before continuing
```

## Verification

Test to find how it fails, not to confirm it works. Approach your own work as a skeptic—find problems while they're still cheap to fix.

Test after each significant piece, before declaring done, after any repair, and periodically during use.

## Common Mistakes

{{../shared/mistakes.md#rushing}}
