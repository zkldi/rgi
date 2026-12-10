package ac.tachi.rgi.core;

import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.PropertyNamingStrategies;
import com.fasterxml.jackson.databind.annotation.JsonNaming;
import java.util.Objects;

@JsonNaming(PropertyNamingStrategies.SnakeCaseStrategy.class)
public record RgiMetadata(ChartId chartId, RgiChecksum replayCksum, long recordedAtUnixSecs, long inputs,
                          RgiSchemaId schemaId, PlayerName player, JsonNode opts, JsonNode visual) {
    public RgiMetadata {
        Objects.requireNonNull(chartId);
        Objects.requireNonNull(replayCksum);
        Objects.requireNonNull(schemaId);
        Objects.requireNonNull(player);
        if (inputs < 0 || inputs > 0xffff_ffffL) throw new IllegalArgumentException("inputs must fit in u32");
        opts = opts.deepCopy();
        visual = visual.deepCopy();
    }
    public JsonNode opts() { return opts.deepCopy(); }
    public JsonNode visual() { return visual.deepCopy(); }
}
