package ac.tachi.rgi.core;

import com.fasterxml.jackson.annotation.JsonCreator;
import com.fasterxml.jackson.annotation.JsonValue;
import java.util.Objects;

public record RgiChecksum(@JsonValue Sha256 value) {
    @JsonCreator(mode = JsonCreator.Mode.DELEGATING)
    public RgiChecksum { Objects.requireNonNull(value); }
    @Override public String toString() { return value.toString(); }
}
