use crate::clip::{active_clip, clip_mask};
use crate::color::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use tiny_skia::{Color, FillRule, FilterQuality, GradientStop, IntRect, LinearGradient, Paint, Path, PathBuilder, Pattern, Pixmap, Point, Rect, SpreadMode, Stroke, Transform};

#[derive(Default)]
struct FastHasher(u64);

impl Hasher for FastHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 = (self.0 ^ byte as u64).wrapping_mul(0x0000_0100_0000_01B3);
        }
    }

    fn write_u64(&mut self, value: u64) {
        self.0 = (self.0.rotate_left(5) ^ value).wrapping_mul(0x517C_C1B7_2722_0A95);
    }

    fn write_u32(&mut self, value: u32) {
        self.write_u64(value as u64);
    }
}

fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut hash = 0xCBF2_9CE4_8422_2325u64;
    for &byte in bytes {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01B3);
    }
    hash
}

pub(crate) fn solid(color: Color) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color(color);
    paint.anti_alias = true;
    paint
}

pub fn rounded_rect_path(x: f32, y: f32, w: f32, h: f32, radius: f32) -> Option<Path> {
    let mut b = PathBuilder::new();
    push_rounded_rect(&mut b, x, y, w, h, radius);
    b.finish()
}

pub(crate) fn push_rounded_rect(b: &mut PathBuilder, x: f32, y: f32, w: f32, h: f32, radius: f32) {
    let r = radius.min(w / 2.0).min(h / 2.0).max(0.0);
    let k = r * 0.552_284_8;
    b.move_to(x + r, y);
    b.line_to(x + w - r, y);
    b.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    b.line_to(x + w, y + h - r);
    b.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    b.line_to(x + r, y + h);
    b.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    b.line_to(x, y + r);
    b.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    b.close();
}

pub fn fill_rounded_rects(pixmap: &mut Pixmap, rects: &[(f32, f32, f32, f32)], radius: f32, color: Color) {
    let mut b = PathBuilder::new();
    for &(x, y, w, h) in rects {
        push_rounded_rect(&mut b, x, y, w, h, radius);
    }
    if let Some(path) = b.finish() {
        pixmap.fill_path(&path, &solid(color), FillRule::Winding, Transform::identity(), clip_mask(pixmap));
    }
}

pub fn fill_rounded_rect(pixmap: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, radius: f32, color: Color) {
    if let Some(path) = rounded_rect_path(x, y, w, h, radius) {
        pixmap.fill_path(&path, &solid(color), FillRule::Winding, Transform::identity(), clip_mask(pixmap));
    }
}

pub fn clear_rounded_rect(pixmap: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, radius: f32) {
    if let Some(path) = rounded_rect_path(x, y, w, h, radius) {
        let paint = Paint { blend_mode: tiny_skia::BlendMode::Clear, anti_alias: true, ..Paint::default() };
        pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), clip_mask(pixmap));
    }
}

pub fn stroke_rounded_rect(pixmap: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, radius: f32, width: f32, color: Color) {
    let inset = width / 2.0;
    if let Some(path) = rounded_rect_path(x + inset, y + inset, w - width, h - width, radius) {
        let stroke = Stroke { width, ..Stroke::default() };
        pixmap.stroke_path(&path, &solid(color), &stroke, Transform::identity(), clip_mask(pixmap));
    }
}

#[allow(clippy::too_many_arguments)]
pub fn stroke_lit_rounded_rect(pixmap: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, radius: f32, width: f32, alpha: f32) {
    let inset = width / 2.0;
    let (top, bottom) = if light() { (alpha * 0.85, alpha * 1.25) } else { (alpha * 1.3, alpha * 0.8) };
    let stops = vec![GradientStop::new(0.0, ink(top)), GradientStop::new(0.5, ink(alpha)), GradientStop::new(1.0, ink(bottom))];
    let Some(shader) = LinearGradient::new(Point::from_xy(x, y), Point::from_xy(x, y + h), stops, SpreadMode::Pad, Transform::identity()) else { return };
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.shader = shader;
    if let Some(path) = rounded_rect_path(x + inset, y + inset, w - width, h - width, radius) {
        let stroke = Stroke { width, ..Stroke::default() };
        pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), clip_mask(pixmap));
    }
}

pub fn fill_circle(pixmap: &mut Pixmap, cx: f32, cy: f32, radius: f32, color: Color) {
    if let Some(path) = PathBuilder::from_circle(cx, cy, radius) {
        pixmap.fill_path(&path, &solid(color), FillRule::Winding, Transform::identity(), clip_mask(pixmap));
    }
}

pub fn fill_rect(pixmap: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, color: Color) {
    if fill_whole_rect(pixmap, x, y, w, h, color) {
        return;
    }
    if let Some(rect) = Rect::from_xywh(x, y, w, h) {
        pixmap.fill_rect(rect, &solid(color), Transform::identity(), clip_mask(pixmap));
    }
}

pub fn fill_modules(target: &mut Pixmap, x: f32, y: f32, size: f32, side: usize, dark: impl Fn(usize, usize) -> bool, foreground: Color, background: Color) {
    if side == 0 || size <= 0.0 {
        return;
    }
    let cell = (size / side as f32).floor().max(1.0);
    let total = cell * side as f32;
    let origin_x = (x + (size - total) * 0.5).round();
    let origin_y = (y + (size - total) * 0.5).round();
    fill_rect(target, origin_x, origin_y, total, total, background);
    for row in 0..side {
        let mut col = 0usize;
        while col < side {
            if !dark(col, row) {
                col += 1;
                continue;
            }
            let start = col;
            while col < side && dark(col, row) {
                col += 1;
            }
            fill_rect(target, origin_x + start as f32 * cell, origin_y + row as f32 * cell, (col - start) as f32 * cell, cell, foreground);
        }
    }
}

fn fill_whole_rect(pixmap: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, color: Color) -> bool {
    let whole = |v: f32| (v - v.round()).abs() < 1e-3;
    if !(w > 0.0 && h > 0.0 && whole(x) && whole(y) && whole(x + w) && whole(y + h)) {
        return false;
    }
    let premultiplied = color.premultiply();
    let channel = |v: f32| (v * 255.0 + 0.5) as u16;
    let source = [channel(premultiplied.red()), channel(premultiplied.green()), channel(premultiplied.blue()), channel(premultiplied.alpha())];
    let keep = 255 - source[3];
    let (width, height) = (pixmap.width() as i32, pixmap.height() as i32);
    let (mut left, mut top) = ((x.round() as i32).max(0), (y.round() as i32).max(0));
    let (mut right, mut bottom) = (((x + w).round() as i32).min(width), ((y + h).round() as i32).min(height));
    if let Some(clip) = active_clip(pixmap) {
        left = left.max(clip.x0);
        top = top.max(clip.y0);
        right = right.min(clip.x1);
        bottom = bottom.min(clip.y1);
    }
    if left >= right || top >= bottom {
        return true;
    }
    if source[3] == 0 {
        return true;
    }
    let opaque = source.map(|v| v as u8);
    let stride = width as usize * 4;
    let data = pixmap.data_mut();
    for row in top..bottom {
        let start = row as usize * stride + left as usize * 4;
        let span = &mut data[start..start + (right - left) as usize * 4];
        if keep == 0 {
            span.chunks_exact_mut(4).for_each(|pixel| pixel.copy_from_slice(&opaque));
            continue;
        }
        let done = fill_span_wide(span, source, keep);
        for pixel in span[done..].chunks_exact_mut(4) {
            for (value, source) in pixel.iter_mut().zip(source) {
                *value = (source + ((*value as u16 * keep + 255) >> 8)) as u8;
            }
        }
    }
    true
}

#[cfg(target_arch = "x86_64")]
fn fill_span_wide(span: &mut [u8], source: [u16; 4], keep: u16) -> usize {
    unsafe {
        if wide_lanes() {
            fill_span_avx2(span, source, keep)
        } else {
            fill_span_sse2(span, source, keep)
        }
    }
}

#[cfg(not(target_arch = "x86_64"))]
fn fill_span_wide(_: &mut [u8], _: [u16; 4], _: u16) -> usize {
    0
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2")]
unsafe fn fill_span_sse2(span: &mut [u8], source: [u16; 4], keep: u16) -> usize {
    use std::arch::x86_64::*;
    let length = span.len() / 16 * 16;
    let zero = _mm_setzero_si128();
    let keep_v = _mm_set1_epi16(keep as i16);
    let round = _mm_set1_epi16(255);
    let [r, g, b, a] = source.map(|v| v as i16);
    let src = _mm_set_epi16(a, b, g, r, a, b, g, r);
    let blend = |dst: __m128i| _mm_add_epi16(src, _mm_srli_epi16(_mm_add_epi16(_mm_mullo_epi16(dst, keep_v), round), 8));
    let mut at = 0;
    while at < length {
        let place = span.as_mut_ptr().add(at) as *mut __m128i;
        let bytes = _mm_loadu_si128(place);
        _mm_storeu_si128(place, _mm_packus_epi16(blend(_mm_unpacklo_epi8(bytes, zero)), blend(_mm_unpackhi_epi8(bytes, zero))));
        at += 16;
    }
    length
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn fill_span_avx2(span: &mut [u8], source: [u16; 4], keep: u16) -> usize {
    use std::arch::x86_64::*;
    let length = span.len() / 32 * 32;
    let zero = _mm256_setzero_si256();
    let keep_v = _mm256_set1_epi16(keep as i16);
    let round = _mm256_set1_epi16(255);
    let [r, g, b, a] = source.map(|v| v as i16);
    let src = _mm256_set_epi16(a, b, g, r, a, b, g, r, a, b, g, r, a, b, g, r);
    let blend = |dst: __m256i| _mm256_add_epi16(src, _mm256_srli_epi16(_mm256_add_epi16(_mm256_mullo_epi16(dst, keep_v), round), 8));
    let mut at = 0;
    while at < length {
        let place = span.as_mut_ptr().add(at) as *mut __m256i;
        let bytes = _mm256_loadu_si256(place);
        _mm256_storeu_si256(place, _mm256_packus_epi16(blend(_mm256_unpacklo_epi8(bytes, zero)), blend(_mm256_unpackhi_epi8(bytes, zero))));
        at += 32;
    }
    length
}

pub fn draw_image(pixmap: &mut Pixmap, image: &Pixmap, x: f32, y: f32, w: f32, h: f32, radius: f32) {
    draw_image_faded(pixmap, image, x, y, w, h, radius, 1.0);
}

#[allow(clippy::too_many_arguments)]
pub fn draw_image_faded(pixmap: &mut Pixmap, image: &Pixmap, x: f32, y: f32, w: f32, h: f32, radius: f32, opacity: f32) {
    let downscaled = w < image.width() as f32 || h < image.height() as f32;
    let quality = if downscaled { FilterQuality::Bicubic } else { FilterQuality::Bilinear };
    draw_image_filtered(pixmap, image, x, y, w, h, radius, opacity, quality);
}

#[allow(clippy::too_many_arguments)]
pub fn draw_image_moving(pixmap: &mut Pixmap, image: &Pixmap, x: f32, y: f32, w: f32, h: f32, radius: f32, opacity: f32) {
    draw_image_filtered(pixmap, image, x, y, w, h, radius, opacity, FilterQuality::Bilinear);
}

#[allow(clippy::too_many_arguments)]
fn draw_image_filtered(pixmap: &mut Pixmap, image: &Pixmap, x: f32, y: f32, w: f32, h: f32, radius: f32, opacity: f32, quality: FilterQuality) {
    let scale = (w / image.width() as f32).max(h / image.height() as f32);
    let offset_x = x + (w - image.width() as f32 * scale) / 2.0;
    let offset_y = y + (h - image.height() as f32 * scale) / 2.0;
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.shader = Pattern::new(
        image.as_ref(),
        SpreadMode::Pad,
        quality,
        opacity.clamp(0.0, 1.0),
        Transform::from_row(scale, 0.0, 0.0, scale, offset_x, offset_y),
    );
    if let Some(path) = rounded_rect_path(x, y, w, h, radius) {
        pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), clip_mask(pixmap));
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct KeptKey {
    source: u64,
    source_w: u32,
    source_h: u32,
    w: u32,
    h: u32,
    radius: u32,
}

#[derive(Default)]
struct KeptPictures {
    pictures: HashMap<KeptKey, (Pixmap, u64), BuildHasherDefault<FastHasher>>,
    frame: u64,
}

thread_local! {
    static KEPT: RefCell<KeptPictures> = RefCell::new(KeptPictures::default());
}

pub fn next_frame() {
    KEPT.with(|kept| {
        let mut kept = kept.borrow_mut();
        let last = kept.frame;
        kept.pictures.retain(|_, (_, used)| *used == last);
        kept.frame += 1;
    });
}

pub fn forget_kept() {
    KEPT.with(|kept| kept.borrow_mut().pictures = HashMap::default());
}

#[allow(clippy::too_many_arguments)]
pub fn draw_image_kept(target: &mut Pixmap, image: &Pixmap, key: &str, x: f32, y: f32, w: f32, h: f32, radius: f32, opacity: f32) {
    if key.is_empty() {
        return draw_image_faded(target, image, x, y, w, h, radius, opacity);
    }
    let (x, y, w, h) = (x.round(), y.round(), w.round(), h.round());
    if w < 1.0 || h < 1.0 || opacity <= 0.0 {
        return;
    }
    let source = hash_bytes(key.as_bytes());
    let key = KeptKey { source, source_w: image.width(), source_h: image.height(), w: w as u32, h: h as u32, radius: (radius * 4.0).round().max(0.0) as u32 };
    KEPT.with(|kept| {
        let mut kept = kept.borrow_mut();
        let frame = kept.frame;
        if let Some((picture, used)) = kept.pictures.get_mut(&key) {
            *used = frame;
            blend_pixmap(target, picture, x as i32, y as i32, opacity);
            return;
        }
        let Some(mut picture) = Pixmap::new(key.w, key.h) else { return };
        draw_image(&mut picture, image, 0.0, 0.0, w, h, radius);
        blend_pixmap(target, &picture, x as i32, y as i32, opacity);
        kept.pictures.insert(key, (picture, frame));
    });
}

const BACKDROP_GRID: u32 = 14;

pub fn backdrop_source(image: &Pixmap) -> Pixmap {
    let n = BACKDROP_GRID;
    let mut small = Pixmap::new(n, n).unwrap();
    let (w, h) = (image.width(), image.height());
    let source = image.data();
    for gy in 0..n {
        for gx in 0..n {
            let (x0, x1) = (gx * w / n, ((gx + 1) * w / n).max(gx * w / n + 1));
            let (y0, y1) = (gy * h / n, ((gy + 1) * h / n).max(gy * h / n + 1));
            let mut sum = [0u64; 3];
            let mut count = 0u64;
            for y in (y0..y1).step_by(2) {
                for x in (x0..x1).step_by(2) {
                    let i = ((y * w + x) * 4) as usize;
                    sum[0] += source[i] as u64;
                    sum[1] += source[i + 1] as u64;
                    sum[2] += source[i + 2] as u64;
                    count += 1;
                }
            }
            let count = count.max(1) as f32;
            let (r, g, b) = (sum[0] as f32 / count, sum[1] as f32 / count, sum[2] as f32 / count);
            let gray = 0.299 * r + 0.587 * g + 0.114 * b;
            let adjust = |c: f32| ((gray + (c - gray) * 1.5) * 0.75).clamp(0.0, 255.0) as u8;
            let i = ((gy * n + gx) * 4) as usize;
            small.data_mut()[i..i + 4].copy_from_slice(&[adjust(r), adjust(g), adjust(b), 255]);
        }
    }
    small
}

thread_local! {
    static BLUR_LINE: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
    static SHADE_AMOUNTS: RefCell<Vec<[u16; 4]>> = const { RefCell::new(Vec::new()) };
}

fn box_blur(pixmap: &mut Pixmap, radius: usize, passes: usize) {
    if radius == 0 {
        return;
    }
    let (w, h) = (pixmap.width() as usize, pixmap.height() as usize);
    let data = pixmap.data_mut();
    let window = (2 * radius + 1) as u64;
    let reciprocal = ((1u64 << 32) + window - 1) / window;
    BLUR_LINE.with(|scratch| {
        let mut line = scratch.borrow_mut();
        let needed = w.max(h) * 4;
        if line.len() < needed {
            line.resize(needed, 0);
        }
        for _ in 0..passes {
            for (length, count, stride, step) in [(w, h, w * 4, 4), (h, w, 4, w * 4)] {
                for index in 0..count {
                    let base = index * stride;
                    for i in 0..length {
                        let at = base + i * step;
                        line[i * 4] = data[at] as u32;
                        line[i * 4 + 1] = data[at + 1] as u32;
                        line[i * 4 + 2] = data[at + 2] as u32;
                        line[i * 4 + 3] = data[at + 3] as u32;
                    }
                    let mut sum = [0u32; 4];
                    for i in 0..=radius.min(length - 1) {
                        for c in 0..4 {
                            sum[c] += line[i * 4 + c];
                        }
                    }
                    for i in 0..length {
                        let at = base + i * step;
                        for c in 0..4 {
                            data[at + c] = ((sum[c] as u64 * reciprocal) >> 32) as u8;
                        }
                        let add = i + radius + 1;
                        if add < length {
                            let a = add * 4;
                            sum[0] += line[a];
                            sum[1] += line[a + 1];
                            sum[2] += line[a + 2];
                            sum[3] += line[a + 3];
                        }
                        if i >= radius {
                            let r = (i - radius) * 4;
                            sum[0] -= line[r];
                            sum[1] -= line[r + 1];
                            sum[2] -= line[r + 2];
                            sum[3] -= line[r + 3];
                        }
                    }
                }
            }
        }
    });
}

fn box_blur_alpha(data: &mut [u8], w: usize, h: usize, radius: usize, passes: usize) {
    if radius == 0 || w == 0 || h == 0 {
        return;
    }
    let window = (2 * radius + 1) as u64;
    let reciprocal = ((1u64 << 32) + window - 1) / window;
    BLUR_LINE.with(|scratch| {
        let mut line = scratch.borrow_mut();
        let needed = w.max(h);
        if line.len() < needed {
            line.resize(needed, 0);
        }
        for _ in 0..passes {
            for (length, count, stride, step) in [(w, h, w, 1), (h, w, 1, w)] {
                for index in 0..count {
                    let base = index * stride;
                    for i in 0..length {
                        line[i] = data[base + i * step] as u32;
                    }
                    let mut sum = 0u32;
                    for i in 0..=radius.min(length - 1) {
                        sum += line[i];
                    }
                    for i in 0..length {
                        data[base + i * step] = ((sum as u64 * reciprocal) >> 32) as u8;
                        let add = i + radius + 1;
                        if add < length {
                            sum += line[add];
                        }
                        if i >= radius {
                            sum -= line[i - radius];
                        }
                    }
                }
            }
        }
    });
}

pub fn blurred(image: &Pixmap, radius: usize) -> Option<Pixmap> {
    let mut copy = image.clone();
    box_blur(&mut copy, radius, 3);
    let margin = (radius * 2) as u32;
    let (w, h) = (image.width().saturating_sub(2 * margin), image.height().saturating_sub(2 * margin));
    IntRect::from_xywh(margin as i32, margin as i32, w.max(1), h.max(1)).and_then(|rect| copy.clone_rect(rect))
}

#[allow(clippy::too_many_arguments)]
pub fn fill_rounded_gradient(pixmap: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, radius: f32, start: (f32, f32), end: (f32, f32), stops: &[(f32, Color)]) {
    let stops = stops.iter().map(|&(position, color)| GradientStop::new(position, color)).collect();
    let Some(shader) = LinearGradient::new(Point::from_xy(start.0, start.1), Point::from_xy(end.0, end.1), stops, SpreadMode::Pad, Transform::identity()) else {
        return;
    };
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.shader = shader;
    if let Some(path) = rounded_rect_path(x, y, w, h, radius) {
        pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), clip_mask(pixmap));
    }
}

pub fn reflect_below(target: &mut Pixmap, x0: i32, x1: i32, floor: i32, height: f32, strength: f32) {
    let (target_w, target_h) = (target.width() as i32, target.height() as i32);
    let (x0, x1) = (x0.max(0), x1.min(target_w));
    if x0 >= x1 || floor <= 0 || floor >= target_h || height < 1.0 {
        return;
    }
    let rows = (height.round() as i32).min(floor).min(target_h - floor);
    let (above, below) = target.data_mut().split_at_mut((floor * target_w) as usize * 4);
    let length = (x1 - x0) as usize * 4;
    for k in 0..rows {
        let t = (k as f32 + 0.5) / height;
        let f = (strength.clamp(0.0, 1.0) * (1.0 - t).powi(2) * 256.0).round() as u32;
        if f == 0 {
            continue;
        }
        let from = ((floor - 1 - k) * target_w + x0) as usize * 4;
        let to = (k * target_w + x0) as usize * 4;
        let out_span = &mut below[to..to + length];
        let src_span = &above[from..from + length];
        let done = reflect_span_wide(out_span, src_span, f);
        for (out, pixel) in out_span[done..].chunks_exact_mut(4).zip(src_span[done..].chunks_exact(4)) {
            let room = 255 - out[3] as u32;
            if pixel[3] == 0 || room == 0 {
                continue;
            }
            let m = (f * room * 257) >> 16;
            for c in 0..4 {
                out[c] = (out[c] as u32 + ((pixel[c] as u32 * m) >> 8)).min(255) as u8;
            }
        }
    }
}

#[cfg(target_arch = "x86_64")]
fn reflect_span_wide(out: &mut [u8], source: &[u8], f: u32) -> usize {
    unsafe {
        if wide_lanes() {
            reflect_span_avx2(out, source, f)
        } else {
            reflect_span_sse2(out, source, f)
        }
    }
}

#[cfg(not(target_arch = "x86_64"))]
fn reflect_span_wide(_: &mut [u8], _: &[u8], _: u32) -> usize {
    0
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2")]
unsafe fn reflect_span_sse2(out: &mut [u8], source: &[u8], f: u32) -> usize {
    use std::arch::x86_64::*;
    let length = out.len().min(source.len()) / 16 * 16;
    let zero = _mm_setzero_si128();
    let full = _mm_set1_epi16(255);
    let factor = _mm_set1_epi16(f as i16);
    let spread = _mm_set1_epi16(257);
    let mix = |dst: __m128i, src: __m128i| {
        let out_a = _mm_shufflehi_epi16(_mm_shufflelo_epi16(dst, 0xFF), 0xFF);
        let src_a = _mm_shufflehi_epi16(_mm_shufflelo_epi16(src, 0xFF), 0xFF);
        let room = _mm_sub_epi16(full, out_a);
        let m = _mm_mulhi_epu16(_mm_mullo_epi16(factor, room), spread);
        let m = _mm_andnot_si128(_mm_cmpeq_epi16(src_a, zero), m);
        _mm_add_epi16(dst, _mm_srli_epi16(_mm_mullo_epi16(src, m), 8))
    };
    let mut at = 0;
    while at < length {
        let src = _mm_loadu_si128(source.as_ptr().add(at) as *const __m128i);
        let dst_ptr = out.as_mut_ptr().add(at) as *mut __m128i;
        let dst = _mm_loadu_si128(dst_ptr);
        let low = mix(_mm_unpacklo_epi8(dst, zero), _mm_unpacklo_epi8(src, zero));
        let high = mix(_mm_unpackhi_epi8(dst, zero), _mm_unpackhi_epi8(src, zero));
        _mm_storeu_si128(dst_ptr, _mm_packus_epi16(low, high));
        at += 16;
    }
    length
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn reflect_span_avx2(out: &mut [u8], source: &[u8], f: u32) -> usize {
    use std::arch::x86_64::*;
    let length = out.len().min(source.len()) / 32 * 32;
    let zero = _mm256_setzero_si256();
    let full = _mm256_set1_epi16(255);
    let factor = _mm256_set1_epi16(f as i16);
    let spread = _mm256_set1_epi16(257);
    let mix = |dst: __m256i, src: __m256i| {
        let out_a = _mm256_shufflehi_epi16(_mm256_shufflelo_epi16(dst, 0xFF), 0xFF);
        let src_a = _mm256_shufflehi_epi16(_mm256_shufflelo_epi16(src, 0xFF), 0xFF);
        let room = _mm256_sub_epi16(full, out_a);
        let m = _mm256_mulhi_epu16(_mm256_mullo_epi16(factor, room), spread);
        let m = _mm256_andnot_si256(_mm256_cmpeq_epi16(src_a, zero), m);
        _mm256_add_epi16(dst, _mm256_srli_epi16(_mm256_mullo_epi16(src, m), 8))
    };
    let mut at = 0;
    while at < length {
        let src = _mm256_loadu_si256(source.as_ptr().add(at) as *const __m256i);
        let dst_ptr = out.as_mut_ptr().add(at) as *mut __m256i;
        let dst = _mm256_loadu_si256(dst_ptr);
        let low = mix(_mm256_unpacklo_epi8(dst, zero), _mm256_unpacklo_epi8(src, zero));
        let high = mix(_mm256_unpackhi_epi8(dst, zero), _mm256_unpackhi_epi8(src, zero));
        _mm256_storeu_si256(dst_ptr, _mm256_packus_epi16(low, high));
        at += 32;
    }
    length
}

#[allow(clippy::too_many_arguments)]
pub fn shade_rect(target: &mut Pixmap, x0: i32, y0: i32, x1: i32, y1: i32, color: Color, from: f32, to: f32) {
    let (target_w, target_h) = (target.width() as i32, target.height() as i32);
    let (left, right) = (x0.max(0), x1.min(target_w));
    let (top, bottom) = (y0.max(0), y1.min(target_h));
    if left >= right || top >= bottom {
        return;
    }
    let tint = color.to_color_u8();
    let tint = [tint.red() as u32, tint.green() as u32, tint.blue() as u32];
    if (from - to).abs() < 1e-4 {
        let amount = (from.clamp(0.0, 1.0) * 256.0).round() as u16;
        if amount == 0 {
            return;
        }
        let data = target.data_mut();
        for row in top..bottom {
            let start = (row * target_w + left) as usize * 4;
            let end = (row * target_w + right) as usize * 4;
            let pixels = &mut data[start..end];
            let done = shade_span_const_wide(pixels, amount, tint);
            let amount_u32 = amount as u32;
            for pixel in pixels[done..].chunks_exact_mut(4) {
                let alpha = pixel[3] as u32;
                if alpha == 0 {
                    continue;
                }
                for c in 0..3 {
                    pixel[c] = ((pixel[c] as u32 * (256 - amount_u32) + ((tint[c] * alpha * 257) >> 16) * amount_u32) >> 8) as u8;
                }
            }
        }
        return;
    }
    let span = (x1 - x0).max(1) as f32;
    SHADE_AMOUNTS.with(|buffer| {
        let mut amounts = buffer.borrow_mut();
        amounts.clear();
        amounts.extend((left..right).map(|column| {
            let t = (column - x0) as f32 / span;
            let amount = ((from + (to - from) * t).clamp(0.0, 1.0) * 256.0).round() as u16;
            [amount, amount, amount, 0]
        }));
        let data = target.data_mut();
        for row in top..bottom {
            let start = (row * target_w + left) as usize * 4;
            let end = (row * target_w + right) as usize * 4;
            let pixels = &mut data[start..end];
            let done = shade_span_wide(pixels, &amounts, tint);
            for (pixel, amount) in pixels[done..].chunks_exact_mut(4).zip(&amounts[done / 4..]) {
                let (alpha, amount) = (pixel[3] as u32, amount[0] as u32);
                if alpha == 0 || amount == 0 {
                    continue;
                }
                for c in 0..3 {
                    pixel[c] = ((pixel[c] as u32 * (256 - amount) + ((tint[c] * alpha * 257) >> 16) * amount) >> 8) as u8;
                }
            }
        }
    });
}

#[cfg(target_arch = "x86_64")]
fn shade_span_const_wide(pixels: &mut [u8], amount: u16, tint: [u32; 3]) -> usize {
    unsafe {
        if wide_lanes() {
            shade_span_const_avx2(pixels, amount, tint)
        } else {
            shade_span_const_sse2(pixels, amount, tint)
        }
    }
}

#[cfg(not(target_arch = "x86_64"))]
fn shade_span_const_wide(_: &mut [u8], _: u16, _: [u32; 3]) -> usize {
    0
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2")]
unsafe fn shade_span_const_sse2(pixels: &mut [u8], amount: u16, tint: [u32; 3]) -> usize {
    use std::arch::x86_64::*;
    let length = pixels.len() / 16 * 16;
    let zero = _mm_setzero_si128();
    let a = amount as i16;
    let k = (256 - amount) as i16;
    let amount_v = _mm_set_epi16(0, a, a, a, 0, a, a, a);
    let keep_v = _mm_set_epi16(256, k, k, k, 256, k, k, k);
    let spread = _mm_set1_epi16(257);
    let [r, g, b] = tint.map(|c| c as i16);
    let tint_v = _mm_set_epi16(0, b, g, r, 0, b, g, r);
    let shade = |px: __m128i| {
        let alpha = _mm_shufflehi_epi16(_mm_shufflelo_epi16(px, 0xFF), 0xFF);
        let ink = _mm_mulhi_epu16(_mm_mullo_epi16(alpha, tint_v), spread);
        _mm_srli_epi16(_mm_add_epi16(_mm_mullo_epi16(px, keep_v), _mm_mullo_epi16(ink, amount_v)), 8)
    };
    let mut at = 0;
    while at < length {
        let place = pixels.as_mut_ptr().add(at) as *mut __m128i;
        let four = _mm_loadu_si128(place);
        _mm_storeu_si128(place, _mm_packus_epi16(shade(_mm_unpacklo_epi8(four, zero)), shade(_mm_unpackhi_epi8(four, zero))));
        at += 16;
    }
    length
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn shade_span_const_avx2(pixels: &mut [u8], amount: u16, tint: [u32; 3]) -> usize {
    use std::arch::x86_64::*;
    let length = pixels.len() / 32 * 32;
    let zero = _mm256_setzero_si256();
    let a = amount as i16;
    let k = (256 - amount) as i16;
    let amount_v = _mm256_set_epi16(0, a, a, a, 0, a, a, a, 0, a, a, a, 0, a, a, a);
    let keep_v = _mm256_set_epi16(256, k, k, k, 256, k, k, k, 256, k, k, k, 256, k, k, k);
    let spread = _mm256_set1_epi16(257);
    let [r, g, b] = tint.map(|c| c as i16);
    let tint_v = _mm256_set_epi16(0, b, g, r, 0, b, g, r, 0, b, g, r, 0, b, g, r);
    let shade = |px: __m256i| {
        let alpha = _mm256_shufflehi_epi16(_mm256_shufflelo_epi16(px, 0xFF), 0xFF);
        let ink = _mm256_mulhi_epu16(_mm256_mullo_epi16(alpha, tint_v), spread);
        _mm256_srli_epi16(_mm256_add_epi16(_mm256_mullo_epi16(px, keep_v), _mm256_mullo_epi16(ink, amount_v)), 8)
    };
    let mut at = 0;
    while at < length {
        let place = pixels.as_mut_ptr().add(at) as *mut __m256i;
        let eight = _mm256_loadu_si256(place);
        _mm256_storeu_si256(place, _mm256_packus_epi16(shade(_mm256_unpacklo_epi8(eight, zero)), shade(_mm256_unpackhi_epi8(eight, zero))));
        at += 32;
    }
    length
}

#[cfg(target_arch = "x86_64")]
fn shade_span_wide(pixels: &mut [u8], amounts: &[[u16; 4]], tint: [u32; 3]) -> usize {
    unsafe {
        if wide_lanes() {
            shade_span_avx2(pixels, amounts, tint)
        } else {
            shade_span_sse2(pixels, amounts, tint)
        }
    }
}

#[cfg(not(target_arch = "x86_64"))]
fn shade_span_wide(_: &mut [u8], _: &[[u16; 4]], _: [u32; 3]) -> usize {
    0
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2")]
unsafe fn shade_span_sse2(pixels: &mut [u8], amounts: &[[u16; 4]], tint: [u32; 3]) -> usize {
    use std::arch::x86_64::*;
    let length = (pixels.len() / 4).min(amounts.len()) / 4 * 16;
    let zero = _mm_setzero_si128();
    let whole = _mm_set1_epi16(256);
    let spread = _mm_set1_epi16(257);
    let [r, g, b] = tint.map(|c| c as i16);
    let tint = _mm_set_epi16(0, b, g, r, 0, b, g, r);
    let shade = |pixels: __m128i, amount: __m128i| {
        let alpha = _mm_shufflehi_epi16(_mm_shufflelo_epi16(pixels, 0xFF), 0xFF);
        let ink = _mm_mulhi_epu16(_mm_mullo_epi16(alpha, tint), spread);
        let mixed = _mm_add_epi16(_mm_mullo_epi16(pixels, _mm_sub_epi16(whole, amount)), _mm_mullo_epi16(ink, amount));
        _mm_srli_epi16(mixed, 8)
    };
    let mut at = 0;
    while at < length {
        let place = pixels.as_mut_ptr().add(at) as *mut __m128i;
        let four = _mm_loadu_si128(place);
        let first = _mm_loadu_si128(amounts.as_ptr().add(at / 4) as *const __m128i);
        let second = _mm_loadu_si128(amounts.as_ptr().add(at / 4 + 2) as *const __m128i);
        let low = shade(_mm_unpacklo_epi8(four, zero), first);
        let high = shade(_mm_unpackhi_epi8(four, zero), second);
        _mm_storeu_si128(place, _mm_packus_epi16(low, high));
        at += 16;
    }
    length
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn shade_span_avx2(pixels: &mut [u8], amounts: &[[u16; 4]], tint: [u32; 3]) -> usize {
    use std::arch::x86_64::*;
    let length = (pixels.len() / 4).min(amounts.len()) / 8 * 32;
    let whole = _mm256_set1_epi16(256);
    let spread = _mm256_set1_epi16(257);
    let [r, g, b] = tint.map(|c| c as i16);
    let tint = _mm256_set_epi16(0, b, g, r, 0, b, g, r, 0, b, g, r, 0, b, g, r);
    let shade = |pixels: __m256i, amount: __m256i| {
        let alpha = _mm256_shufflehi_epi16(_mm256_shufflelo_epi16(pixels, 0xFF), 0xFF);
        let ink = _mm256_mulhi_epu16(_mm256_mullo_epi16(alpha, tint), spread);
        let mixed = _mm256_add_epi16(_mm256_mullo_epi16(pixels, _mm256_sub_epi16(whole, amount)), _mm256_mullo_epi16(ink, amount));
        _mm256_srli_epi16(mixed, 8)
    };
    let mut at = 0;
    while at < length {
        let place = pixels.as_mut_ptr().add(at);
        let first = shade(_mm256_cvtepu8_epi16(_mm_loadu_si128(place as *const __m128i)), _mm256_loadu_si256(amounts.as_ptr().add(at / 4) as *const __m256i));
        let second = shade(_mm256_cvtepu8_epi16(_mm_loadu_si128(place.add(16) as *const __m128i)), _mm256_loadu_si256(amounts.as_ptr().add(at / 4 + 4) as *const __m256i));
        let packed = _mm256_permute4x64_epi64(_mm256_packus_epi16(first, second), 0b11_01_10_00);
        _mm256_storeu_si256(place as *mut __m256i, packed);
        at += 32;
    }
    length
}

pub fn blend_pixmap_columns(target: &mut Pixmap, source: &Pixmap, x: i32, y: i32, from: i32, to: i32) {
    let (target_w, target_h) = (target.width() as i32, target.height() as i32);
    let (source_w, source_h) = (source.width() as i32, source.height() as i32);
    let (x0, y0) = ((x + from.max(0)).max(0), y.max(0));
    let (x1, y1) = ((x + to.min(source_w)).min(target_w), (y + source_h).min(target_h));
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let length = ((x1 - x0) * 4) as usize;
    let source_data = source.data();
    let target_data = target.data_mut();
    for row in y0..y1 {
        let from = (((row - y) * source_w + (x0 - x)) * 4) as usize;
        let to = ((row * target_w + x0) * 4) as usize;
        blend_span(&mut target_data[to..to + length], &source_data[from..from + length], 256);
    }
}

pub fn copy_pixmap(target: &mut Pixmap, source: &Pixmap, x: i32, y: i32) {
    let (target_w, target_h) = (target.width() as i32, target.height() as i32);
    let (source_w, source_h) = (source.width() as i32, source.height() as i32);
    let (x0, y0) = (x.max(0), y.max(0));
    let (x1, y1) = ((x + source_w).min(target_w), (y + source_h).min(target_h));
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let length = ((x1 - x0) * 4) as usize;
    let source_data = source.data();
    let target_data = target.data_mut();
    for row in y0..y1 {
        let from = (((row - y) * source_w + (x0 - x)) * 4) as usize;
        let to = ((row * target_w + x0) * 4) as usize;
        target_data[to..to + length].copy_from_slice(&source_data[from..from + length]);
    }
}

pub fn blend_pixmap(target: &mut Pixmap, source: &Pixmap, x: i32, y: i32, opacity: f32) {
    blend_pixmap_around(target, source, x, y, opacity, None);
}

fn blend_pixmap_around(target: &mut Pixmap, source: &Pixmap, x: i32, y: i32, opacity: f32, hole: Option<(i32, i32, i32, i32)>) {
    let o = (opacity.clamp(0.0, 1.0) * 256.0).round() as u32;
    if o == 0 {
        return;
    }
    let (target_w, target_h) = (target.width() as i32, target.height() as i32);
    let (source_w, source_h) = (source.width() as i32, source.height() as i32);
    let (mut x0, mut y0) = (x.max(0), y.max(0));
    let (mut x1, mut y1) = ((x + source_w).min(target_w), (y + source_h).min(target_h));
    if let Some(clip) = active_clip(target) {
        x0 = x0.max(clip.x0);
        y0 = y0.max(clip.y0);
        x1 = x1.min(clip.x1);
        y1 = y1.min(clip.y1);
    }
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let source_data = source.data();
    let target_data = target.data_mut();
    for row in y0..y1 {
        let spans = match hole {
            Some((left, top, right, bottom)) if row >= top && row < bottom && left < right => [(x0, left.clamp(x0, x1)), (right.clamp(x0, x1), x1)],
            _ => [(x0, x1), (x1, x1)],
        };
        for (start, end) in spans {
            if start >= end {
                continue;
            }
            let length = ((end - start) * 4) as usize;
            let from = (((row - y) * source_w + (start - x)) * 4) as usize;
            let to = ((row * target_w + start) * 4) as usize;
            blend_span(&mut target_data[to..to + length], &source_data[from..from + length], o);
        }
    }
}

fn blend_span(target: &mut [u8], source: &[u8], o: u32) {
    let done = blend_span_wide(target, source, o);
    for (out, pixel) in target[done..].chunks_exact_mut(4).zip(source[done..].chunks_exact(4)) {
        blend_pixel(out, pixel, o);
    }
}

#[cfg(target_arch = "x86_64")]
pub fn wide_lanes() -> bool {
    static WIDE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *WIDE.get_or_init(|| std::arch::is_x86_feature_detected!("avx2") && std::env::var_os("BSC_SSE2").is_none())
}

#[cfg(target_arch = "x86_64")]
fn blend_span_wide(target: &mut [u8], source: &[u8], o: u32) -> usize {
    unsafe {
        if wide_lanes() {
            blend_span_avx2(target, source, o)
        } else {
            blend_span_sse2(target, source, o)
        }
    }
}

#[cfg(not(target_arch = "x86_64"))]
fn blend_span_wide(_: &mut [u8], _: &[u8], _: u32) -> usize {
    0
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2")]
unsafe fn blend_span_sse2(target: &mut [u8], source: &[u8], o: u32) -> usize {
    use std::arch::x86_64::*;
    let length = target.len().min(source.len()) / 16 * 16;
    let zero = _mm_setzero_si128();
    let alpha_bits = _mm_set1_epi32(0xFF00_0000u32 as i32);
    let opacity = _mm_set1_epi16(o as i16);
    let full = _mm_set1_epi16(255);
    let rounding = _mm_set1_epi16(128);
    let spread = _mm_set1_epi16(257);
    let mix = |pixels: __m128i, under: __m128i| {
        let over = _mm_srli_epi16(_mm_mullo_epi16(pixels, opacity), 8);
        let keep = _mm_sub_epi16(full, _mm_shufflehi_epi16(_mm_shufflelo_epi16(over, 0xFF), 0xFF));
        _mm_add_epi16(over, _mm_mulhi_epu16(_mm_add_epi16(_mm_mullo_epi16(under, keep), rounding), spread))
    };
    let mut at = 0;
    while at < length {
        let pixels = _mm_loadu_si128(source.as_ptr().add(at) as *const __m128i);
        let alphas = _mm_and_si128(pixels, alpha_bits);
        if _mm_movemask_epi8(_mm_cmpeq_epi32(alphas, zero)) != 0xFFFF {
            let out = target.as_mut_ptr().add(at) as *mut __m128i;
            if o == 256 && _mm_movemask_epi8(_mm_cmpeq_epi32(alphas, alpha_bits)) == 0xFFFF {
                _mm_storeu_si128(out, pixels);
            } else {
                let under = _mm_loadu_si128(out);
                let low = mix(_mm_unpacklo_epi8(pixels, zero), _mm_unpacklo_epi8(under, zero));
                let high = mix(_mm_unpackhi_epi8(pixels, zero), _mm_unpackhi_epi8(under, zero));
                _mm_storeu_si128(out, _mm_packus_epi16(low, high));
            }
        }
        at += 16;
    }
    length
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn blend_span_avx2(target: &mut [u8], source: &[u8], o: u32) -> usize {
    use std::arch::x86_64::*;
    let length = target.len().min(source.len()) / 32 * 32;
    let zero = _mm256_setzero_si256();
    let alpha_bits = _mm256_set1_epi32(0xFF00_0000u32 as i32);
    let opacity = _mm256_set1_epi16(o as i16);
    let full = _mm256_set1_epi16(255);
    let rounding = _mm256_set1_epi16(128);
    let spread = _mm256_set1_epi16(257);
    let mix = |pixels: __m256i, under: __m256i| {
        let over = _mm256_srli_epi16(_mm256_mullo_epi16(pixels, opacity), 8);
        let keep = _mm256_sub_epi16(full, _mm256_shufflehi_epi16(_mm256_shufflelo_epi16(over, 0xFF), 0xFF));
        _mm256_add_epi16(over, _mm256_mulhi_epu16(_mm256_add_epi16(_mm256_mullo_epi16(under, keep), rounding), spread))
    };
    let mut at = 0;
    while at < length {
        let pixels = _mm256_loadu_si256(source.as_ptr().add(at) as *const __m256i);
        let alphas = _mm256_and_si256(pixels, alpha_bits);
        if _mm256_movemask_epi8(_mm256_cmpeq_epi32(alphas, zero)) != -1 {
            let out = target.as_mut_ptr().add(at) as *mut __m256i;
            if o == 256 && _mm256_movemask_epi8(_mm256_cmpeq_epi32(alphas, alpha_bits)) == -1 {
                _mm256_storeu_si256(out, pixels);
            } else {
                let under = _mm256_loadu_si256(out);
                let low = mix(_mm256_unpacklo_epi8(pixels, zero), _mm256_unpacklo_epi8(under, zero));
                let high = mix(_mm256_unpackhi_epi8(pixels, zero), _mm256_unpackhi_epi8(under, zero));
                _mm256_storeu_si256(out, _mm256_packus_epi16(low, high));
            }
        }
        at += 32;
    }
    length
}

#[cfg(target_arch = "x86_64")]
fn scale_bytes_wide(data: &mut [u8], keep: u32, add: u32) -> usize {
    unsafe {
        if wide_lanes() {
            scale_bytes_avx2(data, keep, add)
        } else {
            scale_bytes_sse2(data, keep, add)
        }
    }
}

#[cfg(not(target_arch = "x86_64"))]
fn scale_bytes_wide(_: &mut [u8], _: u32, _: u32) -> usize {
    0
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2")]
unsafe fn scale_bytes_sse2(data: &mut [u8], keep: u32, add: u32) -> usize {
    use std::arch::x86_64::*;
    let length = data.len() / 16 * 16;
    let zero = _mm_setzero_si128();
    let factor = _mm_set1_epi16(keep as i16);
    let lift = _mm_set_epi16(add as i16, 0, 0, 0, add as i16, 0, 0, 0);
    let scale = |bytes: __m128i| _mm_add_epi16(_mm_srli_epi16(_mm_mullo_epi16(bytes, factor), 8), lift);
    let mut at = 0;
    while at < length {
        let place = data.as_mut_ptr().add(at) as *mut __m128i;
        let bytes = _mm_loadu_si128(place);
        _mm_storeu_si128(place, _mm_packus_epi16(scale(_mm_unpacklo_epi8(bytes, zero)), scale(_mm_unpackhi_epi8(bytes, zero))));
        at += 16;
    }
    length
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn scale_bytes_avx2(data: &mut [u8], keep: u32, add: u32) -> usize {
    use std::arch::x86_64::*;
    let length = data.len() / 32 * 32;
    let zero = _mm256_setzero_si256();
    let factor = _mm256_set1_epi16(keep as i16);
    let a = add as i16;
    let lift = _mm256_set_epi16(a, 0, 0, 0, a, 0, 0, 0, a, 0, 0, 0, a, 0, 0, 0);
    let scale = |bytes: __m256i| _mm256_add_epi16(_mm256_srli_epi16(_mm256_mullo_epi16(bytes, factor), 8), lift);
    let mut at = 0;
    while at < length {
        let place = data.as_mut_ptr().add(at) as *mut __m256i;
        let bytes = _mm256_loadu_si256(place);
        _mm256_storeu_si256(place, _mm256_packus_epi16(scale(_mm256_unpacklo_epi8(bytes, zero)), scale(_mm256_unpackhi_epi8(bytes, zero))));
        at += 32;
    }
    length
}

#[inline]
fn blend_pixel(out: &mut [u8], pixel: &[u8], o: u32) {
    let alpha = pixel[3] as u32;
    if alpha == 0 {
        return;
    }
    if alpha == 255 && o == 256 {
        out.copy_from_slice(pixel);
        return;
    }
    let keep = 255 - ((alpha * o) >> 8);
    for c in 0..4 {
        let over = (pixel[c] as u32 * o) >> 8;
        out[c] = (over + (((out[c] as u32 * keep + 128) * 257) >> 16)).min(255) as u8;
    }
}

#[derive(Default)]
struct ScaleScratch {
    columns: Vec<(usize, usize, u32)>,
    weights: Vec<[u16; 4]>,
    row: Vec<u8>,
    alpha_row: Vec<u8>,
}

thread_local! {
    static SCALE_SCRATCH: RefCell<ScaleScratch> = RefCell::new(ScaleScratch::default());
}

#[allow(clippy::too_many_arguments)]
pub fn blend_scaled_between(target: &mut Pixmap, source: &Pixmap, x: f32, y: f32, w: f32, h: f32, opacity: f32, columns: (f32, f32)) {
    blend_scaled_around(target, source, x, y, w, h, opacity, columns, None);
}

#[allow(clippy::too_many_arguments)]
fn blend_scaled_around(target: &mut Pixmap, source: &Pixmap, x: f32, y: f32, w: f32, h: f32, opacity: f32, columns: (f32, f32), hole: Option<(i32, i32, i32, i32)>) {
    let o = (opacity.clamp(0.0, 1.0) * 256.0).round() as u32;
    if o == 0 || w < 1.0 || h < 1.0 {
        return;
    }
    let (target_w, target_h) = (target.width() as i32, target.height() as i32);
    let (source_w, source_h) = (source.width() as i32, source.height() as i32);
    let (x0, y0) = ((x.max(columns.0).round() as i32).max(0), (y.round() as i32).max(0));
    let (x1, y1) = (((x + w).min(columns.1).round() as i32).min(target_w), ((y + h).round() as i32).min(target_h));
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let span_width = (x1 - x0) as usize;
    let (scale_x, scale_y) = (source_w as f32 / w, source_h as f32 / h);
    let source_data = source.data();
    let row_bytes = source_w as usize * 4;
    SCALE_SCRATCH.with(|scratch| {
        let mut scratch = scratch.borrow_mut();
        scratch.columns.clear();
        scratch.weights.clear();
        for column in x0..x1 {
            let position = ((column as f32 + 0.5 - x) * scale_x - 0.5).clamp(0.0, (source_w - 1) as f32);
            let left = position as i32;
            let across = ((position - left as f32) * 256.0) as u32;
            scratch.columns.push(((left * 4) as usize, ((left + 1).min(source_w - 1) * 4) as usize, across));
            let weight = across as u16;
            scratch.weights.push([weight, weight, weight, weight]);
        }
        let needed = span_width * 4;
        if scratch.row.len() < needed {
            scratch.row.resize(needed, 0);
        }
        let ScaleScratch { columns, weights, row: sample_row, .. } = &mut *scratch;
        let target_data = target.data_mut();
        for row in y0..y1 {
            let position = ((row as f32 + 0.5 - y) * scale_y - 0.5).clamp(0.0, (source_h - 1) as f32);
            let top = position as usize;
            let bottom = (top + 1).min(source_h as usize - 1);
            let down = ((position - top as f32) * 256.0) as u32;
            let upper = &source_data[top * row_bytes..(top + 1) * row_bytes];
            let lower = &source_data[bottom * row_bytes..(bottom + 1) * row_bytes];
            let out_row = &mut target_data[((row * target_w + x0) * 4) as usize..((row * target_w + x1) * 4) as usize];
            let spans = match hole {
                Some((left, top, right, bottom)) if row >= top && row < bottom && left < right => {
                    let s0 = (left - x0).clamp(0, x1 - x0) as usize;
                    let s1 = (right - x0).clamp(0, x1 - x0) as usize;
                    [(0, s0), (s1, span_width)]
                }
                _ => [(0, span_width), (span_width, span_width)],
            };
            for (start, end) in spans {
                if start >= end {
                    continue;
                }
                let count = end - start;
                let bytes = count * 4;
                sample_scaled_span(&mut sample_row[..bytes], upper, lower, &columns[start..end], &weights[start..end], down);
                blend_span(&mut out_row[start * 4..end * 4], &sample_row[..bytes], o);
            }
        }
    });
}

fn sample_scaled_span(out: &mut [u8], upper: &[u8], lower: &[u8], columns: &[(usize, usize, u32)], weights: &[[u16; 4]], down: u32) {
    let done = sample_scaled_span_wide(out, upper, lower, columns, weights, down);
    let mix = |a: u32, b: u32, t: u32| {
        let (a_rb, a_ga, b_rb, b_ga) = (a & 0x00ff_00ff, (a >> 8) & 0x00ff_00ff, b & 0x00ff_00ff, (b >> 8) & 0x00ff_00ff);
        let rb = ((a_rb * (256 - t) + b_rb * t) >> 8) & 0x00ff_00ff;
        let ga = ((a_ga * (256 - t) + b_ga * t) >> 8) & 0x00ff_00ff;
        rb | (ga << 8)
    };
    for (pixel, &(left, right, across)) in out[done * 4..].chunks_exact_mut(4).zip(&columns[done..]) {
        let u0 = u32::from_le_bytes([upper[left], upper[left + 1], upper[left + 2], upper[left + 3]]);
        let u1 = u32::from_le_bytes([upper[right], upper[right + 1], upper[right + 2], upper[right + 3]]);
        let d0 = u32::from_le_bytes([lower[left], lower[left + 1], lower[left + 2], lower[left + 3]]);
        let d1 = u32::from_le_bytes([lower[right], lower[right + 1], lower[right + 2], lower[right + 3]]);
        let top = mix(u0, u1, across);
        let bottom = mix(d0, d1, across);
        pixel.copy_from_slice(&mix(top, bottom, down).to_le_bytes());
    }
}

#[cfg(target_arch = "x86_64")]
fn sample_scaled_span_wide(out: &mut [u8], upper: &[u8], lower: &[u8], columns: &[(usize, usize, u32)], weights: &[[u16; 4]], down: u32) -> usize {
    unsafe {
        if wide_lanes() {
            sample_scaled_span_avx2(out, upper, lower, columns, weights, down)
        } else {
            sample_scaled_span_sse2(out, upper, lower, columns, weights, down)
        }
    }
}

#[cfg(not(target_arch = "x86_64"))]
fn sample_scaled_span_wide(_: &mut [u8], _: &[u8], _: &[u8], _: &[(usize, usize, u32)], _: &[[u16; 4]], _: u32) -> usize {
    0
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2")]
unsafe fn sample_scaled_span_sse2(out: &mut [u8], upper: &[u8], lower: &[u8], columns: &[(usize, usize, u32)], weights: &[[u16; 4]], down: u32) -> usize {
    use std::arch::x86_64::*;
    let count = (out.len() / 4).min(columns.len()).min(weights.len()) / 4 * 4;
    let zero = _mm_setzero_si128();
    let whole = _mm_set1_epi16(256);
    let down_v = _mm_set1_epi16(down as i16);
    let inv_down_v = _mm_set1_epi16((256 - down) as i16);
    let up_ptr = upper.as_ptr();
    let lo_ptr = lower.as_ptr();
    let read_u32 = |base: *const u8, offset: usize| (base.add(offset) as *const i32).read_unaligned();
    let lerp = |a: __m128i, b: __m128i, t: __m128i, inv_t: __m128i| {
        _mm_srli_epi16(_mm_add_epi16(_mm_mullo_epi16(a, inv_t), _mm_mullo_epi16(b, t)), 8)
    };
    let mut index = 0;
    while index < count {
        let (l0, r0, _) = *columns.get_unchecked(index);
        let (l1, r1, _) = *columns.get_unchecked(index + 1);
        let (l2, r2, _) = *columns.get_unchecked(index + 2);
        let (l3, r3, _) = *columns.get_unchecked(index + 3);
        let u0 = _mm_set_epi32(read_u32(up_ptr, l3), read_u32(up_ptr, l2), read_u32(up_ptr, l1), read_u32(up_ptr, l0));
        let u1 = _mm_set_epi32(read_u32(up_ptr, r3), read_u32(up_ptr, r2), read_u32(up_ptr, r1), read_u32(up_ptr, r0));
        let d0 = _mm_set_epi32(read_u32(lo_ptr, l3), read_u32(lo_ptr, l2), read_u32(lo_ptr, l1), read_u32(lo_ptr, l0));
        let d1 = _mm_set_epi32(read_u32(lo_ptr, r3), read_u32(lo_ptr, r2), read_u32(lo_ptr, r1), read_u32(lo_ptr, r0));
        let w_lo = _mm_loadu_si128(weights.as_ptr().add(index) as *const __m128i);
        let w_hi = _mm_loadu_si128(weights.as_ptr().add(index + 2) as *const __m128i);
        let inv_lo = _mm_sub_epi16(whole, w_lo);
        let inv_hi = _mm_sub_epi16(whole, w_hi);
        let top_lo = lerp(_mm_unpacklo_epi8(u0, zero), _mm_unpacklo_epi8(u1, zero), w_lo, inv_lo);
        let top_hi = lerp(_mm_unpackhi_epi8(u0, zero), _mm_unpackhi_epi8(u1, zero), w_hi, inv_hi);
        let bot_lo = lerp(_mm_unpacklo_epi8(d0, zero), _mm_unpacklo_epi8(d1, zero), w_lo, inv_lo);
        let bot_hi = lerp(_mm_unpackhi_epi8(d0, zero), _mm_unpackhi_epi8(d1, zero), w_hi, inv_hi);
        let res_lo = lerp(top_lo, bot_lo, down_v, inv_down_v);
        let res_hi = lerp(top_hi, bot_hi, down_v, inv_down_v);
        _mm_storeu_si128(out.as_mut_ptr().add(index * 4) as *mut __m128i, _mm_packus_epi16(res_lo, res_hi));
        index += 4;
    }
    count
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn sample_scaled_span_avx2(out: &mut [u8], upper: &[u8], lower: &[u8], columns: &[(usize, usize, u32)], weights: &[[u16; 4]], down: u32) -> usize {
    use std::arch::x86_64::*;
    let count = (out.len() / 4).min(columns.len()).min(weights.len()) / 8 * 8;
    let whole = _mm256_set1_epi16(256);
    let down_v = _mm256_set1_epi16(down as i16);
    let inv_down_v = _mm256_set1_epi16((256 - down) as i16);
    let up_ptr = upper.as_ptr();
    let lo_ptr = lower.as_ptr();
    let read_u32 = |base: *const u8, offset: usize| (base.add(offset) as *const i32).read_unaligned();
    let lerp = |a: __m256i, b: __m256i, t: __m256i, inv_t: __m256i| {
        _mm256_srli_epi16(_mm256_add_epi16(_mm256_mullo_epi16(a, inv_t), _mm256_mullo_epi16(b, t)), 8)
    };
    let mut index = 0;
    while index < count {
        let load4 = |base: *const u8, start: usize, pick_right: bool| {
            let p0 = if pick_right { columns.get_unchecked(start).1 } else { columns.get_unchecked(start).0 };
            let p1 = if pick_right { columns.get_unchecked(start + 1).1 } else { columns.get_unchecked(start + 1).0 };
            let p2 = if pick_right { columns.get_unchecked(start + 2).1 } else { columns.get_unchecked(start + 2).0 };
            let p3 = if pick_right { columns.get_unchecked(start + 3).1 } else { columns.get_unchecked(start + 3).0 };
            _mm256_cvtepu8_epi16(_mm_set_epi32(read_u32(base, p3), read_u32(base, p2), read_u32(base, p1), read_u32(base, p0)))
        };
        let w0 = _mm256_loadu_si256(weights.as_ptr().add(index) as *const __m256i);
        let w1 = _mm256_loadu_si256(weights.as_ptr().add(index + 4) as *const __m256i);
        let inv0 = _mm256_sub_epi16(whole, w0);
        let inv1 = _mm256_sub_epi16(whole, w1);
        let top0 = lerp(load4(up_ptr, index, false), load4(up_ptr, index, true), w0, inv0);
        let bot0 = lerp(load4(lo_ptr, index, false), load4(lo_ptr, index, true), w0, inv0);
        let res0 = lerp(top0, bot0, down_v, inv_down_v);
        let top1 = lerp(load4(up_ptr, index + 4, false), load4(up_ptr, index + 4, true), w1, inv1);
        let bot1 = lerp(load4(lo_ptr, index + 4, false), load4(lo_ptr, index + 4, true), w1, inv1);
        let res1 = lerp(top1, bot1, down_v, inv_down_v);
        let packed = _mm256_permute4x64_epi64(_mm256_packus_epi16(res0, res1), 0b11_01_10_00);
        _mm256_storeu_si256(out.as_mut_ptr().add(index * 4) as *mut __m256i, packed);
        index += 8;
    }
    count
}

pub fn fade(target: &mut Pixmap, opacity: f32) {
    let keep = (opacity.clamp(0.0, 1.0) * 256.0).round() as u32;
    let data = target.data_mut();
    let done = scale_bytes_wide(data, keep, 0);
    for byte in &mut data[done..] {
        *byte = ((*byte as u32 * keep) >> 8) as u8;
    }
}

pub fn darken(target: &mut Pixmap, alpha: f32) {
    let keep = ((1.0 - alpha.clamp(0.0, 1.0)) * 256.0).round() as u32;
    let add = 255 - ((255 * keep) >> 8);
    let data = target.data_mut();
    let done = scale_bytes_wide(data, keep, add);
    for pixel in data[done..].chunks_exact_mut(4) {
        for c in 0..3 {
            pixel[c] = ((pixel[c] as u32 * keep) >> 8) as u8;
        }
        pixel[3] = (add + ((pixel[3] as u32 * keep) >> 8)).min(255) as u8;
    }
}

const BLUR_DOWNSCALE: f32 = 4.0;

const SHADOW_CACHE_LIMIT: usize = 6;
type ShadowKey = (u32, u32, u32, u32);

struct ShadowMask {
    width: u32,
    height: u32,
    alpha: Vec<u8>,
}

thread_local! {
    static SHADOWS: RefCell<Vec<(ShadowKey, ShadowMask)>> = const { RefCell::new(Vec::new()) };
}

pub fn forget_shadows() {
    SHADOWS.with(|cache| cache.borrow_mut().clear());
}

fn build_shadow_mask(key: ShadowKey) -> Option<ShadowMask> {
    let pad = key.3 as f32 * 1.5;
    let full_w = ((key.0 as f32 + 2.0 * pad).ceil() as u32).max(1);
    let full_h = ((key.1 as f32 + 2.0 * pad).ceil() as u32).max(1);
    let d = BLUR_DOWNSCALE;
    let small_w = (((key.0 as f32 + 2.0 * pad) / d).ceil() as u32).max(1);
    let small_h = (((key.1 as f32 + 2.0 * pad) / d).ceil() as u32).max(1);
    let mut small = Pixmap::new(small_w, small_h)?;
    fill_rounded_rect(&mut small, pad / d, pad / d, key.0 as f32 / d, key.1 as f32 / d, key.2 as f32 / d, rgba(0, 0, 0, 1.0));
    let mut small_alpha: Vec<u8> = small.data().chunks_exact(4).map(|pixel| pixel[3]).collect();
    box_blur_alpha(&mut small_alpha, small_w as usize, small_h as usize, (key.3 as f32 / d / 2.0).round().max(1.0) as usize, 3);
    let (sw, sh) = (small_w as usize, small_h as usize);
    let (fw, fh) = (full_w as usize, full_h as usize);
    let mut alpha = vec![0u8; fw * fh];
    let inv_d = 1.0 / d;
    let mut cols = Vec::with_capacity(fw);
    for col in 0..fw {
        let position = ((col as f32 + 0.5) * inv_d - 0.5).clamp(0.0, (sw - 1) as f32);
        let left = position as usize;
        let right = (left + 1).min(sw - 1);
        let across = ((position - left as f32) * 256.0) as u32;
        cols.push((left, right, across));
    }
    for row in 0..fh {
        let position = ((row as f32 + 0.5) * inv_d - 0.5).clamp(0.0, (sh - 1) as f32);
        let top = position as usize;
        let bottom = (top + 1).min(sh - 1);
        let down = ((position - top as f32) * 256.0) as u32;
        let upper = &small_alpha[top * sw..(top + 1) * sw];
        let lower = &small_alpha[bottom * sw..(bottom + 1) * sw];
        let out_row = &mut alpha[row * fw..(row + 1) * fw];
        for (out, &(left, right, across)) in out_row.iter_mut().zip(&cols) {
            let t = (upper[left] as u32 * (256 - across) + upper[right] as u32 * across) >> 8;
            let b = (lower[left] as u32 * (256 - across) + lower[right] as u32 * across) >> 8;
            *out = ((t * (256 - down) + b * down) >> 8) as u8;
        }
    }
    Some(ShadowMask { width: full_w, height: full_h, alpha })
}

fn blend_shadow_around(target: &mut Pixmap, mask: &ShadowMask, x: i32, y: i32, opacity: f32, hole: Option<(i32, i32, i32, i32)>) {
    let o = (opacity.clamp(0.0, 1.0) * 256.0).round() as u32;
    if o == 0 {
        return;
    }
    let (target_w, target_h) = (target.width() as i32, target.height() as i32);
    let (source_w, source_h) = (mask.width as i32, mask.height as i32);
    let (mut x0, mut y0) = (x.max(0), y.max(0));
    let (mut x1, mut y1) = ((x + source_w).min(target_w), (y + source_h).min(target_h));
    if let Some(clip) = active_clip(target) {
        x0 = x0.max(clip.x0);
        y0 = y0.max(clip.y0);
        x1 = x1.min(clip.x1);
        y1 = y1.min(clip.y1);
    }
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let target_data = target.data_mut();
    for row in y0..y1 {
        let spans = match hole {
            Some((left, top, right, bottom)) if row >= top && row < bottom && left < right => [(x0, left.clamp(x0, x1)), (right.clamp(x0, x1), x1)],
            _ => [(x0, x1), (x1, x1)],
        };
        for (start, end) in spans {
            if start >= end {
                continue;
            }
            let count = (end - start) as usize;
            let from = ((row - y) * source_w + (start - x)) as usize;
            let to = ((row * target_w + start) * 4) as usize;
            blend_shadow_span(&mut target_data[to..to + count * 4], &mask.alpha[from..from + count], o);
        }
    }
}

fn blend_shadow_span(target: &mut [u8], alphas: &[u8], o: u32) {
    let done = blend_shadow_span_wide(target, alphas, o);
    for (out, &alpha) in target[done * 4..].chunks_exact_mut(4).zip(&alphas[done..]) {
        if alpha == 0 {
            continue;
        }
        let sa = (alpha as u32 * o) >> 8;
        let keep = 255 - sa;
        out[0] = (((out[0] as u32 * keep + 128) * 257) >> 16) as u8;
        out[1] = (((out[1] as u32 * keep + 128) * 257) >> 16) as u8;
        out[2] = (((out[2] as u32 * keep + 128) * 257) >> 16) as u8;
        out[3] = (sa + (((out[3] as u32 * keep + 128) * 257) >> 16)).min(255) as u8;
    }
}

#[cfg(target_arch = "x86_64")]
fn blend_shadow_span_wide(target: &mut [u8], alphas: &[u8], o: u32) -> usize {
    unsafe {
        if wide_lanes() {
            blend_shadow_span_avx2(target, alphas, o)
        } else {
            blend_shadow_span_sse2(target, alphas, o)
        }
    }
}

#[cfg(not(target_arch = "x86_64"))]
fn blend_shadow_span_wide(_: &mut [u8], _: &[u8], _: u32) -> usize {
    0
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse2")]
unsafe fn blend_shadow_span_sse2(target: &mut [u8], alphas: &[u8], o: u32) -> usize {
    use std::arch::x86_64::*;
    let count = (target.len() / 4).min(alphas.len()) / 4 * 4;
    let zero = _mm_setzero_si128();
    let opacity = _mm_set1_epi16(o as i16);
    let full = _mm_set1_epi16(255);
    let rounding = _mm_set1_epi16(128);
    let spread = _mm_set1_epi16(257);
    let alpha_mask = _mm_set_epi16(-1, 0, 0, 0, -1, 0, 0, 0);
    let mix = |under: __m128i, sa: __m128i| {
        let keep = _mm_sub_epi16(full, sa);
        let over = _mm_and_si128(sa, alpha_mask);
        _mm_add_epi16(over, _mm_mulhi_epu16(_mm_add_epi16(_mm_mullo_epi16(under, keep), rounding), spread))
    };
    let mut index = 0;
    while index < count {
        let word = (alphas.as_ptr().add(index) as *const u32).read_unaligned();
        if word != 0 {
            let raw = _mm_cvtsi32_si128(word as i32);
            let a16 = _mm_unpacklo_epi8(raw, zero);
            let sa = _mm_srli_epi16(_mm_mullo_epi16(a16, opacity), 8);
            let dup = _mm_unpacklo_epi16(sa, sa);
            let sa_lo = _mm_unpacklo_epi32(dup, dup);
            let sa_hi = _mm_unpackhi_epi32(dup, dup);
            let out = target.as_mut_ptr().add(index * 4) as *mut __m128i;
            let under = _mm_loadu_si128(out);
            let low = mix(_mm_unpacklo_epi8(under, zero), sa_lo);
            let high = mix(_mm_unpackhi_epi8(under, zero), sa_hi);
            _mm_storeu_si128(out, _mm_packus_epi16(low, high));
        }
        index += 4;
    }
    count
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn blend_shadow_span_avx2(target: &mut [u8], alphas: &[u8], o: u32) -> usize {
    use std::arch::x86_64::*;
    let count = (target.len() / 4).min(alphas.len()) / 8 * 8;
    let zero128 = _mm_setzero_si128();
    let opacity128 = _mm_set1_epi16(o as i16);
    let full = _mm256_set1_epi16(255);
    let rounding = _mm256_set1_epi16(128);
    let spread = _mm256_set1_epi16(257);
    let alpha_mask = _mm256_set_epi16(-1, 0, 0, 0, -1, 0, 0, 0, -1, 0, 0, 0, -1, 0, 0, 0);
    let mix = |under: __m256i, sa: __m256i| {
        let keep = _mm256_sub_epi16(full, sa);
        let over = _mm256_and_si256(sa, alpha_mask);
        _mm256_add_epi16(over, _mm256_mulhi_epu16(_mm256_add_epi16(_mm256_mullo_epi16(under, keep), rounding), spread))
    };
    let mut index = 0;
    while index < count {
        let word = (alphas.as_ptr().add(index) as *const u64).read_unaligned();
        if word != 0 {
            let raw = _mm_cvtsi64_si128(word as i64);
            let a16 = _mm_unpacklo_epi8(raw, zero128);
            let sa = _mm_srli_epi16(_mm_mullo_epi16(a16, opacity128), 8);
            let dup0 = _mm_unpacklo_epi16(sa, sa);
            let dup1 = _mm_unpackhi_epi16(sa, sa);
            let sa0 = _mm256_set_m128i(_mm_unpackhi_epi32(dup0, dup0), _mm_unpacklo_epi32(dup0, dup0));
            let sa1 = _mm256_set_m128i(_mm_unpackhi_epi32(dup1, dup1), _mm_unpacklo_epi32(dup1, dup1));
            let out = target.as_mut_ptr().add(index * 4);
            let first = mix(_mm256_cvtepu8_epi16(_mm_loadu_si128(out as *const __m128i)), sa0);
            let second = mix(_mm256_cvtepu8_epi16(_mm_loadu_si128(out.add(16) as *const __m128i)), sa1);
            let packed = _mm256_permute4x64_epi64(_mm256_packus_epi16(first, second), 0b11_01_10_00);
            _mm256_storeu_si256(out as *mut __m256i, packed);
        }
        index += 8;
    }
    count
}

#[allow(clippy::too_many_arguments)]
pub fn draw_soft_shadow(target: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, radius: f32, blur: f32, alpha: f32) {
    let key = (w.round() as u32, h.round() as u32, radius.round() as u32, blur.round() as u32);
    let pad = key.3 as f32 * 1.5;
    SHADOWS.with(|cache| {
        let mut cache = cache.borrow_mut();
        let index = match cache.iter().position(|(k, _)| *k == key) {
            Some(index) => index,
            None => {
                let Some(shadow) = build_shadow_mask(key) else { return };
                if cache.len() >= SHADOW_CACHE_LIMIT {
                    cache.remove(0);
                }
                cache.push((key, shadow));
                cache.len() - 1
            }
        };
        let inset = key.2.max(1) as f32;
        let hole = ((x + inset).ceil() as i32, (y + inset).ceil() as i32, (x + w - inset).floor() as i32, (y + h - inset).floor() as i32);
        blend_shadow_around(target, &cache[index].1, (x - pad).round() as i32, (y - pad).round() as i32, alpha, Some(hole));
    });
}

#[allow(clippy::too_many_arguments)]
pub fn draw_soft_shadow_direct(target: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, radius: f32, blur: f32, alpha: f32) {
    let pad = blur * 1.5;
    let (small_w, small_h) = (((w + 2.0 * pad) / BLUR_DOWNSCALE).ceil() as u32, ((h + 2.0 * pad) / BLUR_DOWNSCALE).ceil() as u32);
    let Some(mut small) = Pixmap::new(small_w.max(1), small_h.max(1)) else { return };
    let d = BLUR_DOWNSCALE;
    fill_rounded_rect(&mut small, pad / d, pad / d, w / d, h / d, radius / d, rgba(0, 0, 0, alpha));
    box_blur(&mut small, (blur / d / 2.0).round().max(1.0) as usize, 3);
    draw_scaled(target, &small, x - pad, y - pad, small_w as f32 * d, small_h as f32 * d);
}

fn draw_scaled(target: &mut Pixmap, image: &Pixmap, x: f32, y: f32, w: f32, h: f32) {
    let mut paint = Paint::default();
    paint.shader = Pattern::new(
        image.as_ref(),
        SpreadMode::Pad,
        FilterQuality::Bilinear,
        1.0,
        Transform::from_row(w / image.width() as f32, 0.0, 0.0, h / image.height() as f32, x, y),
    );
    if let Some(rect) = Rect::from_xywh(x, y, w, h) {
        target.fill_rect(rect, &paint, Transform::identity(), None);
    }
}

pub fn fade_bottom(pixmap: &mut Pixmap, clear_from: usize, fade_h: f32) {
    let fade_h = fade_h.max(1.0);
    let fade_from = (clear_from as f32 - fade_h).max(0.0) as usize;
    let row_bytes = pixmap.width() as usize * 4;
    let data = pixmap.data_mut();
    if let Some(cleared) = data.get_mut(clear_from.saturating_mul(row_bytes)..) {
        cleared.fill(0);
    }
    for (row, pixels) in data.chunks_exact_mut(row_bytes).enumerate().skip(fade_from).take(clear_from.saturating_sub(fade_from)) {
        let keep = ((clear_from - row) as f32 / fade_h * 256.0).round().clamp(0.0, 256.0) as u32;
        let done = scale_bytes_wide(pixels, keep, 0);
        for byte in &mut pixels[done..] {
            *byte = ((*byte as u32 * keep) >> 8) as u8;
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_soft_shadow_scaled(target: &mut Pixmap, x: f32, y: f32, w: f32, full_w: f32, full_radius: f32, full_blur: f32, alpha: f32, hole: (f32, f32, f32, f32)) {
    let key = (full_w.round() as u32, full_w.round() as u32, full_radius.round() as u32, full_blur.round() as u32);
    let pad = key.3 as f32 * 1.5;
    let ratio = w / key.0.max(1) as f32;
    let o = (alpha.clamp(0.0, 1.0) * 256.0).round() as u32;
    if o == 0 {
        return;
    }
    SHADOWS.with(|cache| {
        let mut cache = cache.borrow_mut();
        let index = match cache.iter().position(|(k, _)| *k == key) {
            Some(index) => index,
            None => {
                let Some(shadow) = build_shadow_mask(key) else { return };
                if cache.len() >= SHADOW_CACHE_LIMIT {
                    cache.remove(0);
                }
                cache.push((key, shadow));
                cache.len() - 1
            }
        };
        let mask = &cache[index].1;
        let side = mask.width as f32 * ratio;
        if side < 1.0 {
            return;
        }
        let (dx, dy) = (x - pad * ratio, y - pad * ratio);
        let (target_w, target_h) = (target.width() as i32, target.height() as i32);
        let (source_w, source_h) = (mask.width as i32, mask.height as i32);
        let (x0, y0) = ((dx.round() as i32).max(0), (dy.round() as i32).max(0));
        let (x1, y1) = (((dx + side).round() as i32).min(target_w), ((dy + side).round() as i32).min(target_h));
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let span_width = (x1 - x0) as usize;
        let hole = (hole.0.ceil() as i32, hole.1.ceil() as i32, hole.2.floor() as i32, hole.3.floor() as i32);
        let (scale_x, scale_y) = (source_w as f32 / side, source_h as f32 / side);
        let sw = source_w as usize;
        SCALE_SCRATCH.with(|scratch| {
            let mut scratch = scratch.borrow_mut();
            scratch.columns.clear();
            for column in x0..x1 {
                let position = ((column as f32 + 0.5 - dx) * scale_x - 0.5).clamp(0.0, (source_w - 1) as f32);
                let left = position as usize;
                let right = (left + 1).min(sw - 1);
                let across = ((position - left as f32) * 256.0) as u32;
                scratch.columns.push((left, right, across));
            }
            if scratch.alpha_row.len() < span_width {
                scratch.alpha_row.resize(span_width, 0);
            }
            let ScaleScratch { columns, alpha_row, .. } = &mut *scratch;
            let target_data = target.data_mut();
            for row in y0..y1 {
                let position = ((row as f32 + 0.5 - dy) * scale_y - 0.5).clamp(0.0, (source_h - 1) as f32);
                let top = position as usize;
                let bottom = (top + 1).min(source_h as usize - 1);
                let down = ((position - top as f32) * 256.0) as u32;
                let upper = &mask.alpha[top * sw..(top + 1) * sw];
                let lower = &mask.alpha[bottom * sw..(bottom + 1) * sw];
                let out_row = &mut target_data[((row * target_w + x0) * 4) as usize..((row * target_w + x1) * 4) as usize];
                let spans = if row >= hole.1 && row < hole.3 && hole.0 < hole.2 {
                    let s0 = (hole.0 - x0).clamp(0, x1 - x0) as usize;
                    let s1 = (hole.2 - x0).clamp(0, x1 - x0) as usize;
                    [(0, s0), (s1, span_width)]
                } else {
                    [(0, span_width), (span_width, span_width)]
                };
                for (start, end) in spans {
                    if start >= end {
                        continue;
                    }
                    let count = end - start;
                    for (out_a, &(left, right, across)) in alpha_row[..count].iter_mut().zip(&columns[start..end]) {
                        let t = (upper[left] as u32 * (256 - across) + upper[right] as u32 * across) >> 8;
                        let b = (lower[left] as u32 * (256 - across) + lower[right] as u32 * across) >> 8;
                        *out_a = ((t * (256 - down) + b * down) >> 8) as u8;
                    }
                    blend_shadow_span(&mut out_row[start * 4..end * 4], &alpha_row[..count], o);
                }
            }
        });
    });
}

pub fn draw_reflection(target: &mut Pixmap, image: &Pixmap, x: f32, y: f32, w: f32, h: f32, radius: f32, strength: f32) {
    let (layer_w, layer_h) = ((w.round() as u32).max(1), (h.round() as u32).max(1));
    let Some(mut layer) = Pixmap::new(layer_w, layer_h) else { return };
    let scale = (w / image.width() as f32).max(w / image.height() as f32);
    let offset_x = (w - image.width() as f32 * scale) / 2.0;
    let offset_y = (w - image.height() as f32 * scale) / 2.0;
    let mut paint = Paint::default();
    paint.anti_alias = true;
    let quality = FilterQuality::Bilinear;
    paint.shader = Pattern::new(
        image.as_ref(),
        SpreadMode::Pad,
        quality,
        1.0,
        Transform::from_row(scale, 0.0, 0.0, -scale, offset_x, w - offset_y),
    );
    if let Some(path) = rounded_rect_path(0.0, 0.0, layer_w as f32, layer_h as f32 + radius, radius) {
        layer.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }
    let row_bytes = layer_w as usize * 4;
    for (row, pixels) in layer.data_mut().chunks_exact_mut(row_bytes).enumerate() {
        let t = (row as f32 + 0.5) / layer_h as f32;
        let keep = (strength.clamp(0.0, 1.0) * (1.0 - t).powi(2) * 256.0).round() as u32;
        let done = scale_bytes_wide(pixels, keep, 0);
        for byte in &mut pixels[done..] {
            *byte = ((*byte as u32 * keep) >> 8) as u8;
        }
    }
    blend_pixmap(target, &layer, x.round() as i32, y.round() as i32, 1.0);
}

pub fn pixmap_from_rgba(width: u32, height: u32, mut data: Vec<u8>) -> Option<Pixmap> {
    for pixel in data.chunks_exact_mut(4) {
        let a = pixel[3] as u16;
        if a < 255 {
            for c in &mut pixel[..3] {
                *c = ((*c as u16 * a + 127) / 255) as u8;
            }
        }
    }
    Pixmap::from_vec(data, tiny_skia::IntSize::from_wh(width, height)?)
}

pub fn stroke_circle(pixmap: &mut Pixmap, cx: f32, cy: f32, radius: f32, width: f32, color: Color) {
    if let Some(path) = PathBuilder::from_circle(cx, cy, radius) {
        let stroke = Stroke { width, ..Stroke::default() };
        pixmap.stroke_path(&path, &solid(color), &stroke, Transform::identity(), clip_mask(pixmap));
    }
}

pub fn fill_circle_image(pixmap: &mut Pixmap, image: &Pixmap, cx: f32, cy: f32, radius: f32, alpha: f32) {
    let Some(path) = PathBuilder::from_circle(cx, cy, radius) else { return };
    let side = image.width().max(1) as f32;
    let scale = radius * 2.0 / side;
    let transform = Transform::from_row(scale, 0.0, 0.0, scale, cx - radius, cy - radius);
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.shader = Pattern::new(image.as_ref(), SpreadMode::Pad, FilterQuality::Bicubic, alpha.clamp(0.0, 1.0), transform);
    pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), clip_mask(pixmap));
}

pub fn set_rect(pixmap: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, color: Color) {
    let (mut x0, mut y0, mut x1, mut y1) = (x, y, x + w, y + h);
    if let Some(clip) = active_clip(pixmap) {
        x0 = x0.max(clip.x0 as f32);
        y0 = y0.max(clip.y0 as f32);
        x1 = x1.min(clip.x1 as f32);
        y1 = y1.min(clip.y1 as f32);
    }
    if let Some(rect) = Rect::from_ltrb(x0, y0, x1, y1) {
        let mut paint = solid(color);
        paint.blend_mode = tiny_skia::BlendMode::Source;
        paint.anti_alias = false;
        pixmap.fill_rect(rect, &paint, Transform::identity(), None);
    }
}

pub fn copy_rows(target: &mut Pixmap, source: &Pixmap, x: usize, top: usize) {
    let (target_w, source_w) = (target.width() as usize, source.width() as usize);
    let width = source_w.min(target_w.saturating_sub(x));
    let rows = (target.height() as usize).min(source.height() as usize);
    let (from, to) = (source.data(), target.data_mut());
    for y in top..rows {
        let start = y * source_w * 4;
        let at = (y * target_w + x) * 4;
        to[at..at + width * 4].copy_from_slice(&from[start..start + width * 4]);
    }
}

pub fn fill_checker(pixmap: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, cell: f32) {
    let side = (cell.round().max(2.0) as u32) * 2;
    let Some(mut tile) = Pixmap::new(side, side) else { return };
    let half = (side / 2) as f32;
    tile.fill(ink(0.05));
    for (tx, ty) in [(0.0, 0.0), (half, half)] {
        if let Some(rect) = Rect::from_xywh(tx, ty, half, half) {
            tile.fill_rect(rect, &solid(ink(0.11)), Transform::identity(), None);
        }
    }
    let mut paint = Paint::default();
    paint.shader = Pattern::new(tile.as_ref(), SpreadMode::Repeat, FilterQuality::Nearest, 1.0, Transform::from_translate(x, y));
    if let Some(rect) = Rect::from_xywh(x, y, w, h) {
        pixmap.fill_rect(rect, &paint, Transform::identity(), clip_mask(pixmap));
    }
}

pub fn copy_area(pixmap: &Pixmap, x: i32, y: i32, w: i32, h: i32) -> Option<Pixmap> {
    let (x0, y0) = (x.max(0), y.max(0));
    let (x1, y1) = ((x + w).min(pixmap.width() as i32), (y + h).min(pixmap.height() as i32));
    IntRect::from_xywh(x0, y0, (x1 - x0).max(0) as u32, (y1 - y0).max(0) as u32).and_then(|rect| pixmap.clone_rect(rect))
}

pub fn put_area(target: &mut Pixmap, copy: &Pixmap, x: i32, y: i32) {
    let target_w = target.width() as i32;
    let (w, h) = (copy.width() as i32, copy.height() as i32);
    let rows = h.min(target.height() as i32 - y);
    let width = w.min(target_w - x);
    if rows <= 0 || width <= 0 || x < 0 || y < 0 {
        return;
    }
    let data = target.data_mut();
    for row in 0..rows {
        let start = (((y + row) * target_w + x) * 4) as usize;
        let from = (row * w * 4) as usize;
        data[start..start + width as usize * 4].copy_from_slice(&copy.data()[from..from + width as usize * 4]);
    }
}

pub fn arrive_strips(target: &mut Pixmap, under: &Pixmap, ax: i32, ay: i32, strips: &[(i32, i32, f32, i32)]) {
    let target_w = target.width() as i32;
    let (w, h) = (under.width() as i32, under.height() as i32);
    let mut drawn: Vec<u8> = Vec::new();
    for &(top, height, alpha, drop) in strips {
        let (from, to) = (top.max(ay), (top + height).min(ay + h));
        if to <= from || alpha >= 1.0 && drop == 0 {
            continue;
        }
        let a = (alpha.clamp(0.0, 1.0) * 256.0).round() as u32;
        let row_bytes = (w * 4) as usize;
        drawn.clear();
        let data = target.data_mut();
        for y in from..to {
            let start = ((y * target_w + ax) * 4) as usize;
            drawn.extend_from_slice(&data[start..start + row_bytes]);
            let under_start = ((y - ay) * w * 4) as usize;
            data[start..start + row_bytes].copy_from_slice(&under.data()[under_start..under_start + row_bytes]);
        }
        if a == 0 {
            continue;
        }
        for y in (from + drop)..to {
            let source = ((y - drop - from) as usize) * row_bytes;
            let start = ((y * target_w + ax) * 4) as usize;
            for x in 0..w as usize {
                let pixel = &drawn[source + x * 4..source + x * 4 + 4];
                if pixel[3] == 0 {
                    continue;
                }
                let out = &mut data[start + x * 4..start + x * 4 + 4];
                let keep = 256 - ((pixel[3] as u32 * a) >> 8);
                for c in 0..4 {
                    out[c] = (((pixel[c] as u32 * a) >> 8) + ((out[c] as u32 * keep) >> 8)).min(255) as u8;
                }
            }
        }
    }
}

pub fn blend_pixmap_scaled(target: &mut Pixmap, source: &Pixmap, cx: f32, cy: f32, scale: f32, opacity: f32) {
    let paint = tiny_skia::PixmapPaint { opacity: opacity.clamp(0.0, 1.0), blend_mode: tiny_skia::BlendMode::SourceOver, quality: tiny_skia::FilterQuality::Bilinear };
    let transform = tiny_skia::Transform::from_translate(cx, cy).pre_scale(scale, scale).pre_translate(-cx, -cy);
    target.draw_pixmap(0, 0, source.as_ref(), &paint, transform, None);
}


#[cfg(test)]
mod tests {
    use super::*;

    fn random_source(seed: u64) -> impl FnMut() -> u64 {
        let mut seed = seed;
        move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        }
    }

    fn random_pixels(random: &mut impl FnMut() -> u64, count: usize) -> Vec<u8> {
        let mut pixels = vec![0u8; count * 4];
        let mut kind = 0;
        for (i, pixel) in pixels.chunks_exact_mut(4).enumerate() {
            if i % 9 == 0 {
                kind = random() % 4;
            }
            let alpha = match kind {
                0 => 0,
                1 => 255,
                _ => (random() % 256) as u8,
            };
            for channel in &mut pixel[..3] {
                *channel = (random() % (alpha as u64 + 1)) as u8;
            }
            pixel[3] = alpha;
        }
        pixels
    }

    #[test]
    fn wide_blend_matches_pixel_blend() {
        let mut random = random_source(0x2545_F491_4F6C_DD1D);
        let count = 301;
        let source = random_pixels(&mut random, count);
        let under = random_pixels(&mut random, count);
        for o in (0..=256).step_by(7).chain([255, 256]) {
            let mut expected = under.clone();
            for (out, pixel) in expected.chunks_exact_mut(4).zip(source.chunks_exact(4)) {
                blend_pixel(out, pixel, o);
            }
            let mut got = under.clone();
            blend_span(&mut got, &source, o);
            assert_eq!(got, expected, "opacity {o}");
            #[cfg(target_arch = "x86_64")]
            {
                let mut narrow = under.clone();
                let done = unsafe { blend_span_sse2(&mut narrow, &source, o) };
                assert_eq!(narrow[..done], expected[..done], "SSE2, opacity {o}");
                if std::arch::is_x86_feature_detected!("avx2") {
                    let mut wide = under.clone();
                    let done = unsafe { blend_span_avx2(&mut wide, &source, o) };
                    assert_eq!(wide[..done], expected[..done], "AVX2, opacity {o}");
                }
            }
        }
    }

    #[test]
    fn wide_fade_and_darken_match() {
        let mut random = random_source(0x9E37_79B9_7F4A_7C15);
        let (w, h) = (37u32, 11u32);
        let pixels = random_pixels(&mut random, (w * h) as usize);
        for amount in [0.0f32, 0.13, 0.5, 0.77, 1.0] {
            let keep = (amount * 256.0).round() as u32;
            let mut faded = Pixmap::from_vec(pixels.clone(), tiny_skia::IntSize::from_wh(w, h).unwrap()).unwrap();
            fade(&mut faded, amount);
            let expected: Vec<u8> = pixels.iter().map(|&b| ((b as u32 * keep) >> 8) as u8).collect();
            assert_eq!(faded.data(), &expected[..], "fade {amount}");

            let keep = ((1.0 - amount) * 256.0).round() as u32;
            let add = 255 - ((255 * keep) >> 8);
            let mut darkened = Pixmap::from_vec(pixels.clone(), tiny_skia::IntSize::from_wh(w, h).unwrap()).unwrap();
            darken(&mut darkened, amount);
            let mut expected = pixels.clone();
            for pixel in expected.chunks_exact_mut(4) {
                for c in 0..3 {
                    pixel[c] = ((pixel[c] as u32 * keep) >> 8) as u8;
                }
                pixel[3] = (add + ((pixel[3] as u32 * keep) >> 8)).min(255) as u8;
            }
            assert_eq!(darkened.data(), &expected[..], "darken {amount}");
        }
    }

    #[test]
    fn whole_rect_matches_tiny_skia() {
        let mut random = random_source(0x5151_7777_0000_1234);
        let (w, h) = (40u32, 30u32);
        let pixels = random_pixels(&mut random, (w * h) as usize);
        let colors = [rgba(255, 255, 255, 0.26), rgba(255, 255, 255, 0.95), rgba(10, 200, 90, 1.0), rgba(0, 0, 0, 0.78), rgba(250, 60, 120, 0.5), rgba(1, 2, 3, 0.0)];
        let rects = [(3.0f32, 4.0f32, 2.0f32, 17.0f32), (-5.0, -2.0, 12.0, 9.0), (30.0, 20.0, 20.0, 20.0), (0.0, 0.0, 40.0, 30.0), (7.0, 7.0, 1.0, 1.0)];
        for color in colors {
            for (x, y, rw, rh) in rects {
                let size = tiny_skia::IntSize::from_wh(w, h).unwrap();
                let mut ours = Pixmap::from_vec(pixels.clone(), size).unwrap();
                let mut theirs = Pixmap::from_vec(pixels.clone(), size).unwrap();
                let taken = fill_whole_rect(&mut ours, x, y, rw, rh, color);
                assert!(taken || rw * rh > 4096.0);
                theirs.fill_rect(Rect::from_xywh(x, y, rw, rh).unwrap(), &solid(color), Transform::identity(), None);
                assert_eq!(ours.data(), theirs.data(), "{color:?} at {x},{y} {rw}x{rh}");
            }
        }
        let mut ours = Pixmap::from_vec(pixels.clone(), tiny_skia::IntSize::from_wh(w, h).unwrap()).unwrap();
        assert!(!fill_whole_rect(&mut ours, 2.5, 3.0, 4.0, 5.0, rgba(255, 255, 255, 0.5)));
        assert_eq!(ours.data(), &pixels[..]);
    }

    #[test]
    fn wide_shade_matches_pixel_shade() {
        let mut random = random_source(0x0F0F_1234_ABCD_9876);
        let (w, h) = (53u32, 5u32);
        let pixels = random_pixels(&mut random, (w * h) as usize);
        for (color, from, to) in [(Color::BLACK, 0.0f32, 0.42), (rgba(200, 120, 40, 1.0), 0.7, 0.7), (rgba(16, 16, 16, 1.0), 0.3, 0.0)] {
            let mut shaded = Pixmap::from_vec(pixels.clone(), tiny_skia::IntSize::from_wh(w, h).unwrap()).unwrap();
            shade_rect(&mut shaded, 3, 1, 50, 5, color, from, to);
            let tint = color.to_color_u8();
            let tint = [tint.red() as u32, tint.green() as u32, tint.blue() as u32];
            let mut expected = pixels.clone();
            for row in 1..5usize {
                for column in 3..50usize {
                    let t = (column as i32 - 3) as f32 / 47.0;
                    let amount = ((from + (to - from) * t).clamp(0.0, 1.0) * 256.0).round() as u32;
                    let pixel = &mut expected[(row * w as usize + column) * 4..][..4];
                    let alpha = pixel[3] as u32;
                    if alpha == 0 || amount == 0 {
                        continue;
                    }
                    for c in 0..3 {
                        pixel[c] = ((pixel[c] as u32 * (256 - amount) + ((tint[c] * alpha * 257) >> 16) * amount) >> 8) as u8;
                    }
                }
            }
            assert_eq!(shaded.data(), &expected[..]);
        }
    }

    #[test]
    fn kept_picture_matches_drawn_picture() {
        let mut random = random_source(0x1234_5678_9ABC_DEF1);
        let mut image = Pixmap::new(96, 96).unwrap();
        for pixel in image.data_mut().chunks_exact_mut(4) {
            pixel.copy_from_slice(&[(random() % 256) as u8, (random() % 256) as u8, (random() % 256) as u8, 255]);
        }
        let mut ground = Pixmap::new(120, 100).unwrap();
        ground.fill(Color::from_rgba8(30, 60, 90, 255));
        let mut drawn = ground.clone();
        draw_image(&mut drawn, &image, 13.0, 9.0, 61.0, 61.0, 8.0);
        let mut kept = ground.clone();
        next_frame();
        draw_image_kept(&mut kept, &image, "test", 13.0, 9.0, 61.0, 61.0, 8.0, 1.0);
        let mut again = ground.clone();
        draw_image_kept(&mut again, &image, "test", 13.0, 9.0, 61.0, 61.0, 8.0, 1.0);
        let largest = drawn.data().iter().zip(kept.data()).map(|(a, b)| (*a as i32 - *b as i32).abs()).max().unwrap();
        assert!(largest <= 1, "largest channel difference {largest}");
        assert_eq!(kept.data(), again.data());
        next_frame();
        next_frame();
        KEPT.with(|kept| assert!(kept.borrow().pictures.is_empty()));
    }

    #[test]
    fn wide_shadow_matches_pixel_shadow() {
        let mut random = random_source(0xABCD_1234_5678_9EF0);
        let count = 131;
        let under = random_pixels(&mut random, count);
        let alphas: Vec<u8> = (0..count).map(|i| if i % 11 == 0 { 0 } else { (random() % 256) as u8 }).collect();
        for o in [0u32, 1, 64, 128, 200, 255, 256] {
            let mut expected = under.clone();
            for (out, &alpha) in expected.chunks_exact_mut(4).zip(&alphas) {
                if alpha == 0 {
                    continue;
                }
                let sa = (alpha as u32 * o) >> 8;
                let keep = 255 - sa;
                out[0] = (((out[0] as u32 * keep + 128) * 257) >> 16) as u8;
                out[1] = (((out[1] as u32 * keep + 128) * 257) >> 16) as u8;
                out[2] = (((out[2] as u32 * keep + 128) * 257) >> 16) as u8;
                out[3] = (sa + (((out[3] as u32 * keep + 128) * 257) >> 16)).min(255) as u8;
            }
            let mut got = under.clone();
            blend_shadow_span(&mut got, &alphas, o);
            assert_eq!(got, expected, "shadow opacity {o}");
            #[cfg(target_arch = "x86_64")]
            {
                let mut narrow = under.clone();
                let done = unsafe { blend_shadow_span_sse2(&mut narrow, &alphas, o) };
                assert_eq!(narrow[..done * 4], expected[..done * 4], "shadow SSE2 {o}");
                if std::arch::is_x86_feature_detected!("avx2") {
                    let mut wide = under.clone();
                    let done = unsafe { blend_shadow_span_avx2(&mut wide, &alphas, o) };
                    assert_eq!(wide[..done * 4], expected[..done * 4], "shadow AVX2 {o}");
                }
            }
        }
    }

    #[test]
    fn wide_reflect_matches_pixel_reflect() {
        let mut random = random_source(0x1357_2468_9ACE_BDF0);
        let count = 97;
        let src = random_pixels(&mut random, count);
        let dst = random_pixels(&mut random, count);
        for f in [1u32, 37, 128, 255, 256] {
            let mut expected = dst.clone();
            for (out, pixel) in expected.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
                let room = 255 - out[3] as u32;
                if pixel[3] == 0 || room == 0 {
                    continue;
                }
                let m = (f * room * 257) >> 16;
                for c in 0..4 {
                    out[c] = (out[c] as u32 + ((pixel[c] as u32 * m) >> 8)).min(255) as u8;
                }
            }
            #[cfg(target_arch = "x86_64")]
            {
                let mut narrow = dst.clone();
                let done = unsafe { reflect_span_sse2(&mut narrow, &src, f) };
                assert_eq!(narrow[..done], expected[..done], "reflect SSE2 {f}");
                if std::arch::is_x86_feature_detected!("avx2") {
                    let mut wide = dst.clone();
                    let done = unsafe { reflect_span_avx2(&mut wide, &src, f) };
                    assert_eq!(wide[..done], expected[..done], "reflect AVX2 {f}");
                }
            }
        }
    }

    #[test]
    fn wide_scaled_sample_matches_scalar() {
        let mut random = random_source(0xCAFE_BABE_1234_5678);
        let src_w = 41usize;
        let upper = random_pixels(&mut random, src_w);
        let lower = random_pixels(&mut random, src_w);
        let out_w = 67usize;
        let mut cols = Vec::with_capacity(out_w);
        let mut weights = Vec::with_capacity(out_w);
        for i in 0..out_w {
            let pos = (i as f32 * (src_w as f32 / out_w as f32)).clamp(0.0, (src_w - 1) as f32);
            let left = pos as usize;
            let right = (left + 1).min(src_w - 1);
            let across = ((pos - left as f32) * 256.0) as u32;
            cols.push((left * 4, right * 4, across));
            let w = across as u16;
            weights.push([w, w, w, w]);
        }
        let mix = |a: u32, b: u32, t: u32| {
            let (a_rb, a_ga, b_rb, b_ga) = (a & 0x00ff_00ff, (a >> 8) & 0x00ff_00ff, b & 0x00ff_00ff, (b >> 8) & 0x00ff_00ff);
            let rb = ((a_rb * (256 - t) + b_rb * t) >> 8) & 0x00ff_00ff;
            let ga = ((a_ga * (256 - t) + b_ga * t) >> 8) & 0x00ff_00ff;
            rb | (ga << 8)
        };
        for down in [0u32, 63, 128, 255] {
            let mut expected = vec![0u8; out_w * 4];
            for (pixel, &(left, right, across)) in expected.chunks_exact_mut(4).zip(&cols) {
                let u0 = u32::from_le_bytes([upper[left], upper[left + 1], upper[left + 2], upper[left + 3]]);
                let u1 = u32::from_le_bytes([upper[right], upper[right + 1], upper[right + 2], upper[right + 3]]);
                let d0 = u32::from_le_bytes([lower[left], lower[left + 1], lower[left + 2], lower[left + 3]]);
                let d1 = u32::from_le_bytes([lower[right], lower[right + 1], lower[right + 2], lower[right + 3]]);
                pixel.copy_from_slice(&mix(mix(u0, u1, across), mix(d0, d1, across), down).to_le_bytes());
            }
            let mut got = vec![0u8; out_w * 4];
            sample_scaled_span(&mut got, &upper, &lower, &cols, &weights, down);
            assert_eq!(got, expected, "scaled sample {down}");
            #[cfg(target_arch = "x86_64")]
            {
                let mut narrow = vec![0u8; out_w * 4];
                let done = unsafe { sample_scaled_span_sse2(&mut narrow, &upper, &lower, &cols, &weights, down) };
                assert_eq!(narrow[..done * 4], expected[..done * 4], "scaled SSE2 {down}");
                if std::arch::is_x86_feature_detected!("avx2") {
                    let mut wide = vec![0u8; out_w * 4];
                    let done = unsafe { sample_scaled_span_avx2(&mut wide, &upper, &lower, &cols, &weights, down) };
                    assert_eq!(wide[..done * 4], expected[..done * 4], "scaled AVX2 {down}");
                }
            }
        }
    }

    #[test]
    fn box_blur_reciprocal_matches_division() {
        for radius in [1usize, 2, 5, 12, 24] {
            let window = (2 * radius + 1) as u64;
            let reciprocal = ((1u64 << 32) + window - 1) / window;
            for sum in 0..=(255 * window) {
                assert_eq!((sum * reciprocal) >> 32, sum / window);
            }
        }
    }

    #[test]
    fn fill_modules_draws_exact_pattern() {
        let mut frame = Pixmap::new(12, 12).unwrap();
        frame.fill(Color::from_rgba8(0, 0, 0, 255));
        let fg = Color::from_rgba8(10, 20, 30, 255);
        let bg = Color::from_rgba8(240, 240, 240, 255);
        fill_modules(&mut frame, 1.0, 1.0, 9.0, 3, |col, row| (col + row) % 2 == 0, fg, bg);
        let pixel = |px: usize, py: usize| {
            let at = (py * 12 + px) * 4;
            [frame.data()[at], frame.data()[at + 1], frame.data()[at + 2], frame.data()[at + 3]]
        };
        assert_eq!(pixel(2, 2), [10, 20, 30, 255]);
        assert_eq!(pixel(5, 2), [240, 240, 240, 255]);
        assert_eq!(pixel(5, 5), [10, 20, 30, 255]);
    }
}
