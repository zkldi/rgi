package ac.tachi.rgi.core;

import com.aayushatharva.brotli4j.Brotli4jLoader;
import com.aayushatharva.brotli4j.decoder.BrotliInputStream;
import com.aayushatharva.brotli4j.encoder.Encoder;
import java.io.*;
import java.util.ArrayList;
import java.util.List;

final class EventCodec {
    private EventCodec() {}

    static byte[] encode(List<Event> events) throws IOException {
        var body = new ByteArrayOutputStream();
        long previous = 0;
        for (int i = 0; i < events.size(); i++) {
            long time = events.get(i).timeUs().value();
            if (i == 0) Ints.writeUleb128ZigzagI64(body, time);
            else {
                if (time < previous) throw new IOException("timestamps must be nondecreasing");
                Ints.writeUleb128U64(body, time - previous);
            }
            previous = time;
        }
        for (Event event : events) Ints.writeUleb128U64(body, event.payload());
        Brotli4jLoader.ensureAvailability();
        return Encoder.compress(body.toByteArray(), new Encoder.Parameters().setQuality(11).setWindow(18));
    }

    static List<Event> decode(InputStream source, long count, ZipBombLimit limit) throws IOException {
        if (2 * count > limit.maxBytes()) throw new IOException("event data exceeds " + limit.maxBytes() + " bytes");
        if (count > Integer.MAX_VALUE) throw new IOException("event count exceeds Java List capacity");
        long max = Math.min(20 * count, limit.maxBytes());
        var body = new ByteArrayOutputStream();
        Brotli4jLoader.ensureAvailability();
        try (var decoder = new BrotliInputStream(source, 8192, 8192)) {
            byte[] buf = new byte[8192];
            for (int n; (n = decoder.read(buf)) != -1;) {
                if (n > max - body.size()) throw new IOException("event data exceeds " + max + " bytes");
                body.write(buf, 0, n);
            }
            if (source.read() != -1) throw new IOException("trailing compressed data");
        }
        if (body.size() < 2 * count) throw new IOException("truncated event body");
        var words = new ByteArrayInputStream(body.toByteArray());
        long[] times = new long[(int)count];
        for (int i = 0; i < times.length; i++) {
            if (i == 0) times[i] = Ints.readUleb128ZigzagI64(words);
            else {
                times[i] = times[i - 1] + Ints.readUleb128U64(words);
                if (times[i] < times[i - 1]) throw new IOException("timestamp overflow");
            }
        }
        var events = new ArrayList<Event>(times.length);
        for (long time : times) events.add(new Event(time, Ints.readUleb128U64(words)));
        if (words.read() != -1) throw new IOException("trailing event data");
        return events;
    }
}
