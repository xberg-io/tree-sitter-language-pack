use std::fs;
use std::path::Path;
#[cfg(test)]
use std::path::PathBuf;

/// In-place fixups for vendored grammar sources that don't compile under MSVC.
///
/// MSVC rejects the `__attribute__((unused))` parameter annotations in the sml
/// scanner. Dropping them is equivalent on every compiler and keeps the parameter
/// signatures intact.
///
/// A sentinel comment is written on the first run so subsequent build.rs
/// invocations short-circuit without re-reading or re-writing the source.
#[allow(clippy::type_complexity)]
const MSVC_COMPAT_PATCHES: &[(&str, &str, &[(&str, &str)])] = &[(
    "sml",
    "src/scanner.c",
    &[(
        "__attribute__ ((unused))",
        "/* TSLP_MSVC_PATCH: dropped __attribute__((unused)) for MSVC */",
    )],
)];

/// The MSVC compatibility substitutions for `language`, if it has any.
///
/// The xtask includes this module and calls this; the core build script does not, so
/// the core build would report it as dead code.
#[allow(dead_code)]
pub(crate) fn msvc_compat_patches(language: &str) -> Option<(&'static str, &'static [(&'static str, &'static str)])> {
    MSVC_COMPAT_PATCHES
        .iter()
        .find(|(candidate, _, _)| *candidate == language)
        .map(|(_, path, substitutions)| (*path, *substitutions))
}

pub(crate) fn apply_msvc_compat_patches(parsers_dir: &Path) {
    for (lang, rel_path, subs) in MSVC_COMPAT_PATCHES {
        // ~keep A grammar that was never vendored (language subset build) is not a
        // missing patch; main() reports and fails any grammar it actually needs.
        if !parsers_dir.join(lang).is_dir() {
            continue;
        }
        let path = parsers_dir.join(lang).join(rel_path);
        match apply_msvc_compat_patch(&path, lang, subs) {
            Ok(PatchOutcome::NoTarget) => println!(
                "cargo:warning=MSVC compat patch for '{lang}': no target substring found in {}. Either upstream fixed the incompatibility (drop the entry from apply_msvc_compat_patches) or the pinned rev moved and MSVC builds of this grammar will fail.",
                path.display()
            ),
            Ok(PatchOutcome::Patched | PatchOutcome::AlreadyPatched) => {}
            Err(error) => println!("cargo:warning={error}; MSVC builds of this grammar will fail to compile"),
        }
    }
}

/// Apply the MSVC substitution set to `grammar_root`, which is one grammar's directory.
///
/// The lock generator uses this on a copy of the vendored source so the lock does not
/// depend on whether a previous build already patched the tree in place.
#[allow(dead_code)]
pub(crate) fn apply_msvc_compat_patch_for(grammar_root: &Path, language: &str) -> Result<(), String> {
    if let Some((rel_path, substitutions)) = msvc_compat_patches(language) {
        apply_msvc_compat_patch(&grammar_root.join(rel_path), language, substitutions)?;
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PatchOutcome {
    Patched,
    AlreadyPatched,
    NoTarget,
}

/// Apply one MSVC substitution set to `path`, returning I/O failures so a caller
/// that hashes the result can fail closed.
fn apply_msvc_compat_patch(path: &Path, lang: &str, subs: &[(&str, &str)]) -> Result<PatchOutcome, String> {
    let original = fs::read_to_string(path)
        .map_err(|e| format!("MSVC compat patch for '{lang}': cannot read {} ({e})", path.display()))?;
    if original.contains("TSLP_MSVC_PATCH") {
        return Ok(PatchOutcome::AlreadyPatched);
    }
    let mut patched = original.clone();
    for (from, to) in subs {
        patched = patched.replace(from, to);
    }
    // ~keep An absent target is ambiguous — upstream may have fixed the incompatibility, or the
    // pin moved and the shim is now stale — and it only affects MSVC, so it is reported rather
    // than hard-failing every non-MSVC build; the defect being fixed here is the silence.
    if patched == original {
        return Ok(PatchOutcome::NoTarget);
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    fs::write(&tmp, patched)
        .and_then(|()| fs::rename(&tmp, path))
        .map_err(|e| format!("Failed to apply MSVC compat patch to {} ({lang}): {e}", path.display()))?;
    Ok(PatchOutcome::Patched)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!("tslp-msvc-{label}-{}", std::process::id()))
    }

    #[test]
    fn should_report_a_missing_source_as_an_error() {
        let path = temp_path("missing");
        let error = apply_msvc_compat_patch(&path, "example", &[("a", "b")]).expect_err("missing file");
        assert!(error.contains("cannot read"), "{error}");
    }

    #[test]
    fn should_report_a_patch_that_finds_no_target() {
        let path = temp_path("no-target");
        fs::write(&path, "nothing to patch").expect("write");
        let outcome = apply_msvc_compat_patch(&path, "example", &[("zzz", "yyy")]).expect("no io error");
        assert_eq!(outcome, PatchOutcome::NoTarget);
        let _ = fs::remove_file(&path);
    }

    #[test]
    fn should_patch_and_then_find_no_target() {
        let path = temp_path("patched");
        fs::write(&path, "before").expect("write");
        let outcome = apply_msvc_compat_patch(&path, "example", &[("before", "after")]).expect("patch");
        assert_eq!(outcome, PatchOutcome::Patched);
        assert_eq!(fs::read_to_string(&path).expect("read"), "after");
        let again = apply_msvc_compat_patch(&path, "example", &[("before", "after")]).expect("patch");
        assert_eq!(again, PatchOutcome::NoTarget);
        let _ = fs::remove_file(&path);
    }
}
