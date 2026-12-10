package ac.tachi.rgi.core;

import java.util.Objects;

// Payload is a u64 bit pattern, not a signed magnitude.
public record Event(IMicroseconds timeUs, long payload) {
    public Event { Objects.requireNonNull(timeUs); }
    public Event(long timeUs, long payload) { this(new IMicroseconds(timeUs), payload); }
}
