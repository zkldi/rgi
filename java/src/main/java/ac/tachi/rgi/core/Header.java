package ac.tachi.rgi.core;

import com.fasterxml.jackson.core.JsonFactory;
import com.fasterxml.jackson.core.StreamReadConstraints;
import com.fasterxml.jackson.databind.DeserializationFeature;
import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.ObjectMapper;
import java.io.*;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.Objects;

final class Header {
    private static final ObjectMapper JSON = new ObjectMapper(JsonFactory.builder().streamReadConstraints(
            StreamReadConstraints.builder().maxNestingDepth(127).build()).build())
            .enable(DeserializationFeature.FAIL_ON_TRAILING_TOKENS, DeserializationFeature.USE_BIG_DECIMAL_FOR_FLOATS);
    private Header() {}

    static void checkShortText(String text, int min) {
        Objects.requireNonNull(text);
        if (text.length() < min || text.length() > 255 || !StandardCharsets.UTF_8.newEncoder().canEncode(text)
                || text.getBytes(StandardCharsets.UTF_8).length > 255)
            throw new IllegalArgumentException("expected " + min + "–255 UTF-8 bytes");
    }

    private static String text(DataInputStream in, int len) throws IOException {
        byte[] bytes = new byte[len];
        in.readFully(bytes);
        return StandardCharsets.UTF_8.newDecoder().decode(ByteBuffer.wrap(bytes)).toString();
    }

    private static JsonNode options(DataInputStream in) throws IOException {
        var node = JSON.readTree(text(in, Short.toUnsignedInt(Short.reverseBytes(in.readShort()))));
        if (node == null || node.isMissingNode()) throw new IOException("expected options JSON");
        return node;
    }

    private static Sha256 digest(DataInputStream in) throws IOException {
        byte[] bytes = new byte[32];
        in.readFully(bytes);
        return Sha256.fromBytes(bytes);
    }

    static RgiMetadata read(DataInputStream in) throws IOException {
        if (!text(in, 4).equals(Rgi.RGI_HEADER)) throw new IOException("invalid RGI header");
        var chart = new ChartId(digest(in));
        var checksum = new RgiChecksum(digest(in));
        long seconds = Long.reverseBytes(in.readLong());
        long count = Integer.toUnsignedLong(Integer.reverseBytes(in.readInt()));
        try {
            var schema = new RgiSchemaId(text(in, in.readUnsignedByte()));
            var player = new PlayerName(text(in, in.readUnsignedByte()));
            return new RgiMetadata(chart, checksum, seconds, count, schema, player, options(in), options(in));
        } catch (IllegalArgumentException ex) { throw new IOException("invalid replay metadata", ex); }
    }

    private static void writeText(DataOutputStream out, String text) throws IOException {
        byte[] bytes = text.getBytes(StandardCharsets.UTF_8);
        out.writeByte(bytes.length);
        out.write(bytes);
    }

    private static void writeOptions(DataOutputStream out, JsonNode options) throws IOException {
        byte[] bytes = JSON.writeValueAsBytes(options);
        if (bytes.length > 65535) throw new IOException("options JSON exceeds 65535 bytes");
        out.writeShort(Short.reverseBytes((short)bytes.length));
        out.write(bytes);
    }

    static void write(DataOutputStream out, RgiMetadata m) throws IOException {
        out.writeBytes(Rgi.RGI_HEADER);
        out.write(m.chartId().value().asBytes());
        out.write(m.replayCksum().value().asBytes());
        out.writeLong(Long.reverseBytes(m.recordedAtUnixSecs()));
        out.writeInt(Integer.reverseBytes((int)m.inputs()));
        writeText(out, m.schemaId().value());
        writeText(out, m.player().value());
        writeOptions(out, m.opts());
        writeOptions(out, m.visual());
    }
}
