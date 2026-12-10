package ac.tachi.rgi.core;

import org.junit.jupiter.api.Test;
import static org.junit.jupiter.api.Assertions.*;

class RgiSchemaIdTest {
    @Test void preservesOpaqueIdentifiers() {
        for (String id : new String[]{"https://example.com/foo", " 雪 @/\0 ", "雪".repeat(85)}) {
            assertEquals(id, new RgiSchemaId(id).value());
        }
    }

    @Test void requiresOneTo255ValidUtf8Bytes() {
        for (String id : new String[]{"", "雪".repeat(85) + "a", "\ud800"}) {
            assertThrows(IllegalArgumentException.class, () -> new RgiSchemaId(id));
        }
    }
}
