# Handoff: freya Rust Port

## Current State
- **Milestone 0 complete**:
  - Decisions recorded in [MAP.md](MAP.md) and [DECISIONS.md](DECISIONS.md).
  - Domain terms seeded in [GLOSSARY.md](GLOSSARY.md).
  - External dependencies researched in [research/capstone.md](research/capstone.md), [research/pycryptodome.md](research/pycryptodome.md), and [research/pyelftools.md](research/pyelftools.md).
  - Whole-app cases recorded in [app-cases/](app-cases/) (60/60 passing on original).
  - Rust front door scaffolded in [app/](app/) (`60/60 cases passed`, `Fallback rate: 100.0% (60/60)`).
- **Wave / Batch**: Ready to start **Batch 1** (core/native + `ident`, `scan`, `info`).

## Next Steps
1. Claim the first unit in [MAP.md](MAP.md) (Batch 1: core/native + `ident`, `scan`, `info`).
2. Run `rust-anything rules .` before writing Rust code.
3. Port units, pass `rust-anything gate`, wire into [app/](app/) via `rust-anything app wire`, and verify `rust-anything app replay . --build rust/app/target/debug/app` passes 60/60 with decreasing fallback rate.

## References
- Skill: `/home/rd/.agents/skills/rust-anything/whole-app.md`
- Plan & Claims: [MAP.md](MAP.md)
- Decisions: [DECISIONS.md](DECISIONS.md)
- Last Replay Report: [app-cases/replay-report.md](app-cases/replay-report.md)
