package ac.tachi.rgi.core;

import com.fasterxml.jackson.annotation.JsonCreator;
import com.fasterxml.jackson.annotation.JsonValue;

public record RgiSchemaId(@JsonValue String value) {
    @JsonCreator(mode = JsonCreator.Mode.DELEGATING)
    public RgiSchemaId { Header.checkShortText(value, 1); }
    @Override public String toString() { return value; }
}
