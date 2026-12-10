package ac.tachi.rgi.core;

import com.fasterxml.jackson.databind.JsonNode;

public record RgiSchema(JsonNode payload, JsonNode opts, JsonNode visual) {
    public RgiSchema {
        payload = schema(payload);
        opts = schema(opts);
        visual = schema(visual);
    }

    private static JsonNode schema(JsonNode node) {
        if (node == null || !(node.isBoolean() || node.isObject()))
            throw new IllegalArgumentException("expected a boolean or object schema");
        return node.deepCopy();
    }
    public JsonNode payload() { return payload.deepCopy(); }
    public JsonNode opts() { return opts.deepCopy(); }
    public JsonNode visual() { return visual.deepCopy(); }
}
