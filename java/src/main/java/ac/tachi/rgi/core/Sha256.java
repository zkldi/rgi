package ac.tachi.rgi.core;

import com.fasterxml.jackson.annotation.JsonCreator;
import com.fasterxml.jackson.annotation.JsonValue;
import java.io.IOException;
import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.HexFormat;

public record Sha256(@JsonValue String hex) {
    public static final Sha256 ZERO = new Sha256("00".repeat(32));

    @JsonCreator(mode = JsonCreator.Mode.DELEGATING)
    public Sha256 {
        if (hex.length() != 64 || !hex.chars().allMatch(c -> c >= '0' && c <= '9' || c >= 'a' && c <= 'f'))
            throw new IllegalArgumentException("expected lowercase SHA-256 hex");
    }

    public static Sha256 fromBytes(byte[] bytes) { return new Sha256(HexFormat.of().formatHex(bytes)); }
    public byte[] asBytes() { return HexFormat.of().parseHex(hex); }
    @Override public String toString() { return hex; }

    private static MessageDigest digest() {
        try { return MessageDigest.getInstance("SHA-256"); }
        catch (NoSuchAlgorithmException e) { throw new AssertionError(e); }
    }

    public static Sha256 checksumBytes(byte[] data) { return fromBytes(digest().digest(data)); }

    public static Sha256 checksumData(InputStream in) throws IOException {
        var hash = digest();
        byte[] chunk = new byte[8192];
        for (int n; (n = in.read(chunk)) != -1;) hash.update(chunk, 0, n);
        return fromBytes(hash.digest());
    }

    public static Sha256 openAndChecksum(Path path) throws IOException {
        try (var in = Files.newInputStream(path)) { return checksumData(in); }
    }
}
