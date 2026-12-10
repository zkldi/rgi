package ac.tachi.rgi.core;

import java.io.EOFException;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;

public final class Ints {
    private Ints() {}

    public static long readUleb128U64(InputStream in) throws IOException {
        long value = 0;
        for (int shift = 0; shift <= 63; shift += 7) {
            int b = in.read();
            if (b < 0) throw new EOFException("truncated ULEB128 word");
            if (shift == 63 && b > 1) throw new IOException("ULEB128 word exceeds u64");
            value |= (long)(b & 127) << shift;
            if (b < 128) return value;
        }
        throw new AssertionError();
    }

    public static void writeUleb128U64(OutputStream out, long value) throws IOException {
        while ((value & ~127L) != 0) {
            out.write((int)(value & 127) | 128);
            value >>>= 7;
        }
        out.write((int)value);
    }

    public static long readUleb128ZigzagI64(InputStream in) throws IOException {
        long word = readUleb128U64(in);
        return (word >>> 1) ^ -(word & 1);
    }

    public static void writeUleb128ZigzagI64(OutputStream out, long value) throws IOException {
        writeUleb128U64(out, (value << 1) ^ (value >> 63));
    }
}
