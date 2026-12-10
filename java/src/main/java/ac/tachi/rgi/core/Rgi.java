package ac.tachi.rgi.core;

import java.io.*;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;

public final class Rgi {
    public static final String RGI_HEADER = "RGI1";
    private final RgiMetadata metadata;
    private final List<Event> events;

    Rgi(RgiMetadata metadata, List<Event> events) {
        this.metadata = metadata;
        this.events = List.copyOf(events);
    }

    public RgiMetadata metadata() { return metadata; }
    public List<Event> events() { return events; }
    // Matches rgi_core until a replay checksum algorithm is specified.
    public RgiChecksum calculateChecksum() { return new RgiChecksum(Sha256.ZERO); }

    public static Rgi fromBytes(byte[] bytes) throws IOException {
        return fromBytesWithLimits(bytes, ZipBombLimit.SAFE);
    }
    public static Rgi fromBytesWithLimits(byte[] bytes, ZipBombLimit limit) throws IOException {
        return read(new ByteArrayInputStream(bytes), limit);
    }
    public static Rgi fromFile(Path path) throws IOException { return fromFileWithLimits(path, ZipBombLimit.SAFE); }
    public static Rgi fromFileWithLimits(Path path, ZipBombLimit limit) throws IOException {
        try (var in = new BufferedInputStream(Files.newInputStream(path))) { return read(in, limit); }
    }
    private static Rgi read(InputStream in, ZipBombLimit limit) throws IOException {
        var metadata = Header.read(new DataInputStream(in));
        return new Rgi(metadata, EventCodec.decode(in, metadata.inputs(), limit));
    }

    public byte[] encode() throws IOException {
        var out = new ByteArrayOutputStream();
        Header.write(new DataOutputStream(out), metadata);
        out.write(EventCodec.encode(events));
        return out.toByteArray();
    }
}
