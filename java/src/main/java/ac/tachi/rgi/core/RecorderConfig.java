package ac.tachi.rgi.core;

import com.fasterxml.jackson.databind.JsonNode;
import java.util.Objects;

public record RecorderConfig(ChartId chartId, RgiSchemaId schemaId, PlayerName player,
                             JsonNode opts, JsonNode visual) {
    public RecorderConfig {
        Objects.requireNonNull(chartId);
        Objects.requireNonNull(schemaId);
        Objects.requireNonNull(player);
        opts = opts.deepCopy();
        visual = visual.deepCopy();
    }
    public JsonNode opts() { return opts.deepCopy(); }
    public JsonNode visual() { return visual.deepCopy(); }
}
