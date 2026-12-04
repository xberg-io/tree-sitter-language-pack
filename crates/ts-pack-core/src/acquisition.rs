use std::time::{Duration, Instant};

use crate::error::Error;
use crate::{Language, REGISTRY};

#[cfg(feature = "download")]
use crate::download::DownloadManager;
#[cfg(feature = "download")]
use crate::{DOWNLOAD_CACHE_LOCK, effective_cache_dir, ensure_cache_registered, recover_poisoned_lock};

/// Upper bound on how long a wait loop sleeps before re-checking its deadline.
///
/// A lock poll or an expired-deadline check should not overshoot the caller's
/// budget by more than this on an otherwise idle thread. ~keep
#[cfg(any(feature = "download", test))]
const DEADLINE_POLL_INTERVAL: Duration = Duration::from_millis(5);

/// A monotonic acquisition deadline.
#[derive(Debug, Clone, Copy)]
#[cfg_attr(not(any(feature = "download", test)), allow(dead_code))]
pub(crate) struct AcquisitionDeadline {
    deadline: Instant,
    secs: f64,
}

impl AcquisitionDeadline {
    /// Validate and start a deadline budget from an optional number of seconds.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Config`] for a NaN, infinite, zero or negative value, or
    /// one too large to represent as an instant.
    pub(crate) fn from_option(secs: Option<f64>) -> Result<Option<Self>, Error> {
        secs.map(Self::from_secs).transpose()
    }

    fn from_secs(secs: f64) -> Result<Self, Error> {
        if !secs.is_finite() || secs <= 0.0 {
            return Err(Error::Config(format!(
                "acquisition deadline_secs must be a positive finite number, got {secs}"
            )));
        }
        let duration = Duration::try_from_secs_f64(secs)
            .map_err(|_| Error::Config(format!("acquisition deadline_secs {secs} is not representable")))?;
        let deadline = Instant::now()
            .checked_add(duration)
            .ok_or_else(|| Error::Config(format!("acquisition deadline_secs {secs} is too large")))?;
        Ok(Self { deadline, secs })
    }

    /// Time left before the deadline.
    ///
    /// # Errors
    ///
    /// Returns [`Error::AcquisitionTimeout`] once the deadline has passed.
    #[cfg(any(feature = "download", test))]
    pub(crate) fn remaining(self) -> Result<Duration, Error> {
        let now = Instant::now();
        if now >= self.deadline {
            return Err(self.timeout());
        }
        Ok(self.deadline.duration_since(now))
    }

    #[cfg(any(feature = "download", test))]
    pub(crate) fn is_expired(self) -> bool {
        Instant::now() >= self.deadline
    }

    /// How long a wait loop may sleep before re-checking this deadline.
    #[cfg(any(feature = "download", test))]
    pub(crate) fn poll_interval(self) -> Duration {
        match self.remaining() {
            Ok(remaining) => remaining.min(DEADLINE_POLL_INTERVAL),
            Err(_) => Duration::ZERO,
        }
    }

    #[cfg(any(feature = "download", test))]
    pub(crate) fn timeout(self) -> Error {
        Error::AcquisitionTimeout {
            deadline_secs: self.secs,
        }
    }
}

/// Acquire a language from local state only, never touching the network.
#[cfg(feature = "download")]
pub(crate) fn cache_only_lookup(requested: &str, resolved: &str) -> Result<Language, Error> {
    // ~keep Static grammars are compiled into the binary and need no cache directory.
    if crate::registry::is_statically_compiled(resolved) {
        return REGISTRY.get_language(resolved);
    }

    // ~keep Registration only adds the download cache to the registry's search path; it performs
    // ~keep no network I/O. Every lookup below is a local file read or an already-mapped library.
    ensure_cache_registered()?;
    match REGISTRY.get_language(resolved) {
        Ok(language) => Ok(language),
        // ~keep A grammar present in the primary parser directory, or loaded earlier in this
        // ~keep process, still satisfies a cache-only lookup. Only an absent grammar is a miss.
        Err(Error::LanguageNotFound(_)) => Err(cache_miss_or_not_found(requested)),
        // ~keep The cached library was evicted because it no longer matches the digest it was
        // ~keep installed with. Report it the way a cache-only caller expects — as a miss naming
        // ~keep the language — rather than as a file-level integrity error it cannot act on
        // ~keep offline.
        Err(Error::UntrustedLibrary { .. }) => Err(cache_miss_or_not_found(requested)),
        Err(error) => Err(error),
    }
}

/// Report a cache-only miss, distinguishing a known-but-unavailable grammar from
/// a name this build does not recognise at all.
pub(crate) fn cache_miss_or_not_found(name: &str) -> Error {
    if crate::registry::known_language(crate::registry::resolve_alias(name)) {
        Error::CacheMiss(name.to_string())
    } else {
        Error::LanguageNotFound(name.to_string())
    }
}

/// Take the process-wide acquisition lock, honouring a deadline when one is set.
///
/// The uncontended path is a single atomic; a contended path polls with a short
/// sleep so a caller-supplied budget can end the wait instead of blocking until
/// the current holder finishes.
#[cfg(feature = "download")]
pub(crate) fn lock_download_cache(
    deadline: Option<AcquisitionDeadline>,
) -> Result<std::sync::MutexGuard<'static, ()>, Error> {
    use std::sync::TryLockError;

    let Some(deadline) = deadline else {
        return Ok(DOWNLOAD_CACHE_LOCK
            .lock()
            .unwrap_or_else(|poisoned| recover_poisoned_lock("download_cache", poisoned)));
    };

    loop {
        match DOWNLOAD_CACHE_LOCK.try_lock() {
            Ok(guard) => return Ok(guard),
            Err(TryLockError::Poisoned(poisoned)) => {
                return Ok(recover_poisoned_lock("download_cache", poisoned));
            }
            Err(TryLockError::WouldBlock) => {
                if deadline.is_expired() {
                    return Err(deadline.timeout());
                }
                std::thread::sleep(deadline.poll_interval());
            }
        }
    }
}

/// Shared implementation of the three public lookups.
pub(crate) fn acquire_language(name: &str, deadline_secs: Option<f64>, cache_only: bool) -> Result<Language, Error> {
    let deadline = AcquisitionDeadline::from_option(deadline_secs)?;

    #[cfg(feature = "download")]
    {
        let resolved = crate::registry::resolve_alias(name);
        if cache_only {
            return crate::acquisition::cache_only_lookup(name, resolved);
        }

        // ~keep Lock-free probe first: only take the global download lock on an actual miss.
        // ~keep A cached library that failed verification was already removed by the loader;
        // ~keep remember that so a failed re-download can say why the language is gone.
        let mut evicted = false;
        match REGISTRY.get_language(name) {
            Ok(lang) => return Ok(lang),
            // ~keep Every other error is recovered by the acquisition below; only an evicted
            // ~keep cache entry changes how a failed re-download is reported.
            Err(error) => evicted |= matches!(error, Error::UntrustedLibrary { .. }),
        }
        let _cache_guard = crate::acquisition::lock_download_cache(deadline)?;
        // ~keep Double-check under the lock: another thread may have downloaded it.
        match REGISTRY.get_language(name) {
            Ok(lang) => return Ok(lang),
            Err(error) => evicted |= matches!(error, Error::UntrustedLibrary { .. }),
        }
        ensure_cache_registered()?;
        let cache_dir = effective_cache_dir()?;
        let dm = DownloadManager::with_cache_dir_and_deadline(env!("CARGO_PKG_VERSION"), cache_dir, deadline);
        if let Err(error) = dm.ensure_languages(&[resolved]) {
            return Err(if evicted {
                Error::Download(format!(
                    "Language '{resolved}' was removed from the parser cache because it failed its \
                     integrity check, and could not be downloaded again: {error}"
                ))
            } else {
                error
            });
        }
        if let Ok(lang) = REGISTRY.get_language(resolved) {
            return Ok(lang);
        }
        // ~keep Retry once: concurrent cache cleanup can delete the file between extraction and registry lookup.
        // ~keep `ensure_languages` is idempotent and TOCTOU-safe, so the second pass can restore the cache.
        dm.ensure_languages(&[resolved])?;
        REGISTRY.get_language(resolved)
    }

    #[cfg(not(feature = "download"))]
    {
        let _ = deadline;
        match REGISTRY.get_language(name) {
            Ok(lang) => Ok(lang),
            Err(Error::LanguageNotFound(_)) if cache_only => Err(crate::acquisition::cache_miss_or_not_found(name)),
            Err(error) => Err(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_reject_non_positive_and_non_finite_deadlines() {
        for secs in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            let error = AcquisitionDeadline::from_option(Some(secs)).expect_err("invalid deadline must be rejected");
            assert!(matches!(error, Error::Config(_)), "{secs} should be a Config error");
        }
    }

    #[test]
    fn should_accept_a_positive_deadline_and_report_expiry() {
        let deadline = AcquisitionDeadline::from_option(Some(0.05))
            .expect("valid deadline")
            .expect("some deadline");
        assert!(!deadline.is_expired());
        std::thread::sleep(Duration::from_millis(20));
        let remaining = deadline.remaining().expect("deadline should still have time");
        assert!(remaining <= Duration::from_millis(50));
        std::thread::sleep(Duration::from_millis(60));
        assert!(matches!(deadline.remaining(), Err(Error::AcquisitionTimeout { .. })));
    }

    #[test]
    fn should_report_none_when_no_deadline_is_supplied() {
        assert!(AcquisitionDeadline::from_option(None).expect("none is valid").is_none());
    }
}
