use std::cell::RefCell;
use tiny_skia::{Mask, Pixmap};

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Clip {
    pub(crate) x0: i32,
    pub(crate) y0: i32,
    pub(crate) x1: i32,
    pub(crate) y1: i32,
    pub(crate) fade: i32,
    width: u32,
    height: u32,
}

thread_local! {
    static CLIPS: RefCell<Vec<Clip>> = const { RefCell::new(Vec::new()) };
    static CLIP_MASK: RefCell<Option<(Clip, Mask)>> = const { RefCell::new(None) };
}

pub fn push_clip(pixmap: &Pixmap, x: f32, y: f32, w: f32, h: f32) {
    push_clip_faded(pixmap, x, y, w, h, 0.0);
}

pub fn push_clip_faded(pixmap: &Pixmap, x: f32, y: f32, w: f32, h: f32, fade: f32) {
    let (width, height) = (pixmap.width(), pixmap.height());
    let mut clip = Clip {
        x0: (x.round() as i32).clamp(0, width as i32),
        y0: (y.round() as i32).clamp(0, height as i32),
        x1: ((x + w).round() as i32).clamp(0, width as i32),
        y1: ((y + h).round() as i32).clamp(0, height as i32),
        fade: fade.round().max(0.0) as i32,
        width,
        height,
    };
    CLIPS.with(|clips| {
        let mut clips = clips.borrow_mut();
        if let Some(outer) = clips.last().filter(|outer| outer.width == width && outer.height == height) {
            clip.x0 = clip.x0.max(outer.x0);
            clip.y0 = clip.y0.max(outer.y0);
            clip.x1 = clip.x1.min(outer.x1);
            clip.y1 = clip.y1.min(outer.y1);
        }
        clip.x1 = clip.x1.max(clip.x0);
        clip.y1 = clip.y1.max(clip.y0);
        clips.push(clip);
    });
}

pub fn pop_clip() {
    CLIPS.with(|clips| {
        clips.borrow_mut().pop();
    });
}

pub fn forget_mask() {
    CLIP_MASK.with(|slot| {
        *slot.borrow_mut() = None;
    });
}

pub(crate) fn active_clip(pixmap: &Pixmap) -> Option<Clip> {
    CLIPS.with(|clips| clips.borrow().last().copied()).filter(|clip| clip.width == pixmap.width() && clip.height == pixmap.height())
}

pub(crate) fn clip_mask<'a>(pixmap: &Pixmap) -> Option<&'a Mask> {
    let clip = active_clip(pixmap)?;
    CLIP_MASK.with(|slot| {
        let mut slot = slot.borrow_mut();
        let fresh = !matches!(&*slot, Some((built, _)) if *built == clip);
        if fresh {
            let mut mask = match slot.take() {
                Some((_, mask)) if mask.width() == clip.width && mask.height() == clip.height => mask,
                _ => Mask::new(clip.width, clip.height)?,
            };
            let data = mask.data_mut();
            data.fill(0);
            for row in clip.y0..clip.y1 {
                let start = row as usize * clip.width as usize;
                data[start + clip.x0 as usize..start + clip.x1 as usize].fill(255);
            }
            *slot = Some((clip, mask));
        }
        let mask: *const Mask = &slot.as_ref()?.1;
        Some(unsafe { &*mask })
    })
}
