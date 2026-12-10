package ac.tachi.rgi.core;

import com.fasterxml.jackson.annotation.JsonCreator;
import com.fasterxml.jackson.annotation.JsonValue;
import java.util.Objects;

public record ChartId(@JsonValue Sha256 value) {
    @JsonCreator(mode = JsonCreator.Mode.DELEGATING)
    public ChartId { Objects.requireNonNull(value); }
    @Override public String toString() { return value.toString(); }
}
