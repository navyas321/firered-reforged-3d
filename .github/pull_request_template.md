## Summary
- What changed:
- Why:
- Rule 19: (importer changes only: the log or folder of the one real importer run; delete the line otherwise)

## Test checklist
- [ ] **Build:** `build.ps1 -Release` (and `cargo test --release` + `cargo build --release` in `installer/` if it changed), exit 0
- [ ] **Smoke:** what you ran in the real game or setup, and what happened
- [ ] **Regression:** what still works as before (captures compared, smoke tests, setup test)
- [ ] **Negative:** what happens when the precondition is missing (no game files, wrong file, game running, ...)
- [ ] **Release PRs only:** independently reviewed by someone other than the author

See [docs/DEVELOPMENT.md](../docs/DEVELOPMENT.md#testing).
