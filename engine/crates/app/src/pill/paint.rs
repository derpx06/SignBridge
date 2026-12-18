//! Paints one pill frame (`model::Frame`) into an RGBA8 premultiplied buffer.
//!
//! The capsule from Capsule.dc.html with honeycomb v2 (Honeycomb2.dc.html): an ink (#16130F)
//! capsule, 40 pt tall, with 37 soft pointy-top hexagons on its left (rings of 1, 6, 12, 18; each
//! cell bevelled light top-left to shade bottom-right, an orange core with a soft glow) and the
//! live words (drawn by the overlay) to the right. Looks: rest, voice (rings lift from the centre),
//! room noise (slate rim), working (amber sweep on the rim), typed (a lime tick), low memory
//! (amber), problem (coral). Everything is a signed-distance shape evaluated on the CPU, so the
//! same code runs on every OS and in tests. Sizes are points (y down).

use super::model::{cell_pos, jitter, ring, tick, Frame, BASE_H, CELLS, TEXT_LEFT};
use super::theme::{self, Palette};

/// The capsule with one line of words; a second line makes it taller (`Frame::height`), growing upward.
pub const CAPSULE_H: f32 = BASE_H;
/// Room above a one-line capsule for the voice ring (a small tile; the overlay uses `RING_ROOM`).
pub const TOP: f32 = 10.0;
/// Transparent room round the capsule in the overlay, so the border light is never clipped: the bloom
/// (about 22 pt), the ripples (about 20 pt) and the drop shadow (6 pt down, 20 pt soft) all fit.
pub const RING_ROOM: f32 = 30.0;
pub const SHADOW_ROOM: f32 = 36.0;

/// The image in points (the capsule plus room for its ring and shadow) and its backing scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Target {
    pub width: f32,
    pub height: f32,
    pub scale: f32,
    /// Points from the image's top to the top edge of a one-line capsule; its bottom edge is then at
    /// `top + CAPSULE_H` and taller capsules grow upward from it.
    pub top: f32,
    /// Only deepens the shadow on a dark desktop; the capsule itself is ink on both.
    pub dark: bool,
}

impl Target {
    pub fn pixels(&self) -> (usize, usize) {
        ((self.width * self.scale).round().max(1.0) as usize, (self.height * self.scale).round().max(1.0) as usize)
    }
}

type Rgb = theme::Rgb;

const SHADOW: Rgb = theme::hex(0x16130F);


fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

fn smooth(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// 1 inside the shape, 0 outside, soft over `aa` points.
fn cover(distance: f32, aa: f32) -> f32 {
    smooth(aa, -aa, distance)
}

fn rounded_box(x: f32, y: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let (qx, qy) = (x.abs() - hw + r, y.abs() - hh + r);
    let (ox, oy) = (qx.max(0.0), qy.max(0.0));
    (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - r
}

/// "Over" in premultiplied space.
fn over(dest: &mut [f32; 4], color: Rgb, alpha: f32) {
    let a = alpha.clamp(0.0, 1.0);
    for i in 0..3 {
        dest[i] = color[i] * a + dest[i] * (1.0 - a);
    }
    dest[3] = a + dest[3] * (1.0 - a);
}

/// The comb is 32 pt square (a 92-unit comb in a 100-unit box): the design's spacing unit `s` in
/// points, the hexagon radius (0.82 s: clear gaps between cells), and where the comb's middle sits
/// from the capsule's left edge (10 pt padding + half the comb).
pub const PITCH: f32 = 92.0 / 11.6 * 0.32;
/// 0.82 s in Honeycomb2; the 32 pt small-size variant fills the cells a little more so they read.
const HEX: f32 = 0.9;
pub const LATTICE_X: f32 = 26.0;


/// At 32 pt a strong bevel turns to mud: keep it, but gentle.
fn flat(stops: [Rgb; 3]) -> [Rgb; 3] {
    [mix(stops[1], stops[0], 0.5), stops[1], mix(stops[1], stops[2], 0.45)]
}

/// A flat colour as a bevel: lighter top-left, the colour itself, shade bottom-right.
fn bevel(c: Rgb) -> [Rgb; 3] {
    [mix(c, [1.0, 1.0, 1.0], 0.4), c, mix(c, [0.0, 0.0, 0.0], 0.25)]
}

/// One cell's look: scale of the hexagon, opacity and its bevel stops.
#[derive(Clone, Copy)]
struct Look {
    k: f32,
    alpha: f32,
    stops: [Rgb; 3],
}

fn blend(a: Look, b: Look, t: f32) -> Look {
    if t <= 0.0 {
        return a;
    }
    Look { k: a.k + (b.k - a.k) * t, alpha: a.alpha + (b.alpha - a.alpha) * t, stops: [mix(a.stops[0], b.stops[0], t), mix(a.stops[1], b.stops[1], t), mix(a.stops[2], b.stops[2], t)] }
}

/// The design's look of cell `i` for this frame, blended between states.
fn look(frame: &Frame, i: usize, pal: &Palette) -> Look {
    let g = ring(i);
    let (x, y) = cell_pos(i);
    let v = frame.lift[i];
    // The small-size variant of Honeycomb2 (a 32 pt comb), tuned to react: a wide rest-to-voice range
    // (the cells swell, brighten and warm as the ripple passes) and an idle wave from the core outward
    // so it is never still. Mirrored in extension.js `_lookOf`.
    const REST: [f32; 4] = [1.0, 0.86, 0.68, 0.5];
    const VOICE: [f32; 4] = [1.0, 1.0, 0.97, 0.9];
    const REST_K: [f32; 4] = [1.12, 0.9, 0.86, 0.84];
    const VOICE_K: [f32; 4] = [1.3, 1.1, 1.06, 1.02];
    let wave = (std::f32::consts::TAU * frame.time / 2.4 - g as f32 * 0.9 - jitter(i) * 40.0).sin();
    let warm = match g {
        1 => 0.3 + 0.55 * v,
        2 => 0.45 * v,
        3 => 0.35 * v,
        _ => 0.0,
    };
    let mut l = Look {
        k: (REST_K[g] + (VOICE_K[g] - REST_K[g]) * v) * (1.0 + 0.035 * wave * (1.0 - v)),
        alpha: (REST[g] + (VOICE[g] - REST[g]) * v + 0.06 * wave * (1.0 - v)).min(1.0),
        stops: if g == 0 { pal.core } else { flat([0, 1, 2].map(|k| mix(pal.cream[k], pal.core[k], warm))) },
    };
    // Room noise: the rim turns slate, heard and ignored.
    if g == 3 {
        let hush = (smooth(0.45, 0.9, frame.noise) * (1.0 - v.max(frame.lift[0])).powi(2)).clamp(0.0, 1.0);
        l = blend(l, Look { k: 0.92, alpha: 0.8, stops: bevel(pal.hush) }, hush);
    }
    // Models loading: the comb fills in from the middle.
    if frame.warming > 0.001 {
        let lit = ((frame.warming * 1.3 - g as f32 / 3.0 * 0.45) * 3.0).clamp(0.0, 1.0);
        // a brighter band travels outward again and again while the models load
        let hl = (1.0 - (g as f32 - (frame.time * 2.4).rem_euclid(5.0) + 1.0).abs() / 1.2).max(0.0);
        l.alpha = (l.alpha * (0.25 + 0.75 * lit) + 0.3 * hl * lit).min(1.0);
        l.k += 0.06 * hl * lit;
    }
    // Working ("Tidying"): an amber spiral turns around the comb while the core beats.
    let w = (((y.atan2(x) + 0.9 - frame.time * 4.0 + g as f32 * 0.75).cos() + 1.0) / 2.0).powf(1.5);
    let beat = (frame.time * 5.0).sin();
    let working = match g {
        0 => Look { k: 0.92 + 0.06 * beat, alpha: 0.8 + 0.2 * beat, stops: bevel(pal.amber) },
        _ => Look { k: 0.82 + 0.2 * w, alpha: 0.14 + 0.86 * w, stops: bevel(pal.amber) },
    };
    l = blend(l, working, frame.working);
    // Typed: the tick resolves from the core outward with a small settle, the rest step back.
    let d = (frame.done * 1.5 - g as f32 * 0.12).clamp(0.0, 1.0);
    let pop = 0.12 * (std::f32::consts::PI * d).sin();
    let typed = if tick(i) { Look { k: 0.88 + 0.16 * d + pop, alpha: 0.28 + 0.72 * d, stops: bevel(pal.lime) } } else { Look { k: 0.88 - 0.04 * pop, alpha: 0.28, stops: flat(pal.cream) } };
    l = blend(l, typed, frame.done.min(1.0));
    // Low memory / adjust something: even amber, still.
    l = blend(l, Look { k: 0.9, alpha: 0.6 * (0.88 + 0.12 * (frame.time * 2.4 - g as f32 * 0.6).sin()), stops: bevel(pal.amber) }, frame.amber);
    // Problem: calm coral, a slow pulse and no shake.
    let pulse = 0.9 + 0.1 * (frame.time * 3.0 - g as f32 * 0.5).sin();
    blend(l, Look { k: 0.92 + 0.02 * (frame.time * 3.0).sin(), alpha: (if g >= 2 { 0.6 } else { 0.95 }) * pulse, stops: bevel(pal.coral) }, frame.fail)
}

/// Signed distance to a pointy-top hexagon of circumradius `r`, corners rounded by `round`.
fn hexagon(x: f32, y: f32, r: f32, round: f32) -> f32 {
    // iq's flat-top hexagon with x and y swapped (so a corner points up), inradius r·√3/2.
    let (k0, k1, k2) = (-0.866_025_4f32, 0.5f32, 0.577_350_3f32);
    let inner = r * 0.866_025_4 - round;
    let (mut px, mut py) = (y.abs(), x.abs());
    let d = 2.0 * (k0 * px + k1 * py).min(0.0);
    px -= d * k0;
    py -= d * k1;
    let qx = px - px.clamp(-k2 * inner, k2 * inner);
    let qy = py - inner;
    (qx * qx + qy * qy).sqrt() * qy.signum() - round
}

/// Paints with the theme in use (`theme::select`).
pub fn paint(frame: &Frame, target: &Target, out: &mut Vec<u8>) {
    paint_with(frame, target, &theme::active(target.dark), out)
}

/// The orbiting rim highlight at this point of the outline (0..1).
fn lobe_inner(py: f32, px: f32, hh: f32, hw: f32, orbit: f32) -> f32 {
    (0.5 + 0.5 * (py.atan2(px * hh / hw.max(1.0)) - orbit).cos()).powi(8)
}

/// A colour with its hue turned by `deg` (a layer of light drifts a little off its neighbour's hue).
fn shifted(c: Rgb, deg: f32, lift: f32) -> Rgb {
    let (h, s, l) = theme::to_hsl(c);
    mix(theme::hsl(h + deg, s, l), [1.0, 1.0, 1.0], lift)
}

/// Paints with an explicit palette (the settings previews, tests).
pub fn paint_with(frame: &Frame, target: &Target, pal: &Palette, out: &mut Vec<u8>) {
    let (w, h) = target.pixels();
    out.clear();
    out.resize(w * h * 4, 0);
    if frame.opacity <= 0.002 || frame.reveal <= 0.01 {
        return;
    }
    // Eases up from 0.88: a gentle arrival, no bounce to speak of.
    let zoom = (0.88 + 0.12 * frame.reveal).max(0.05);
    let scale = target.scale;
    let aa = 0.75 / (scale * zoom);
    let (hw, hh) = (frame.width / 2.0, frame.height.max(CAPSULE_H) / 2.0);
    let rad = hh.min(CAPSULE_H / 2.0); // the corners stay as round as a one-line capsule's
    let cy0 = target.top + CAPSULE_H - hh; // the capsule's middle: its bottom edge stays put as it grows
    let shadow_alpha = if target.dark { 0.30 } else { 0.14 };
    // The border light. It swells with the voice while listening and has its own steady character in
    // the other states: amber while tidying, lime when typed, calm coral for a problem.
    let calm = (1.0 - frame.working) * (1.0 - frame.done) * (1.0 - frame.fail) * (1.0 - frame.amber);
    let lv = (frame.level * 2.5 + 0.4 * frame.pulse).clamp(0.0, 1.0);
    let reduced = frame.reduced_motion;
    // ambient motion (drift, orbit, sweeps) stops under reduced motion; the voice's own light does not
    let t = if reduced { 0.0 } else { frame.time };
    let lvx = (calm * lv
        + frame.working * 0.45 * (0.8 + 0.2 * (t * 3.0).sin())
        + frame.done * 0.5
        + frame.fail * 0.35 * (0.7 + 0.3 * (t * 3.0).sin())
        + frame.amber * 0.25)
        .clamp(0.0, 1.0);
    let hue = {
        let mut c = pal.glow;
        c = mix(c, pal.amber, frame.working.max(frame.amber));
        c = mix(c, pal.lime, frame.done);
        mix(c, pal.coral, frame.fail)
    };
    // Three layers of one light, each a little off the next in hue: a pale tight edge, the colour itself,
    // and a wide bloom that leans the other way (reads as light, not as a coloured stroke).
    let (l_edge, l_mid, l_bloom) = (shifted(hue, 7.0, 0.38), hue, shifted(hue, -16.0, 0.10));
    let idle = if reduced { 0.5 } else { 0.5 + 0.5 * (std::f32::consts::TAU * t / 3.6).sin() };
    let edge_on = 0.07 * idle * calm + lvx; // a faint breathing edge at rest, the full light with the voice
    let orbit = if reduced { -1.0 } else { t * (0.8 + 1.6 * frame.working) + frame.level * 2.0 };
    let track = frame.working.max(frame.warming); // the activity track along the bottom edge
    let bloom_on = calm * (0.025 * idle + 0.07 * lv);
    let sonar_on = calm * smooth(0.04, 0.2, lv) * (1.0 - frame.warming);
    let amp = 0.8 + 5.5 * frame.level.clamp(0.0, 1.0).min(0.6) / 0.6;
    let text_x = -hw + TEXT_LEFT - 8.0;
    let cx0 = -hw + LATTICE_X; // the comb's middle
    // a soft drifting pair of colour blobs: at most 6 % each, never a wash
    let blob_a = 0.04 + 0.02 * lv;
    let b1 = ((0.23 * t + 1.0).sin() * hw * 0.55, (0.31 * t).sin() * hh * 0.45, hw * 0.6 + 16.0);
    let b2 = ((0.17 * t + 4.0).sin() * hw * 0.55, (0.27 * t).cos() * hh * 0.5, hw * 0.5 + 12.0);
    // the texture: a sparse hexagonal lattice that continues the comb outward, lit by the rings
    let ring_act = |g: i32| -> f32 {
        let gi = g.clamp(0, 3) as usize;
        let mut a = frame.rings[gi] * if g > 3 { (-0.5 * (g - 3) as f32).exp() } else { 1.0 };
        a += frame.warming * (1.0 - (g as f32 - (t * 3.0).rem_euclid(14.0)).abs() / 2.0).max(0.0) * 0.8;
        a += frame.working * (0.5 + 0.5 * (g as f32 * 0.5 - t * 4.0).sin()) * (-0.25 * (g - 3).max(0) as f32).exp() * 0.6;
        a += (1.0 - frame.done) * frame.done * 3.0 * (-((g as f32 - frame.done * 16.0) / 3.0).powi(2)).exp();
        a.clamp(0.0, 1.0)
    };

    let mut buf = vec![[0.0f32; 4]; w * h];
    let col_x: Vec<f32> = (0..w).map(|x| ((x as f32 + 0.5) / scale - target.width / 2.0 - frame.shake) / zoom).collect();
    let row_y: Vec<f32> = (0..h).map(|y| ((y as f32 + 0.5) / scale - cy0) / zoom).collect();
    let sqrt3 = 3f32.sqrt();

    // Pass 1: shadow (0 8px 20px), the border light, the capsule with its interior.
    for y in 0..h {
        for x in 0..w {
            let (px, py) = (col_x[x], row_y[y]);
            let d = rounded_box(px, py, hw, hh, rad);
            if d > 30.0 {
                continue;
            }
            let c = &mut buf[y * w + x];
            let soft = rounded_box(px, py - 6.0, hw - 2.0, hh - 1.0, rad);
            over(c, SHADOW, shadow_alpha * (1.0 - smooth(-12.0, 14.0, soft)));
            if d > 0.0 {
                // wide soft bloom, the colour itself, a tight pale edge: stacked, each layer off in hue
                let bs = 6.5 + 11.0 * edge_on;
                over(c, l_bloom, (0.010 + 0.20 * edge_on) * (-(d / bs).powi(2)).exp());
                let ms = 2.0 + 3.4 * edge_on;
                over(c, l_mid, (0.05 + 0.34 * edge_on) * (-(d / ms).powi(2)).exp());
                over(c, l_edge, (0.12 + 0.56 * edge_on) * (1.0 - smooth(0.0, 1.1 + 0.9 * edge_on, d)));
                // the rim highlight orbits the outline and brightens with the voice
                let lobe = (0.5 + 0.5 * (py.atan2(px * hh / hw.max(1.0)) - orbit).cos()).powi(8);
                over(c, l_edge, (0.05 + 0.6 * edge_on) * lobe * (1.0 - smooth(0.0, 2.6, d)));
                if !reduced {
                    // thin outer ripple rings leave the border on voice onsets
                    for r in &frame.ripples {
                        if r[1] > 0.0 && r[0] < 0.8 {
                            let a = 0.34 * r[1] * (1.0 - r[0] / 0.8).powi(2);
                            over(c, l_bloom, a * (1.0 - smooth(0.0, 1.2, (d - r[0] * 24.0).abs())));
                        }
                    }
                }
                if frame.done > 0.05 {
                    over(c, pal.lime, 0.2 * frame.done * (-(d / 4.0).powi(2)).exp());
                }
            }
            let inside = cover(d, aa);
            over(c, pal.ink, inside);
            if d < 0.0 {
                // -- the interior: lacquer over a quiet ink, each state with its own character --
                // soft colour blobs drifting slowly
                for (b, colour) in [(b1, hue), (b2, l_bloom)] {
                    let r = ((px - b.0).powi(2) + (py - b.1).powi(2)).sqrt() / b.2;
                    if r < 1.0 {
                        over(c, colour, blob_a * (1.0 - r * r).powi(2) * inside);
                    }
                }
                // the lattice continues outward from the comb, lit by the rings
                if px > cx0 + 14.0 {
                    let (qf, rf) = ((sqrt3 / 3.0 * (px - cx0) - py / 3.0) / PITCH, (2.0 / 3.0 * py) / PITCH);
                    let (mut q, mut r) = (qf.round(), rf.round());
                    let sf = -qf - rf;
                    let s = sf.round();
                    let (dq, dr, ds) = ((q - qf).abs(), (r - rf).abs(), (s - sf).abs());
                    if dq > dr && dq > ds {
                        q = -r - s;
                    } else if dr > ds {
                        r = -q - s;
                    }
                    if ((q + 2.0 * r) as i32).rem_euclid(3) == 0 {
                        let g = q.abs().max(r.abs()).max((q + r).abs()) as i32;
                        let (dx, dy) = (px - (cx0 + PITCH * sqrt3 * (q + r / 2.0)), py - PITCH * 1.5 * r);
                        let a = (0.03 * (-0.15 * g as f32).exp() + 0.16 * ring_act(g)).min(0.14);
                        over(c, l_mid, a * cover((dx * dx + dy * dy).sqrt() - 0.75, aa) * inside);
                    }
                }
                // a faint level line behind the words, wavering with the voice
                if sonar_on > 0.01 && px > text_x {
                    let env = smooth(text_x, text_x + 24.0, px) * (1.0 - smooth(hw - 30.0, hw - 10.0, px));
                    let yl = amp * env * (0.7 * (px * 0.11 - t * 4.5).sin() + 0.3 * (px * 0.27 + t * 2.3).sin());
                    over(c, l_edge, 0.12 * sonar_on * cover((py - yl).abs() - 0.45, aa) * inside);
                }
                // an amber sheen sweeps across while the text is tidied
                if frame.working > 0.01 {
                    let head = (t * 0.7).rem_euclid(2.4) * hw - 1.2 * hw;
                    over(c, l_edge, 0.05 * frame.working * (-((px + py * 0.7 - head) / (hw * 0.25 + 8.0)).powi(2)).exp() * inside);
                }
                // lacquer: a soft top highlight, a bottom inner shadow, a 1 pt inner stroke
                if py < 0.0 {
                    over(c, [1.0, 0.96, 0.9], 0.07 * inside * (1.0 - smooth(0.0, 4.0, -d)) * (1.0 - (px / hw).abs().powi(2)));
                    over(c, [1.0, 1.0, 1.0], 0.10 * inside * (1.0 - smooth(0.3, 1.1, (py + hh - 1.6).abs())) * (1.0 - (px / hw).abs().powi(3)));
                } else {
                    over(c, [0.0, 0.0, 0.0], 0.28 * inside * (1.0 - smooth(0.0, 4.5, -d)));
                }
                let stroke = pal.rim_alpha * 0.5 * inside * (1.0 - cover(d + 1.0, aa));
                over(c, pal.rim, stroke);
                over(c, l_edge, 0.22 * (0.15 + edge_on) * lobe_inner(py, px, hh, hw, orbit) * inside * (1.0 - cover(d + 1.4, aa)));
                // a calm bloom behind the comb, never across the words
                if bloom_on > 0.002 {
                    let r = ((px - cx0).powi(2) + py * py).sqrt();
                    over(c, hue, bloom_on * (1.0 - smooth(0.0, 24.0, r)) * inside);
                }
                // the activity track along the bottom edge: it fills while the models load and a head
                // sweeps while the text is tidied
                if track > 0.02 && py > hh - 4.5 && py < hh - 2.5 {
                    let u = (px + hw) / (2.0 * hw);
                    let head = (t * 0.9).rem_euclid(1.0);
                    let lit = (1.0 - ((u - head).abs() / 0.16)).max(0.0);
                    let tc = mix(pal.glow, pal.amber, frame.working);
                    over(c, tc, 0.10 * track * inside);
                    over(c, tc, 0.55 * frame.warming * (1.0 - smooth(frame.warming - 0.03, frame.warming, u)) * inside);
                    over(c, pal.amber, 0.75 * track * lit * lit * inside);
                }
            }
        }
    }

    // Pass 2: a soft orange glow behind the core, then the comb. Each cell only touches the
    // pixels near it.
    let to_pixel = |cx: f32, cy: f32| (((cx * zoom) + target.width / 2.0 + frame.shake) * scale - 0.5, ((cy * zoom) + cy0) * scale - 0.5);
    let glow = 0.4 * (0.35 + 0.65 * frame.rings[0]) * (1.0 - frame.working) * (1.0 - frame.done) * (1.0 - frame.fail) * (1.0 - frame.amber);
    if glow > 0.01 {
        let (gx, gy) = to_pixel(-hw + LATTICE_X, 0.0);
        let reach = 3.2 * PITCH * zoom * scale;
        let (x0, x1) = ((gx - reach).max(0.0) as usize, ((gx + reach) as usize).min(w - 1));
        let (y0, y1) = ((gy - reach).max(0.0) as usize, ((gy + reach) as usize).min(h - 1));
        for y in y0..=y1 {
            for x in x0..=x1 {
                let d = ((x as f32 - gx).powi(2) + (y as f32 - gy).powi(2)).sqrt() / reach;
                if d < 1.0 {
                    over(&mut buf[y * w + x], pal.core[1], glow * (1.0 - d).powi(2));
                }
            }
        }
    }
    for i in 0..CELLS {
        let (ux, uy) = cell_pos(i);
        let (cx, cy) = (-hw + LATTICE_X + ux * PITCH, uy * PITCH);
        let l = look(frame, i, pal);
        let r = HEX * PITCH * l.k * zoom; // circumradius in points
        let round = 0.5 * r; // the design cuts each corner back 28 % of a side
        let (pxc, pyc) = to_pixel(cx, cy);
        let reach = (r * scale).ceil() as i32 + 2;
        let (x0, x1) = ((pxc as i32 - reach).max(0), (pxc as i32 + reach).min(w as i32 - 1));
        let (y0, y1) = ((pyc as i32 - reach).max(0), (pyc as i32 + reach).min(h as i32 - 1));
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (dx, dy) = ((x as f32 - pxc) / scale, (y as f32 - pyc) / scale);
                let coverage = cover(hexagon(dx, dy, r, round), aa * zoom);
                if coverage <= 0.0 {
                    continue;
                }
                // the bevel runs from the top-left of the cell's box to its bottom-right
                let t = (((dx / (1.732 * r)) + 0.5 + (dy / (2.0 * r)) + 0.5) / 2.0).clamp(0.0, 1.0);
                let colour = if t < 0.55 { mix(l.stops[0], l.stops[1], t / 0.55) } else { mix(l.stops[1], l.stops[2], (t - 0.55) / 0.45) };
                over(&mut buf[y as usize * w + x as usize], colour, l.alpha * coverage);
            }
        }
    }

    // Pass 3: to bytes, with the capsule's overall opacity.
    for (i, c) in buf.iter().enumerate() {
        for k in 0..4 {
            out[i * 4 + k] = (c[k] * frame.opacity).clamp(0.0, 1.0).mul_add(255.0, 0.5) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::model::{Bands, Event, Model, NoticeKind, BASE_WIDTH};
    use super::*;
    use std::time::{Duration, Instant};

    fn frame_after(events: &[(Event, f32)], dark: bool) -> (Frame, Target) {
        let mut now = Instant::now();
        let mut model = Model::new(now);
        let mut frame = model.step(now, 1.0 / 60.0);
        for (event, seconds) in events {
            model.handle(*event, now);
            for k in 0..(seconds * 60.0) as usize {
                now += Duration::from_micros(16_667);
                if let Event::Started = event {
                    model.handle(Event::Meter(Bands::flat(0.02 + 0.08 * ((k as f32 * 0.4).sin().abs()))), now);
                }
                frame = model.step(now, 1.0 / 60.0);
            }
        }
        (frame, Target { width: 360.0, height: 64.0, scale: 2.0, top: TOP, dark })
    }

    #[test]
    fn a_listening_capsule_is_painted_in_the_middle_and_clear_at_the_corners() {
        let (frame, target) = frame_after(&[(Event::Started, 0.8)], true);
        let mut buffer = Vec::new();
        paint(&frame, &target, &mut buffer);
        let (w, h) = target.pixels();
        assert_eq!(buffer.len(), w * h * 4);
        let mid = (TOP + CAPSULE_H / 2.0) as usize * 2;
        assert!(buffer[(mid * w + w / 2 + 10) * 4 + 3] > 200, "the capsule is opaque");
        assert_eq!(buffer[3], 0, "the corner is transparent");
    }

    /// Words must stay readable over everything the interior paints (blobs, lattice, level line, sheen, track,
    /// lacquer): the worst contrast over the text area, in every state and theme, is at least 4.5:1.
    #[test]
    fn words_stay_readable_over_the_whole_interior() {
        let looks: [&[(Event, f32)]; 4] = [
            &[(Event::Started, 1.2)],
            &[(Event::Started, 0.5), (Event::Submitted, 0.8)],
            &[(Event::Notice(NoticeKind::Error), 0.8)],
            &[(Event::Notice(NoticeKind::Warn), 0.8)],
        ];
        for pal in [theme::ember(), theme::midnight(), theme::aurora(), theme::sakura(), theme::mono(), theme::paper()] {
            for events in looks {
                let (mut frame, _) = frame_after(events, true);
                frame.width = 300.0;
                let target = Target { width: 340.0, height: 80.0, scale: 1.0, top: 20.0, dark: !pal.light };
                let mut buffer = Vec::new();
                paint_with(&frame, &target, &pal, &mut buffer);
                let (w, _) = target.pixels();
                let mut worst = f32::MAX;
                // the text area: right of the comb, inside the padding, the middle of the capsule
                for y in (20 + 8)..(20 + 32) {
                    for x in (170 - 150 + 52)..(170 + 150 - 16) {
                        let p = &buffer[(y * w + x) * 4..][..4];
                        let a = p[3] as f32 / 255.0;
                        let c = [p[0] as f32 / 255.0 / a, p[1] as f32 / 255.0 / a, p[2] as f32 / 255.0 / a];
                        worst = worst.min(theme::contrast(pal.text_dim(), c));
                    }
                }
                assert!(worst >= 4.5, "{:?}: words are {worst:.2}:1 over the interior", events.last().map(|e| e.1));
            }
        }
    }

    #[test]
    fn a_second_line_makes_the_capsule_taller_and_grows_upward() {
        let (mut frame, mut target) = frame_after(&[(Event::Started, 0.8)], true);
        target.top = 30.0;
        target.height = 100.0;
        let mut one = Vec::new();
        paint(&frame, &target, &mut one);
        frame.height = 60.0;
        let mut two = Vec::new();
        paint(&frame, &target, &mut two);
        let w = target.pixels().0;
        let solid = |b: &[u8], y: usize| b[(y * w + w / 2 + 30) * 4 + 3] > 240;
        // one line: 40 pt from y = 30 to 70; two lines: the bottom edge stays, the top moves up 20 pt
        let (top1, top2) = ((0..100 * 2).find(|y| solid(&one, *y)).unwrap(), (0..100 * 2).find(|y| solid(&two, *y)).unwrap());
        let (bot1, bot2) = ((0..100 * 2).rev().find(|y| solid(&one, *y)).unwrap(), (0..100 * 2).rev().find(|y| solid(&two, *y)).unwrap());
        assert!(top2 + 36 <= top1 && bot2.abs_diff(bot1) <= 2, "top {top1}->{top2}, bottom {bot1}->{bot2}");
    }

    #[test]
    fn a_hidden_pill_paints_nothing() {
        let now = Instant::now();
        let mut model = Model::new(now);
        let frame = model.step(now, 1.0 / 60.0);
        let mut buffer = Vec::new();
        paint(&frame, &Target { width: 360.0, height: 64.0, scale: 1.0, top: TOP, dark: false }, &mut buffer);
        assert!(buffer.iter().all(|b| *b == 0));
    }

    #[test]
    fn every_look_paints_something_different() {
        let looks: [&[(Event, f32)]; 6] = [
            &[(Event::Started, 0.8)],
            &[(Event::Started, 0.5), (Event::Submitted, 0.7)],
            &[(Event::Started, 0.5), (Event::Submitted, 0.2), (Event::Completed, 0.7)],
            &[(Event::Notice(NoticeKind::Error), 0.4)],
            &[(Event::Notice(NoticeKind::Warn), 0.4)],
            &[(Event::Started, 0.3), (Event::Warming(true), 0.6)],
        ];
        let sums: Vec<u64> = looks
            .iter()
            .map(|events| {
                let (frame, target) = frame_after(events, false);
                let mut buffer = Vec::new();
                paint(&frame, &target, &mut buffer);
                buffer.iter().map(|b| *b as u64).sum()
            })
            .collect();
        for i in 0..sums.len() {
            for j in i + 1..sums.len() {
                assert_ne!(sums[i], sums[j], "looks {i} and {j} should differ");
            }
        }
    }

    #[test]
    fn the_lattice_sits_inside_the_capsule_and_clear_of_the_words() {
        // every hexagon, at its largest, lies within the capsule's padding and left of the words
        let r = HEX * PITCH * 1.12;
        for i in 0..CELLS {
            let (x, y) = cell_pos(i);
            let (cx, cy) = (LATTICE_X + x * PITCH, y * PITCH);
            assert!(cx - r >= 9.0 && cy.abs() + r < CAPSULE_H / 2.0, "cell {i} at ({cx}, {cy})");
            assert!(cx + r <= super::super::model::TEXT_LEFT - 8.0, "cell {i} reaches the words");
        }
        // at rest the capsule is just the comb (58 pt: 10 + 32 + 16)
        assert!(LATTICE_X + 16.0 + 16.0 <= BASE_WIDTH);
    }

    #[test]
    fn hexagons_point_up_and_round_their_corners() {
        assert!(hexagon(0.0, 0.0, 10.0, 5.0) < 0.0);
        assert!(hexagon(0.0, -9.5, 10.0, 0.0) < 0.0, "a corner points up");
        assert!(hexagon(9.0, 0.0, 10.0, 0.0) > 0.0, "the sides are flat (inradius 8.66)");
        assert!(hexagon(0.0, -9.5, 10.0, 5.0) > 0.0, "the rounded corner is cut back");
        assert!(hexagon(8.5, 0.0, 10.0, 5.0) < 0.0, "but the flat sides stay where they were");
    }
}

#[cfg(test)]
mod bench {
    use super::super::model::{Bands, Event, Model};
    use super::*;
    use std::time::Instant;

    #[test]
    #[ignore = "timing only: cargo test --release paint::bench -- --ignored --nocapture"]
    fn frame_cost() {
        let now = Instant::now();
        let mut model = Model::new(now);
        model.handle(Event::Started, now);
        model.handle(Event::Meter(Bands::flat(0.1)), now);
        let mut frame = model.step(now, 1.0 / 60.0);
        for _ in 0..60 {
            frame = model.step(now, 1.0 / 60.0);
        }
        for scale in [1.0f32, 2.0, 2.3] {
            let target = Target { width: 360.0, height: 64.0, scale, top: TOP, dark: true };
            let mut buffer = Vec::new();
            let start = Instant::now();
            for _ in 0..50 {
                paint(&frame, &target, &mut buffer);
            }
            println!("scale {scale}: {:.2} ms/frame", start.elapsed().as_secs_f64() * 1000.0 / 50.0);
        }
    }
}
