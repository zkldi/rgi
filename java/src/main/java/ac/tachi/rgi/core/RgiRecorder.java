package ac.tachi.rgi.core;

import java.time.Instant;
import java.util.ArrayList;
import java.util.Objects;

public final class RgiRecorder {
    private final RecorderConfig config;
    private ArrayList<Event> events;

    public RgiRecorder(RecorderConfig config, int capacity) {
        this.config = Objects.requireNonNull(config);
        this.events = new ArrayList<>(capacity);
    }

    public static RgiRecorder withCapacity(RecorderConfig config, int capacity) {
        return new RgiRecorder(config, capacity);
    }

    public void recordEvent(Event event) {
        checkOpen();
        events.add(Objects.requireNonNull(event));
    }

    public Rgi finish() {
        checkOpen();
        var metadata = new RgiMetadata(config.chartId(), new RgiChecksum(Sha256.ZERO), Instant.now().getEpochSecond(),
                events.size(), config.schemaId(), config.player(), config.opts(), config.visual());
        var replay = new Rgi(metadata, events);
        events = null;
        return replay;
    }

    private void checkOpen() {
        if (events == null) throw new IllegalStateException("recorder has been finished");
    }
}
