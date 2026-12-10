package ac.tachi.rgi.core;

import com.aayushatharva.brotli4j.encoder.Encoder;
import com.fasterxml.jackson.databind.ObjectMapper;
import com.fasterxml.jackson.databind.node.NullNode;
import com.fasterxml.jackson.databind.node.TextNode;
import java.io.*;
import java.nio.file.*;
import java.util.Arrays;
import java.util.List;
import org.junit.jupiter.api.Test;
import static org.junit.jupiter.api.Assertions.*;

class RgiTest {
    private static final ObjectMapper JSON = new ObjectMapper();
    private static final RecorderConfig CONFIG = new RecorderConfig(new ChartId(Sha256.ZERO),
            new RgiSchemaId("opaque ☃"), new PlayerName(""), NullNode.instance, NullNode.instance);

    private static Rgi recorded(Event... events) {
        var r = RgiRecorder.withCapacity(CONFIG, 0);
        for (var event : events) r.recordEvent(event);
        return r.finish();
    }

    @Test void allFixturesRoundTrip() throws IOException {
        try (var files = Files.walk(Path.of("../fixtures"))) {
            var paths = files.filter(p -> p.toString().endsWith(".rgi")).toList();
            assertFalse(paths.isEmpty());
            for (var path : paths) {
                var original = Rgi.fromFile(path);
                assertEquals(original.events().size(), original.metadata().inputs());
                var copy = Rgi.fromBytes(original.encode());
                assertEquals(original.metadata(), copy.metadata(), path.toString());
                assertEquals(original.events(), copy.events(), path.toString());
            }
        }
    }

    @Test void recorderAndUnsignedBoundaries() throws IOException {
        var events = List.of(new Event(Long.MIN_VALUE, -1), new Event(Long.MAX_VALUE, Long.MIN_VALUE),
                new Event(Long.MAX_VALUE, 0));
        var recorder = new RgiRecorder(CONFIG, 1);
        events.forEach(recorder::recordEvent);
        var replay = recorder.finish();
        assertThrows(IllegalStateException.class, recorder::finish);
        assertThrows(IllegalStateException.class, () -> recorder.recordEvent(events.get(0)));
        assertEquals(events, Rgi.fromBytes(replay.encode()).events());
        assertEquals(replay.calculateChecksum(), replay.metadata().replayCksum());
        assertThrows(IOException.class, recorded(new Event(1, 0), new Event(0, 0))::encode);
    }

    @Test void strictStreamsAndInclusiveBudget() throws IOException {
        byte[] bytes = recorded(new Event(0, 128)).encode();
        assertEquals(1, Rgi.fromBytesWithLimits(bytes, new ZipBombLimit(3)).events().size());
        assertThrows(IOException.class, () -> Rgi.fromBytesWithLimits(bytes, new ZipBombLimit(2)));
        assertThrows(IOException.class, () -> Rgi.fromBytes(Arrays.copyOf(bytes, bytes.length - 1)));
        for (int extra : new int[]{1, 8192, 8193}) {
            assertThrows(IOException.class, () -> Rgi.fromBytes(Arrays.copyOf(bytes, bytes.length + extra)));
        }
        assertEquals(List.of(), Rgi.fromBytesWithLimits(recorded().encode(), new ZipBombLimit(0)).events());
    }

    private static byte[] withBody(Rgi replay, byte[] raw) throws IOException {
        var out = new ByteArrayOutputStream();
        Header.write(new DataOutputStream(out), replay.metadata());
        com.aayushatharva.brotli4j.Brotli4jLoader.ensureAvailability();
        out.write(Encoder.compress(raw));
        return out.toByteArray();
    }

    @Test void rejectsMalformedEventBodies() throws IOException {
        var one = recorded(new Event(0, 0));
        for (byte[] bad : List.of(new byte[0], new byte[3], new byte[21], new byte[]{0, (byte)128}))
            assertThrows(IOException.class, () -> Rgi.fromBytesWithLimits(withBody(one, bad), ZipBombLimit.UNLIMITED));
        var body = new ByteArrayOutputStream();
        Ints.writeUleb128ZigzagI64(body, Long.MAX_VALUE);
        body.writeBytes(new byte[]{1, 0, 0});
        var two = recorded(new Event(0, 0), new Event(0, 0));
        assertThrows(IOException.class, () -> Rgi.fromBytes(withBody(two, body.toByteArray())));
        byte[] bad = new byte[10];
        Arrays.fill(bad, (byte)0xff);
        bad[9] = 2;
        assertThrows(IOException.class, () -> Ints.readUleb128U64(new ByteArrayInputStream(bad)));
    }

    @Test void wireFieldBoundsAndSnapshot() throws IOException {
        var opts = JSON.createObjectNode().put("speed", 2);
        var config = new RecorderConfig(CONFIG.chartId(), CONFIG.schemaId(), new PlayerName("雪".repeat(85)),
                opts, TextNode.valueOf("x".repeat(65533)));
        opts.put("speed", 3);
        var copy = Rgi.fromBytes(new RgiRecorder(config, 0).finish().encode());
        assertEquals(2, copy.metadata().opts().get("speed").intValue());
        assertEquals(config.visual(), copy.metadata().visual());
        assertThrows(IllegalArgumentException.class, () -> new PlayerName("雪".repeat(86)));
        var tooLong = new RecorderConfig(CONFIG.chartId(), CONFIG.schemaId(), CONFIG.player(),
                TextNode.valueOf("x".repeat(65534)), NullNode.instance);
        assertThrows(IOException.class, new RgiRecorder(tooLong, 0).finish()::encode);
    }

    @Test void rejectsMalformedHeaderFields() throws IOException {
        byte[] empty = recorded().encode();
        for (int end : new int[]{0, 3, 32, 75, 79, 80}) {
            assertThrows(IOException.class, () -> Rgi.fromBytes(Arrays.copyOf(empty, end)));
        }
        byte[] invalidUtf8 = empty.clone();
        invalidUtf8[81] = (byte)0xff;
        assertThrows(IOException.class, () -> Rgi.fromBytes(invalidUtf8));
        // u32::MAX is an unsigned count, not -1 or an allocation request.
        Arrays.fill(empty, 76, 80, (byte)0xff);
        assertThrows(IOException.class, () -> Rgi.fromBytes(empty));
    }

    @Test void publicValuesUseRustJsonShapes() throws IOException {
        assertEquals(CONFIG, JSON.readValue(JSON.writeValueAsBytes(CONFIG), RecorderConfig.class));
        assertEquals(CONFIG.chartId().toString(), JSON.valueToTree(CONFIG).get("chartId").textValue());
        var schema = JSON.readValue(Path.of("../schemas/example.com/ed/7k/v2.json").toFile(), RgiSchema.class);
        assertTrue(schema.payload().isObject());
        assertEquals("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
                Sha256.checksumBytes(new byte[0]).toString());
    }
}
