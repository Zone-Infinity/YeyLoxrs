## Summary

<!-- What does this PR change, and why? -->

Closes #

## Type of change

- [ ] Bug fix
- [ ] Book conformance fix (brings behaviour closer to *Crafting Interpreters*)
- [ ] Refactor (no behaviour change)
- [ ] New feature / language extension (needs an approved `enhancement` issue)
- [ ] Docs / CI / tooling

## Book conformance

<!--
REQUIRED. YeyLoxrs follows Crafting Interpreters Part II (jlox) as its spec.
Pick one option and fill it in.
-->

- [ ] **Matches the book.** Relevant chapter/section: <!-- e.g. https://craftinginterpreters.com/resolving-and-binding.html#resolution-errors -->
- [ ] **Intentionally deviates from the book.** Explain below.
- [ ] **Not applicable** (docs, CI, internal refactor with identical behaviour)

<!-- If it deviates: what does jlox do, what do we do instead, and why? -->

## Testing

- [ ] `cargo fmt --all` is clean and `cargo clippy --all-targets` adds no new warnings
- [ ] `cargo test` passes
- [ ] `./scripts/test-samples.sh` passes
- [ ] Added or updated a sample in `samples/` (registered in `scripts/test-samples.sh`) or a `#[test]`

<!-- Paste a short example of input/output, if useful. -->
