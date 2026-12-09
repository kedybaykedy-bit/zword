//! An ELF PLT stub is named `<symbol>@plt` while the import slot it jumps
//! through carries the bare `<symbol>`. The stub is the slot's import thunk,
//! so a caller of the stub is a caller of the symbol: `callers`, `xrefs` and
//! the `->name` constraint of `search-insns` must answer a bare name with the
//! sites too, not only with the slot. The suffixed name keeps working.
//!
//! The fixture is GCC output for `tests/fixtures/classes/hier.cpp`; its PLT
//! calls are the `_Znwm` (operator new) allocations in `make_and_use_dog`.

use std::{path::Path, path::PathBuf, process::Command};

use serde_json::Value;

#[path = "common/native_fixtures.rs"]
mod fixtures;

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/classes")
        .join("hier-gcc-O2")
}

fn zword(store: &Path, args: &[&str]) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_zword"))
        .args(args)
        .arg("--store")
        .arg(store)
        .output()
        .expect("running zword");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "{args:?} failed: {stdout}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(stdout.trim())
        .unwrap_or_else(|error| panic!("{args:?} printed invalid JSON ({error}): {stdout}"))
}

fn total(answer: &Value) -> u64 {
    answer["total"].as_u64().unwrap_or_else(|| {
        panic!("answer has no total: {answer}");
    })
}

#[test]
fn bare_symbol_name_reaches_the_plt_stub_call_sites() {
    let scratch = fixtures::Scratch::new("elf-plt-alias");
    let store = scratch.0.join("store");
    let path = fixture();
    let path = path.to_str().expect("fixture path is UTF-8");

    // The import slot and the PLT stub are two names for one symbol.
    let bare = zword(&store, &["callers", path, "_Znwm"]);
    let suffixed = zword(&store, &["callers", path, "_Znwm@plt"]);
    let sites = total(&bare);
    assert!(
        sites >= 1,
        "`_Znwm` has call sites through its PLT stub, got {sites}: {bare}"
    );
    assert_eq!(
        sites,
        total(&suffixed),
        "the bare name and the `@plt` name must reach the same call sites:\n\
         bare {bare}\nsuffixed {suffixed}"
    );

    // No row may be the stub itself calling through its own slot.
    for caller in bare["callers"].as_array().expect("callers is a list") {
        assert_ne!(
            caller["name"].as_str(),
            Some("_Znwm@plt"),
            "a caller row is the symbol's own thunk: {caller}"
        );
    }

    // The instruction pattern resolves a bare name to the stub too.
    let bare_pattern = zword(&store, &["search-insns", path, "call ->_Znwm"]);
    let suffixed_pattern = zword(&store, &["search-insns", path, "call ->_Znwm@plt"]);
    assert!(
        total(&bare_pattern) >= 4,
        "`call ->_Znwm` finds the fixture's calls: {bare_pattern}"
    );
    assert_eq!(
        total(&bare_pattern),
        total(&suffixed_pattern),
        "a bare target name and the `@plt` name must match the same instructions"
    );
}
