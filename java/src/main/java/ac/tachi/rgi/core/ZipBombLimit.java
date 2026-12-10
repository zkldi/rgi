package ac.tachi.rgi.core;

public record ZipBombLimit(long maxBytes) {
    public static final ZipBombLimit SAFE = new ZipBombLimit(64L << 20);
    public static final ZipBombLimit UNLIMITED = new ZipBombLimit(Long.MAX_VALUE);
    public ZipBombLimit {
        if (maxBytes < 0) throw new IllegalArgumentException("negative decompressed byte limit");
    }
}
