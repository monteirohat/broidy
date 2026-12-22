//! The thread charts two formats are tied to: a PES or a JEF doesn't
//! hold a thread's color, it holds its place in the maker's chart.

use crate::model::Color;

const fn c(r: u8, g: u8, b: u8) -> Color {
    Color::rgb(r, g, b)
}

/// Brother's chart, as PEC and PES files number it: entry 0 here is
/// thread 1 in a file. Its last three are no threads (see
/// [`PEC_SEWN`]).
pub const PEC_THREADS: [(&str, Color); 64] = [
    ("Prussian Blue", c(14, 31, 124)),
    ("Blue", c(10, 85, 163)),
    ("Teal Green", c(0, 135, 119)),
    ("Cornflower Blue", c(75, 107, 175)),
    ("Red", c(237, 23, 31)),
    ("Reddish Brown", c(209, 92, 0)),
    ("Magenta", c(145, 54, 151)),
    ("Light Lilac", c(228, 154, 203)),
    ("Lilac", c(145, 95, 172)),
    ("Mint Green", c(158, 214, 125)),
    ("Deep Gold", c(232, 169, 0)),
    ("Orange", c(254, 186, 53)),
    ("Yellow", c(255, 255, 0)),
    ("Lime Green", c(112, 188, 31)),
    ("Brass", c(186, 152, 0)),
    ("Silver", c(168, 168, 168)),
    ("Russet Brown", c(125, 111, 0)),
    ("Cream Brown", c(255, 255, 179)),
    ("Pewter", c(79, 85, 86)),
    ("Black", c(0, 0, 0)),
    ("Ultramarine", c(11, 61, 145)),
    ("Royal Purple", c(119, 1, 118)),
    ("Dark Gray", c(41, 49, 51)),
    ("Dark Brown", c(42, 19, 1)),
    ("Deep Rose", c(246, 74, 138)),
    ("Light Brown", c(178, 118, 36)),
    ("Salmon Pink", c(252, 187, 197)),
    ("Vermilion", c(254, 55, 15)),
    ("White", c(240, 240, 240)),
    ("Violet", c(106, 28, 138)),
    ("Seacrest", c(168, 221, 196)),
    ("Sky Blue", c(37, 132, 187)),
    ("Pumpkin", c(254, 179, 67)),
    ("Cream Yellow", c(255, 243, 107)),
    ("Khaki", c(208, 166, 96)),
    ("Clay Brown", c(209, 84, 0)),
    ("Leaf Green", c(102, 186, 73)),
    ("Peacock Blue", c(19, 74, 70)),
    ("Gray", c(135, 135, 135)),
    ("Warm Gray", c(216, 204, 198)),
    ("Dark Olive", c(67, 86, 7)),
    ("Flesh Pink", c(253, 217, 222)),
    ("Pink", c(249, 147, 188)),
    ("Deep Green", c(0, 56, 34)),
    ("Lavender", c(178, 175, 212)),
    ("Wisteria Violet", c(104, 106, 176)),
    ("Beige", c(239, 227, 185)),
    ("Carmine", c(247, 56, 102)),
    ("Amber Red", c(181, 75, 100)),
    ("Olive Green", c(19, 43, 26)),
    ("Dark Fuchsia", c(199, 1, 86)),
    ("Tangerine", c(254, 158, 50)),
    ("Light Blue", c(168, 222, 235)),
    ("Emerald Green", c(0, 103, 62)),
    ("Purple", c(78, 41, 144)),
    ("Moss Green", c(47, 126, 32)),
    ("Flesh Pink", c(255, 204, 204)),
    ("Harvest Gold", c(255, 217, 17)),
    ("Electric Blue", c(9, 91, 166)),
    ("Lemon Yellow", c(240, 249, 112)),
    ("Fresh Green", c(227, 243, 91)),
    ("Orange", c(255, 153, 0)),
    ("Cream Yellow", c(255, 240, 141)),
    ("Applique", c(255, 200, 200)),
];

/// How many of [`PEC_THREADS`] are threads to sew in: the first 61. The
/// three after them are marks a Brother machine names a step of an
/// appliqué by (its material, its position, the appliqué itself), each
/// with the color it's shown in: a file that has one opens in that
/// color, and a thread is never written as one, however near its color
/// is, nor offered in Brother's chart.
pub const PEC_SEWN: usize = 61;

/// Janome's chart, as JEF files number it: entry 0 here is thread 1 in a
/// file.
pub const JEF_THREADS: [(&str, Color); 78] = [
    ("Black", c(0, 0, 0)),
    ("White", c(255, 255, 255)),
    ("Yellow", c(255, 255, 23)),
    ("Orange", c(255, 102, 0)),
    ("Olive Green", c(47, 89, 51)),
    ("Green", c(35, 115, 54)),
    ("Sky", c(101, 194, 200)),
    ("Purple", c(171, 90, 150)),
    ("Pink", c(246, 105, 160)),
    ("Red", c(255, 0, 0)),
    ("Brown", c(177, 112, 78)),
    ("Blue", c(11, 47, 132)),
    ("Gold", c(228, 195, 93)),
    ("Dark Brown", c(72, 26, 5)),
    ("Pale Violet", c(172, 156, 199)),
    ("Pale Yellow", c(252, 242, 148)),
    ("Pale Pink", c(249, 153, 183)),
    ("Peach", c(250, 179, 129)),
    ("Beige", c(201, 164, 128)),
    ("Wine Red", c(151, 5, 51)),
    ("Pale Sky", c(160, 184, 204)),
    ("Yellow Green", c(127, 194, 28)),
    ("Silver Gray", c(229, 229, 229)),
    ("Gray", c(136, 155, 155)),
    ("Pale Aqua", c(152, 214, 189)),
    ("Baby Blue", c(178, 225, 227)),
    ("Powder Blue", c(54, 139, 160)),
    ("Bright Blue", c(79, 131, 171)),
    ("Slate Blue", c(56, 106, 145)),
    ("Navy Blue", c(7, 22, 80)),
    ("Salmon Pink", c(249, 153, 162)),
    ("Coral", c(249, 103, 107)),
    ("Burnt Orange", c(227, 49, 31)),
    ("Cinnamon", c(226, 161, 136)),
    ("Umber", c(181, 148, 116)),
    ("Blond", c(228, 207, 153)),
    ("Sunflower", c(255, 203, 0)),
    ("Orchid Pink", c(225, 173, 212)),
    ("Peony Purple", c(195, 0, 126)),
    ("Burgundy", c(128, 0, 75)),
    ("Royal Purple", c(84, 5, 113)),
    ("Cardinal Red", c(177, 5, 37)),
    ("Opal Green", c(202, 224, 192)),
    ("Moss Green", c(137, 152, 86)),
    ("Meadow Green", c(92, 148, 26)),
    ("Dark Green", c(0, 49, 20)),
    ("Aquamarine", c(93, 174, 148)),
    ("Emerald Green", c(76, 191, 143)),
    ("Peacock Green", c(0, 119, 114)),
    ("Dark Gray", c(89, 91, 97)),
    ("Ivory White", c(255, 255, 242)),
    ("Hazel", c(177, 88, 24)),
    ("Toast", c(203, 138, 7)),
    ("Salmon", c(152, 108, 128)),
    ("Cocoa Brown", c(152, 105, 45)),
    ("Sienna", c(77, 52, 25)),
    ("Sepia", c(76, 51, 11)),
    ("Dark Sepia", c(51, 32, 10)),
    ("Violet Blue", c(82, 58, 151)),
    ("Blue Ink", c(13, 33, 126)),
    ("Sola Blue", c(30, 119, 172)),
    ("Green Dust", c(178, 221, 83)),
    ("Crimson", c(243, 54, 137)),
    ("Floral Pink", c(222, 100, 158)),
    ("Wine", c(152, 65, 97)),
    ("Olive Drab", c(76, 86, 18)),
    ("Meadow", c(76, 136, 31)),
    ("Mustard", c(228, 222, 121)),
    ("Yellow Ocher", c(203, 138, 26)),
    ("Old Gold", c(203, 162, 28)),
    ("Honey Dew", c(255, 152, 5)),
    ("Tangerine", c(252, 178, 87)),
    ("Canary Yellow", c(255, 229, 5)),
    ("Vermilion", c(240, 51, 31)),
    ("Bright Green", c(26, 132, 45)),
    ("Ocean Blue", c(56, 108, 174)),
    ("Beige Gray", c(227, 196, 180)),
    ("Bamboo", c(227, 172, 129)),
];

/// The catalog number of each of Janome's threads, in the chart's order:
/// what's printed on the spool.
pub const JEF_NUMBERS: [&str; 78] = [
    "002", "001", "204", "203", "219", "226", "217", "208", "201", "225", "214", "207", "003", "205", "209", "210",
    "211", "212", "213", "215", "216", "218", "220", "221", "227", "228", "229", "230", "231", "232", "233", "234",
    "235", "236", "237", "238", "239", "240", "241", "242", "243", "244", "245", "246", "247", "248", "249", "250",
    "251", "252", "253", "254", "255", "256", "257", "258", "259", "260", "261", "262", "263", "264", "265", "266",
    "267", "268", "269", "270", "271", "272", "273", "274", "275", "202", "206", "222", "223", "224",
];

/// The place in `chart` of the thread nearest `color` (0 is the chart's
/// first), leaving out the place `not`: so two different threads in a
/// row never come out as the same one, which a machine would sew
/// through without stopping.
pub(crate) fn nearest(chart: &[(&str, Color)], color: Color, not: Option<usize>) -> usize {
    (0..chart.len())
        .filter(|i| Some(*i) != not)
        .min_by_key(|&i| color.distance(chart[i].1))
        .unwrap_or(0)
}

/// The chart places for a design's threads, in order.
pub(crate) fn places(chart: &[(&str, Color)], colors: &[Color]) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::with_capacity(colors.len());
    for (i, &color) in colors.iter().enumerate() {
        let mut place = nearest(chart, color, None);
        if i > 0 && out[i - 1] == place && colors[i - 1] != color {
            place = nearest(chart, color, Some(place));
        }
        out.push(place);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chart_color_finds_its_own_place() {
        assert_eq!(nearest(&PEC_THREADS, Color::rgb(237, 23, 31), None), 4);
        assert_eq!(nearest(&JEF_THREADS, Color::rgb(255, 0, 0), None), 9);
        assert_eq!(nearest(&PEC_THREADS, Color::BLACK, None), 19);
    }

    #[test]
    fn neighbours_that_differ_stay_different() {
        // Two near-blacks: the second takes the next nearest thread.
        let p = places(&PEC_THREADS, &[Color::BLACK, Color::rgb(3, 3, 3), Color::rgb(3, 3, 3)]);
        assert_eq!(p[0], 19);
        assert_ne!(p[1], 19);
        // The same color twice (a stop) keeps its place.
        assert_eq!(places(&JEF_THREADS, &[Color::WHITE, Color::WHITE]), vec![1, 1]);
    }
}
