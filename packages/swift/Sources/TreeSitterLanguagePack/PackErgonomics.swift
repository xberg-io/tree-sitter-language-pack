import RustBridge

// swift-bridge exposes the methods of an opaque handle as free functions over the
// generated `PackRef`; the public Swift surface documents them as instance methods.
// Keep that surface callable by forwarding here rather than making every caller
// import the internal RustBridge module. ~keep

extension Pack {
    /// Return this pack's configuration.
    public func configuration() throws -> PackConfig {
        try PackConfig(RustBridge.packConfiguration(self))
    }

    /// Get a tree-sitter `Language` by name, downloading it if needed.
    public func language(name: String) throws -> Language {
        try alefBridgedCall { try RustBridge.packLanguage(self, name) }
    }

    /// Get a tree-sitter `Language` bounded by a wall-clock deadline.
    public func languageWithDeadline(name: String, deadlineSecs: Double) throws -> Language {
        try alefBridgedCall {
            try RustBridge.packLanguageWithDeadline(self, name, deadlineSecs)
        }
    }

    /// Get a tree-sitter `Language` without any network access.
    public func languageCacheOnly(name: String) throws -> Language {
        try alefBridgedCall { try RustBridge.packLanguageCacheOnly(self, name) }
    }

    /// Get a `Parser` pre-configured for the given language.
    public func parser(name: String) throws -> Parser {
        try alefBridgedCall { try RustBridge.packParser(self, name) }
    }

    /// Process source code with this pack.
    public func process(source: String, config: ProcessConfig) throws -> ProcessResult {
        let rustSource = RustString(source)
        let rustConfig = try config.intoRust()
        let result = try alefBridgedCall {
            try RustBridge.packProcess(self, rustSource, rustConfig)
        }
        return try ProcessResult(result)
    }

    /// List all available language names.
    public func availableLanguages() -> [String] {
        RustBridge.packAvailableLanguages(self).map { $0.toString() }
    }

    /// Return languages already downloaded and cached locally for this pack.
    public func downloadedLanguages() -> [String] {
        RustBridge.packDownloadedLanguages(self).map { $0.toString() }
    }

    /// Check whether this language can be parsed right now, without downloading.
    public func hasParser(name: String) -> Bool {
        RustBridge.packHasParser(self, name)
    }

    /// Check whether a language is known by name or alias.
    public func hasLanguage(name: String) -> Bool {
        RustBridge.packHasLanguage(self, name)
    }

    /// Return the number of available languages, including aliases.
    public func languageCount() -> UInt {
        RustBridge.packLanguageCount(self)
    }

    /// Return the effective cache directory for this pack.
    public func cacheDir() throws -> String {
        try alefBridgedCall { try RustBridge.packCacheDir(self) }.toString()
    }

    /// Download specific languages to this pack's cache.
    public func download(names: [String]) throws -> UInt {
        try alefBridgedCall { try RustBridge.packDownload(self, rustStringVec(names)) }
    }

    /// Prefetch grammars, then load every requested language into this pack.
    public func prefetch(languages: [String]) throws {
        try alefBridgedCall { try RustBridge.packPrefetch(self, rustStringVec(languages)) }
    }

    /// Download all available languages from the remote manifest.
    public func downloadAll() throws -> UInt {
        try alefBridgedCall { try RustBridge.packDownloadAll(self) }
    }

    /// Download every language in a named manifest group.
    public func downloadGroup(name: String) throws -> UInt {
        try alefBridgedCall { try RustBridge.packDownloadGroup(self, name) }
    }

    /// Return all language names available in the remote manifest.
    public func manifestLanguages() throws -> [String] {
        try alefBridgedCall { try RustBridge.packManifestLanguages(self) }
            .map { $0.toString() }
    }

    /// Return the names of every language group the remote manifest defines.
    public func manifestGroups() throws -> [String] {
        try alefBridgedCall { try RustBridge.packManifestGroups(self) }
            .map { $0.toString() }
    }

    /// Delete every cached parser shared library belonging to this pack's cache.
    public func cleanCache() throws {
        try alefBridgedCall { try RustBridge.packCleanCache(self) }
    }

    /// Return the embedded grammar identity for a language.
    public func languageSource(name: String) throws -> GrammarSource {
        try GrammarSource(alefBridgedCall {
            try RustBridge.packLanguageSource(self, name)
        })
    }

    /// Return the embedded grammar identity for every known language.
    public func languageSources() throws -> [GrammarSource] {
        try RustBridge.packLanguageSources(self).map { try GrammarSource($0) }
    }
}

private func rustStringVec(_ values: [String]) -> RustVec<RustString> {
    let vec = RustVec<RustString>()
    for value in values {
        vec.push(value: RustString(value))
    }
    return vec
}
