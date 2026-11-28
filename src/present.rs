pub fn copy_opaque(pixels: &[u8], out: &mut [u32]) {
    let count = out.len().min(pixels.len() / 4);
    let (pixels, out) = (&pixels[..count * 4], &mut out[..count]);
    #[cfg(target_arch = "x86_64")]
    {
        if std::is_x86_feature_detected!("avx2") {
            return unsafe { copy_avx2(pixels, out) };
        }
        if std::is_x86_feature_detected!("ssse3") {
            return unsafe { copy_ssse3(pixels, out) };
        }
    }
    copy_plain(pixels, out);
}

fn copy_plain(pixels: &[u8], out: &mut [u32]) {
    for (out, pixel) in out.iter_mut().zip(pixels.chunks_exact(4)) {
        *out = (pixel[0] as u32) << 16 | (pixel[1] as u32) << 8 | pixel[2] as u32;
    }
}

#[cfg(target_arch = "x86_64")]
const SHUFFLE: [i8; 16] = [2, 1, 0, -1, 6, 5, 4, -1, 10, 9, 8, -1, 14, 13, 12, -1];

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "ssse3")]
unsafe fn copy_ssse3(pixels: &[u8], out: &mut [u32]) {
    use std::arch::x86_64::*;
    let shuffle = _mm_loadu_si128(SHUFFLE.as_ptr().cast());
    let whole = out.len() / 4 * 4;
    let (source, target) = (pixels.as_ptr(), out.as_mut_ptr());
    let mut at = 0;
    while at < whole {
        let four = _mm_loadu_si128(source.add(at * 4).cast());
        _mm_storeu_si128(target.add(at).cast(), _mm_shuffle_epi8(four, shuffle));
        at += 4;
    }
    copy_plain(&pixels[whole * 4..], &mut out[whole..]);
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn copy_avx2(pixels: &[u8], out: &mut [u32]) {
    use std::arch::x86_64::*;
    let shuffle = _mm256_broadcastsi128_si256(_mm_loadu_si128(SHUFFLE.as_ptr().cast()));
    let whole = out.len() / 8 * 8;
    let (source, target) = (pixels.as_ptr(), out.as_mut_ptr());
    let mut at = 0;
    while at < whole {
        let eight = _mm256_loadu_si256(source.add(at * 4).cast());
        _mm256_storeu_si256(target.add(at).cast(), _mm256_shuffle_epi8(eight, shuffle));
        at += 8;
    }
    copy_plain(&pixels[whole * 4..], &mut out[whole..]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_path_gives_the_same_pixels() {
        let pixels: Vec<u8> = (0..4 * 37).map(|index| (index * 7 % 256) as u8).collect();
        let mut plain = vec![0u32; 37];
        copy_plain(&pixels, &mut plain);
        assert_eq!(plain[1], (pixels[4] as u32) << 16 | (pixels[5] as u32) << 8 | pixels[6] as u32);
        let mut fast = vec![0u32; 37];
        copy_opaque(&pixels, &mut fast);
        assert_eq!(fast, plain);
        #[cfg(target_arch = "x86_64")]
        if std::is_x86_feature_detected!("ssse3") {
            let mut four = vec![0u32; 37];
            unsafe { copy_ssse3(&pixels, &mut four) };
            assert_eq!(four, plain);
        }
    }
}
