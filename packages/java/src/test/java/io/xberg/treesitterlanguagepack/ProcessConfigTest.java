package io.xberg.treesitterlanguagepack;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.fasterxml.jackson.databind.ObjectMapper;
import java.util.List;
import org.junit.jupiter.api.Test;

class ProcessConfigTest {

    @Test
    void shouldLeaveFeaturesNullToSelectTheCoreDefaultSet() {
        ProcessConfig config = new ProcessConfig("python", null, null, null, null);

        // Null means "use the default set" (structure, imports, exports); the core applies it.
        assertNull(config.features());
    }

    @Test
    void shouldPreserveAnExplicitFeatureSelection() {
        List<Feature> features = List.of(Feature.STRUCTURE, Feature.SYMBOLS, Feature.DIAGNOSTICS);
        ProcessConfig config = new ProcessConfig("python", features, null, null, null);

        assertEquals(features, config.features());
    }

    @Test
    void shouldKeepAnEmptyFeatureListDistinctFromNull() {
        ProcessConfig config = new ProcessConfig("python", List.of(), null, null, null);

        assertTrue(config.features().isEmpty());
    }

    @Test
    void shouldLeaveUnsetLimitsNull() {
        ProcessConfig config = new ProcessConfig("python", null, null, null, null);

        assertNull(config.chunkMaxSize());
        assertNull(config.maxSourceBytes());
        assertNull(config.parseTimeoutMs());
    }

    @Test
    void shouldBuildThroughTheBuilder() {
        ProcessConfig built = ProcessConfig.builder()
            .withLanguage("go")
            .withFeatures(List.of(Feature.COMMENTS))
            .withMaxSourceBytes(500000L)
            .build();

        assertEquals("go", built.language());
        assertEquals(List.of(Feature.COMMENTS), built.features());
        assertEquals(500000L, built.maxSourceBytes());
    }

    @Test
    void shouldRoundTripThroughJsonPreservingFeaturesAndLimits() throws Exception {
        ObjectMapper mapper = new ObjectMapper();
        ProcessConfig config = new ProcessConfig(
            "rust", List.of(Feature.STRUCTURE, Feature.COMMENTS), 1000L, 500000L, 5000L
        );

        String json = mapper.writeValueAsString(config);
        ProcessConfig parsed = mapper.readValue(json, ProcessConfig.class);

        assertEquals(config, parsed);
        assertEquals(List.of(Feature.STRUCTURE, Feature.COMMENTS), parsed.features());
    }
}
