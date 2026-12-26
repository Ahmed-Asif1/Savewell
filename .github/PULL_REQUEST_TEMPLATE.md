## Summary

Briefly describe what this pull request changes and why.

## Safety & Quality Checklist

- [ ] No proprietary game binaries, copyrighted assets, or personal save files are included
- [ ] All tests use synthetic fixtures or temporary copies (`tempfile::tempdir()`)
- [ ] `npm --prefix ui run build` passes
- [ ] `cargo fmt --all -- --check` passes
- [ ] `cargo check -p savewell-core --no-default-features` passes
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` passes
- [ ] `cargo test --workspace` passes
