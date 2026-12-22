// Thread drawn as yarn: each stitch a length of it lying on the cloth,
// round, in the thread's own color along its middle and darker to its
// edges, its plies twisted round each other, and darker at each end,
// where it goes down into the cloth.
//
// A stitch is a strip drawn over it, and each dot of the strip is worked
// out here: how far across the yarn it is says how light it is there.

// How what's drawn now is placed: mm to points (times scale, plus
// origin), how many of the screen's dots a point is, and the size of the
// view in points; and the way across it to where the light is, a step
// long (none, lit straight on).
struct Placed {
    origin: vec2<f32>,
    scale: f32,
    dots: f32,
    size: vec2<f32>,
    light: vec2<f32>,
};

@group(0) @binding(0) var<uniform> placed: Placed;

struct Lit {
    @builtin(position) position: vec4<f32>,
    // Where this is from the stitch's start: along it and across, points.
    @location(0) at: vec2<f32>,
    @location(1) @interpolate(flat) run: f32,
    // Half the thread's width, points.
    @location(2) @interpolate(flat) thick: f32,
    @location(3) @interpolate(flat) color: vec3<f32>,
    // Sewn right to left: a little darker, as thread lying the other way is.
    @location(4) @interpolate(flat) tone: f32,
    @location(5) @interpolate(flat) seed: f32,
    // How much of the light is from the stitch's side its across goes
    // to: one, all of it; none, from along it or straight on.
    @location(6) @interpolate(flat) tilt: f32,
};

// A stitch: from where to where (mm), its color, and where its twist
// starts with how wide the thread is (mm).
@vertex
fn yarn_vertex(
    @builtin(vertex_index) corner: u32,
    @location(0) from_mm: vec2<f32>,
    @location(1) to_mm: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) twist: vec2<f32>,
) -> Lit {
    let start = from_mm * placed.scale + placed.origin;
    let end = to_mm * placed.scale + placed.origin;
    let run = length(end - start);
    var along = vec2<f32>(1.0, 0.0);
    if run > 1e-4 {
        along = (end - start) / run;
    }
    let across = vec2<f32>(-along.y, along.x);
    // (Never thinner than a dot and a half: it'd come and go.)
    let thick = max(0.5 * twist.y * placed.scale, 0.75 / placed.dots);
    // Half a dot past each needle point, and room at the sides for the
    // yarn's soft edge and the way it wanders.
    let past = 0.5 / placed.dots;
    let reach = 1.06 * thick + 1.0 / placed.dots;
    var at = vec2<f32>(-past, -reach);
    if (corner & 1u) != 0u {
        at.x = run + past;
    }
    if (corner & 2u) != 0u {
        at.y = reach;
    }
    let place = start + along * at.x + across * at.y;

    var lit: Lit;
    lit.position = vec4<f32>(2.0 * place.x / placed.size.x - 1.0, 1.0 - 2.0 * place.y / placed.size.y, 0.0, 1.0);
    lit.at = at;
    lit.run = run;
    lit.thick = thick;
    lit.color = color.rgb;
    let back = along.x < 0.0 || (along.x == 0.0 && along.y < 0.0);
    lit.tone = select(1.0, 0.93, back);
    lit.seed = twist.x;
    lit.tilt = dot(across, placed.light);
    return lit;
}

// The color of a dot of the strip, and how much of the dot is yarn.
fn yarn(lit: Lit) -> vec4<f32> {
    let thick = lit.thick;
    let run = lit.run;
    // How many dots wide half the thread is: what there's room to show.
    let size = thick * placed.dots;
    // Its light and dark, from where a thread is wider than a line...
    let shown = smoothstep(0.9, 1.9, size);
    // ...and its plies and the shape of its ends, from closer still.
    let fine = smoothstep(2.2, 4.6, size);

    let from_end = min(lit.at.x, run - lit.at.x);

    // Two plies twisted round each other: a turn of the pair every nine
    // half-widths. The yarn wanders a little as they turn, and is
    // widest where they lie side by side.
    let turn = 6.2832 * lit.at.x / (9.0 * thick) + lit.seed;
    let middle = 0.04 * sin(turn) * fine;
    let wide = mix(1.0, 0.935 + 0.065 * cos(2.0 * turn), fine);
    // How far across it this is: none in the middle, one at an edge.
    let side = (lit.at.y / thick - middle) / wide;
    let out = min(abs(side), 1.0);

    // What of the dot is yarn: to its edge at each side, and to half a
    // dot past the needle point at each end. (The dot at the needle point
    // is all yarn: where two stitches meet there, no cloth shows between
    // them.)
    var cover = clamp((1.0 - abs(side)) * wide * size + 0.5, 0.0, 1.0);
    cover *= clamp(from_end * placed.dots + 1.0, 0.0, 1.0);
    // ...where its sides round off, going down into the cloth over a
    // short way. Not to a point: the middle of it goes down whole, or
    // the rows of a fill would part at every needle point.
    let tip = 0.8 * clamp(1.0 - from_end / max(min(0.7 * thick, 0.4 * run), 1e-4), 0.0, 1.0);
    cover *= mix(1.0, 1.0 - smoothstep(0.86, 1.0, out * out + tip * tip), fine);
    if cover <= 0.003 || run < 1e-4 {
        discard;
    }

    // The furrow between the plies slants across the yarn; it's darker
    // in it.
    let furrow = 0.5 + 0.5 * cos(2.0 * turn + 2.6 * side);
    let fibre = cos(8.0 * turn + 9.0 * side);
    let plies = mix(1.0, 1.03 - 0.22 * furrow * furrow + 0.012 * fibre, fine);

    // Round: the thread's own color along its middle, darker to each
    // side, and darkest right at its edge, where it turns away: a rim
    // that tells each row of a fill from the one it lies on.
    // (Its two edges are alike: in a fill each row's edge lies over the
    // next, and which edge shows would change with the way the rows were
    // sewn, a line where two parts sewn opposite ways meet.)
    // Lit from a side, it's lightest off its middle toward the light, the
    // side the light is on whichever way the stitch was sewn, and from
    // there it darkens to each edge: quickly to the edge by the light,
    // slowly over the rest. Its edges stay alike, for the reason above:
    // as dark as each other wherever the light is. Straight on, or from
    // along it, it's as it was.
    let peak = 0.35 * lit.tilt;
    let at = clamp(side, -1.0, 1.0);
    let reach = select(1.0 + peak, 1.0 - peak, at > peak);
    let from_peak = (at - peak) / reach;
    let shade = 0.28 + 0.12 * abs(lit.tilt);
    let round = 1.0 - shade * from_peak * from_peak - 0.24 * fine * smoothstep(0.80, 1.0, out);
    let lightness = round * plies;
    // (A dark thread has little color of its own to light up: it's
    // given a little that isn't along its middle, so its stitches still
    // tell apart.)
    let dark = 1.0 - dot(lit.color, vec3<f32>(0.299, 0.587, 0.114));
    let lift = 0.05 * pow(dark, 4.0) * (1.0 - out * out);
    // Darker at each end, down in the cloth, for a few widths however
    // long the stitch: a long one is bright between its ends.
    let risen = smoothstep(0.0, max(min(3.0 * thick, 0.5 * run), 1e-4), from_end);
    let ends = mix(2.0 * lit.tone - 1.0, (0.60 + 0.40 * risen) * lit.tone, fine);

    var color = (lit.color * lightness + lift) * ends;
    // Too small to see any of that: the thread's own color.
    color = clamp(mix(lit.color, color, shown), vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(color, cover);
}

// (Colors go out already multiplied by how much of the dot is theirs.)
@fragment
fn yarn_gamma(lit: Lit) -> @location(0) vec4<f32> {
    let made = yarn(lit);
    return vec4<f32>(made.rgb * made.a, made.a);
}

// Where what's drawn on keeps its colors by how much light they are, not
// as they're written: told so.
@fragment
fn yarn_linear(lit: Lit) -> @location(0) vec4<f32> {
    let made = yarn(lit);
    let low = made.rgb / 12.92;
    let high = pow((made.rgb + 0.055) / 1.055, vec3<f32>(2.4));
    let light = select(high, low, made.rgb <= vec3<f32>(0.04045));
    return vec4<f32>(light * made.a, made.a);
}
