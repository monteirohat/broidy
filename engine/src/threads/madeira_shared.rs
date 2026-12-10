//! The Polyneon numbers that Madeira's shade card shows in a color another
//! number has too (the numbers of the same thread sold under two, as
//! 1518 and 1599): taken from ZigZag's table of the card,
//! `src/formats/madeira_data.rs` (<https://github.com/simpsoka/zigzag>,
//! Apache License 2.0, whose text is in `../machines/LICENSE-APACHE.txt`),
//! as that table has them. There, where the card gives two numbers one
//! color, each after the first is a step off it (1 of 255, not to be
//! seen), so every color is one thread: found again by its color, a
//! thread keeps its own number.
//!
//! These are the numbers `madeira_data` hasn't, and the ones it has that
//! the table sets that step off: where a number is in both, this one is
//! the thread's.

/// (0xRRGGBB, number, name), in number order. The card names no thread.
pub static MADEIRA_SHARED: [(u32, &str, &str); 43] = [
    (0xFFC200, "1511", ""),
    (0xFFE500, "1512", ""),
    (0xFFFE00, "1513", ""),
    (0xFFFF00, "1514", ""),
    (0xE8FF00, "1515", ""),
    (0xD2FF00, "1516", ""),
    (0xD7FF5D, "1517", ""),
    (0x71FB46, "1518", ""),
    (0x34C444, "1519", ""),
    (0x928E95, "1572", ""),
    (0x71FB47, "1599", ""),
    (0x56D62F, "1600", ""),
    (0xFF3B11, "1601", ""),
    (0xFF3835, "1602", ""),
    (0x3CA822, "1603", ""),
    (0xFFAA00, "1604", ""),
    (0xFF8529, "1605", ""),
    (0xFF5601, "1606", ""),
    (0xFFC201, "1607", ""),
    (0xFF6700, "1609", ""),
    (0xBDC3C7, "1610", ""),
    (0x8C989B, "1613", ""),
    (0x5B5B60, "1640", ""),
    (0xFAE8B2, "1666", ""),
    (0x5E2F4C, "1720", ""),
    (0xB27952, "1726", ""),
    (0xE8FF01, "1823", ""),
    (0xFFE501, "1824", ""),
    (0xFF3B12, "1837", ""),
    (0x34C445, "1850", ""),
    (0xD9D1B0, "1863", ""),
    (0xD7FF5E, "1867", ""),
    (0xFFFE01, "1883", ""),
    (0x3CA823, "1901", ""),
    (0xD2FF01, "1935", ""),
    (0xFFAA01, "1937", ""),
    (0xFF6701, "1946", ""),
    (0xFF3836, "1947", ""),
    (0x56D630, "1950", ""),
    (0x252F4C, "1967", ""),
    (0xFFC300, "1972", ""),
    (0xFF852A, "1978", ""),
    (0xFFFF01, "1995", ""),
];
