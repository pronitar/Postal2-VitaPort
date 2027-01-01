use std::hash::{Hash, Hasher};
use std::sync::Arc;

use p2_assets::{Font, read_font};

use p2_math::{Rotator, Vector};
use rustc_hash::{FxHashMap, FxHasher};
use crate::native_id::Native;
use crate::Prop;
use crate::enums::ERenderStyle;
use crate::interp::{float, truthy};
use crate::natives::float_arg;
use crate::{Error, InteractionOrder, LoaderRef, ObjectId, ObjectStore, Value, Vm};

const CHAR_WIDTH: f32 = 8.0;
const CHAR_HEIGHT: f32 = 16.0;

#[derive(Debug, Clone, PartialEq)]
pub enum CanvasItem {
    Tile { material: Arc<str>, position: [f32; 2], size: [f32; 2], uv: [f32; 4], color: [u8; 4], style: u8 },
    Text { text: String, position: [f32; 2], scale: [f32; 2], color: [u8; 4], font: Option<Arc<str>> },
    Actor { actor: ObjectId, clear_z: bool, fov: f32, location: Vector, rotation: Rotator, scale: Vector },
}

#[derive(Default)]
pub(crate) struct Canvas {
    pub(crate) object: Option<ObjectId>,
    items: Vec<CanvasItem>,
    spare80: Vec<CanvasItem>,
    actors_only81: bool,
    clear_next: bool,
    paths: FxHashMap<ObjectId, Arc<str>>,
    fonts: FxHashMap<ObjectId, Option<Arc<Font>>>,
    hud_inset: f32,
    text_metrics020: Vec<Option<TextMetrics020>>,
}

#[derive(PartialEq, Eq, Hash)]
struct TextStyle020 {
    font: ObjectId,
    params: [u32; 3],
}

struct TextMetrics020 {
    style: TextStyle020,
    text: Arc<str>,
    size: [f32; 2],
}

impl<L: LoaderRef> Vm<L> {
    pub fn set_hud_inset(&mut self, inset: f32) {
        self.media.canvas.hud_inset = inset;
    }

    fn size_canvas(&mut self, canvas: ObjectId, width: f32, height: f32) {
        for (property, value) in [(Prop::SizeX, Value::Int(width as i32)), (Prop::SizeY, Value::Int(height as i32))] {
            self.store.set(canvas, property, value);
        }
        for (property, value) in [(Prop::ClipX, width), (Prop::ClipY, height)] {
            self.store.set(canvas, property, Value::Float(value));
        }
    }

    pub fn viewmodel_items81(&mut self, controller: ObjectId, width: f32, height: f32) -> Result<Vec<CanvasItem>, Error> {
        let old=std::mem::replace(&mut self.media.canvas.actors_only81,true);
        let result=self.render_hud(controller,width,height);
        self.media.canvas.actors_only81=old;
        result
    }

    pub fn render_hud(&mut self, controller: ObjectId, width: f32, height: f32) -> Result<Vec<CanvasItem>, Error> {
        let hud = self.store.object_of(controller, Prop::myHUD);
        let canvas = match self.media.canvas.object {
            Some(canvas) => canvas,
            None => {
                let class = self.find_class("Engine", "Canvas")?;
                let canvas = self.new_object(class, None);
                self.media.canvas.object = Some(canvas);
                canvas
            }
        };
        self.event(canvas, crate::states::Event::Reset, Vec::new())?;
        self.size_canvas(canvas, width, height);
        if let Some(viewport) = self.viewport() {
            self.store.set(canvas, Prop::Viewport, Value::Object(Some(viewport)));
        }
        self.media.canvas.items.clear();
        self.media.canvas.clear_next = false;
        self.process_interactions("Process_PreRender", Value::Object(Some(canvas)), InteractionOrder::LocalFirst)?;
        if let Some(hud) = hud {
            let inset = self.media.canvas.hud_inset.clamp(0.0, width / 2.0).floor();
            if inset > 0.0 {
                self.size_canvas(canvas, width - 2.0 * inset, height);
            }
            let first = self.media.canvas.items.len();
            self.event(hud, crate::states::Event::PostRender, [Value::Object(Some(canvas))])?;
            if inset > 0.0 {
                inset_hud_items(&mut self.media.canvas.items[first..], inset, width - 2.0 * inset);
                self.size_canvas(canvas, width, height);
            }
        }
        self.process_interactions("Process_PostRender", Value::Object(Some(canvas)), InteractionOrder::LocalFirst)?;
        let next = std::mem::take(&mut self.media.canvas.spare80);
        Ok(std::mem::replace(&mut self.media.canvas.items, next))
    }

    pub fn recycle_canvas80(&mut self,mut items:Vec<CanvasItem>){
        items.clear();
        if items.capacity()<=4096{self.media.canvas.spare80=items;}
    }
    fn load_font(&mut self, font: ObjectId) {
        if self.media.canvas.fonts.contains_key(&font) {
            return;
        }
        let path = self.store.object(font).path.clone();
        let found = match self.export_of(font) {
            Some((package, export)) => {
                let loaded = self.loader.package(package);
                read_font(&loaded.package, &loaded.data, &loaded.package.exports[export]).ok().map(Arc::new)
            }
            None => {
                if let Some((pkg,name))=path.split_once('.') && let Some(file)=self.loader.find(pkg)
                  && file.extension().is_some_and(|ext|ext.eq_ignore_ascii_case("utx")){
                    p2_package::LoadedPackage::media600(file,name,|p,b,i| read_font(p,b,&p.exports[i]).ok().map(Arc::new))
                }else{self.side_export(&path).and_then(|(side, export)| read_font(&side.package, &side.data, &side.package.exports[export]).ok().map(Arc::new))}
            },
        };
        self.media.canvas.fonts.insert(font, found);
    }

    pub(crate) fn canvas_native(&mut self, native: Native, this: Option<ObjectId>, args: &mut [Value]) -> Result<Option<Value>, Error> {
        let font = match native {
            Native::StrLen | Native::TextSize | Native::DrawTextClipped | Native::DrawText => {
                let id = this.and_then(|canvas| self.store.object_of(canvas, Prop::Font));
                if let Some(id) = id {
                    self.load_font(id);
                }
                id
            }
            _ => None,
        };
        self.media.canvas.native(&mut self.store, native, this, args, font)
    }
}

impl Canvas {
    fn canvas_path(paths: &mut FxHashMap<ObjectId, Arc<str>>, store: &ObjectStore, object: ObjectId) -> Arc<str> {
        let path = store.object(object).path.as_str();
        if let Some(kept) = paths.get(&object)
            && &**kept == path
        {
            return kept.clone();
        }
        let kept: Arc<str> = Arc::from(path);
        paths.insert(object, kept.clone());
        kept
    }

    fn canvas_font<'a>(fonts: &'a FxHashMap<ObjectId, Option<Arc<Font>>>, store: &ObjectStore, canvas: ObjectId, font: Option<ObjectId>) -> CanvasFont<'a> {
        let scale = [store.float_of(canvas, Prop::FontScaleX), store.float_of(canvas, Prop::FontScaleY)].map(|s| if s == 0.0 { 1.0 } else { s });
        let font = font.and_then(|id| fonts.get(&id)?.as_deref().map(|data| (id, data)));
        CanvasFont { font, scale, space_x: store.float_of(canvas, Prop::SpaceX) }
    }

    fn text_size020(cache: &mut Vec<Option<TextMetrics020>>, font: &CanvasFont<'_>, args: &[Value]) -> [f32; 2] {
        let Some(Value::Str(text)) = args.first() else { return font.size("") };
        const SLOTS: usize = 64;
        // The small cache retains neither oversized transient strings nor font
        // objects. Each hit checks the entire key, including float bit patterns.
        // Short counters and labels repeat across frames. One- and two-byte
        // strings are cheaper to measure directly, as are fallback ASCII runs.
        let Some((id, _)) = font.font.filter(|_| (3..=96).contains(&text.len())) else {
            return font.size(text);
        };
        let style = TextStyle020 { font: id, params: [font.scale[0], font.scale[1], font.space_x].map(f32::to_bits) };
        let mut hash = FxHasher::default();
        style.hash(&mut hash);
        text.hash(&mut hash);
        let index = hash.finish() as usize % SLOTS;
        if cache.is_empty() {
            cache.resize_with(SLOTS, || None);
        }
        let slot = &mut cache[index];
        if let Some(kept) = slot && kept.style == style && kept.text.as_ref() == text.as_ref() {
            return kept.size;
        }
        let size = font.size(text);
        *slot = Some(TextMetrics020 { style, text: Arc::clone(text), size });
        size
    }

    #[expect(clippy::unnecessary_wraps, reason = "every native dispatcher has this shape: `natives::call` returns its result")]
    fn native(&mut self, store: &mut ObjectStore, native: Native, this: Option<ObjectId>, args: &mut [Value], font: Option<ObjectId>) -> Result<Option<Value>, Error> {
        let Some(canvas) = this else { return Ok(None) };
        let float_of = |store: &ObjectStore, property: Prop| store.float_of(canvas, property);
        let string = |args: &[Value]| match args.first() {
            Some(Value::Str(text)) => text.to_string(),
            _ => String::new(),
        };
        let color = |store: &mut ObjectStore| store.color_of(canvas, Prop::DrawColor).unwrap_or([255; 4]);
        let style = |store: &ObjectStore| match store.get(canvas, Prop::Style) {
            Some(Value::Byte(style)) => style,
            _ => 1,
        };
        match native {
            Native::StrLen | Native::TextSize => {
                let font = Self::canvas_font(&self.fonts, store, canvas, font);
                let [width, height] = Self::text_size020(&mut self.text_metrics020, &font, args);
                for (slot, value) in args.iter_mut().skip(1).zip([width, height]) {
                    *slot = Value::Float(value);
                }
            }
            // Retail cuts a glyph at the clip edge; we draw it whole, as dropping it hid text in tight menus.
            Native::DrawTextClipped if self.actors_only81 => return Ok(None),
            Native::DrawTextClipped => {
                let text = string(args);
                let font = Self::canvas_font(&self.fonts, store, canvas, font);
                let (org, clip) = ([float_of(store, Prop::OrgX), float_of(store, Prop::OrgY)], [float_of(store, Prop::ClipX), float_of(store, Prop::ClipY)]);
                let (x, y) = (float_of(store, Prop::CurX).round(), float_of(store, Prop::CurY).round());
                let (kept, start) = clip_text(x, &font.glyphs(&text).collect::<Vec<_>>(), clip[0]);
                let height = font.size(&text)[1];
                if let Some(start) = start.filter(|_| ERenderStyle::from_byte(style(store)) != Some(ERenderStyle::None) && y < clip[1] && y + height > 0.0) {
                    let color = color(store);
                    let path = font.font.as_ref().map(|(id, _)| Self::canvas_path(&mut self.paths, store, *id));
                    self.items.push(CanvasItem::Text { text: kept, position: [org[0] + start, org[1] + y], scale: font.scale, color, font: path });
                }
            }
            Native::DrawText => {
                let text=match args.first() {Some(Value::Str(t))=>t.as_ref(),_=>""};
                let font = Self::canvas_font(&self.fonts, store, canvas, font);
                let [width, height] = Self::text_size020(&mut self.text_metrics020, &font, args);
                if !self.actors_only81 {
                let position = [float_of(store, Prop::OrgX) + float_of(store, Prop::CurX), float_of(store, Prop::OrgY) + float_of(store, Prop::CurY)];
                let x = if store.flag_of(canvas, Prop::bCenter) {
                    float_of(store, Prop::OrgX) + (float_of(store, Prop::ClipX) - width) / 2.0
                } else {
                    position[0]
                };
                if ERenderStyle::from_byte(style(store)) != Some(ERenderStyle::None) {
                    let color = color(store);
                    let path = font.font.as_ref().map(|(id, _)| Self::canvas_path(&mut self.paths, store, *id));
                    self.items.push(CanvasItem::Text { text:text.to_owned(), position: [x, position[1]], scale: font.scale, color, font: path });
                }
                }
                if args.get(1).is_some_and(truthy) {
                    store.set(canvas, Prop::CurX, Value::Float(0.0));
                    store.set(canvas, Prop::CurY, Value::Float(float_of(store, Prop::CurY) + height));
                } else {
                    store.set(canvas, Prop::CurX, Value::Float(float_of(store, Prop::CurX) + width));
                }
                store.set(canvas, Prop::CurYL, Value::Float(height));
            }
            Native::DrawTileClipped => {
                let material = match args.first() {
                    Some(&Value::Object(Some(material))) => material,
                    _ => return Ok(None),
                };
                let clip = [float_of(store, Prop::ClipX), float_of(store, Prop::ClipY)];
                let at = [float_of(store, Prop::CurX), float_of(store, Prop::CurY)];
                let size = [float_arg(args, 1), float_arg(args, 2)];
                // In the viewmodel pass the script still observes the clipped
                // cursor, but UVs and the draw origin are never consumed.
                let clipped = if self.actors_only81 {
                    clip_tile_geometry(at, size, clip, |_, _| {})
                } else {
                    let uv = [float_arg(args, 3), float_arg(args, 4), float_arg(args, 5), float_arg(args, 6)];
                    clip_tile(at, size, uv, clip).map(|(at, size, uv)| {
                        let style = style(store);
                        if ERenderStyle::from_byte(style) != Some(ERenderStyle::None) {
                            let material = Self::canvas_path(&mut self.paths, store, material);
                            let position = [float_of(store, Prop::OrgX) + at[0], float_of(store, Prop::OrgY) + at[1]];
                            let color = color(store);
                            self.items.push(CanvasItem::Tile { material, position, size, uv, color, style });
                        }
                        (at, size)
                    })
                };
                if let Some((at, size)) = clipped {
                    store.set(canvas, Prop::CurX, Value::Float(at[0] + size[0] + float_of(store, Prop::SpaceX)));
                    store.set(canvas, Prop::CurYL, Value::Float(float_of(store, Prop::CurYL).max(size[1])));
                }
            }
            Native::DrawTile => {
                let material = match args.first() {
                    Some(&Value::Object(Some(material))) => material,
                    _ => return Ok(None),
                };
                let size = [float_arg(args, 1), float_arg(args, 2)];
                if !self.actors_only81 {
                    let style = style(store);
                    if ERenderStyle::from_byte(style) != Some(ERenderStyle::None) {
                        let material = Self::canvas_path(&mut self.paths, store, material);
                        let position = [float_of(store, Prop::OrgX) + float_of(store, Prop::CurX), float_of(store, Prop::OrgY) + float_of(store, Prop::CurY)];
                        let color = color(store);
                        self.items.push(CanvasItem::Tile { material, position, size, uv: [float_arg(args, 3), float_arg(args, 4), float_arg(args, 5), float_arg(args, 6)], color, style });
                    }
                }
                store.set(canvas, Prop::CurX, Value::Float(float_of(store, Prop::CurX) + size[0]));
                store.set(canvas, Prop::CurYL, Value::Float(size[1]));
            }
            Native::DrawActor => {
                let clears = args.get(2).is_some_and(truthy);
                if let Some(&Value::Object(Some(actor))) = args.first() {
                    let clear_z = clears || std::mem::take(&mut self.clear_next);
                    let fov = args.get(3).map_or(0.0, float);
                    let draw_scale = store.float_of(actor, Prop::DrawScale);
                    let scale = store.vector(actor, Prop::DrawScale3D).map(|s| s * draw_scale);
                    let (location, rotation) = (store.location(actor), store.rotation(actor));
                    self.items.push(CanvasItem::Actor { actor, clear_z, fov, location, rotation, scale });
                } else if clears {
                    self.clear_next = true;
                }
            }
            _ => {}
        }
        Ok(None)
    }
}

struct CanvasFont<'a> {
    font: Option<(ObjectId, &'a Font)>,
    scale: [f32; 2],
    space_x: f32,
}

impl CanvasFont<'_> {
    fn glyphs<'a>(&'a self, text: &'a str) -> impl Iterator<Item = (char, f32)> + 'a {
        glyph_advances(self.font.map(|(_, font)| font), text, self.scale[0], self.space_x)
    }

    fn size(&self, text: &str) -> [f32; 2] {
        match &self.font {
            Some((_, font)) => {
                let mut width = -0.0_f32;
                let mut height = 0.0_f32;
                let mut previous = None;
                let mut color_bytes = 0;
                for c in text.chars() {
                    let glyph = font.glyph(c);
                    // The original height pass includes the characters of a color code.
                    if let Some(glyph) = glyph {
                        height = height.max(glyph.v_size as f32);
                    }
                    if color_bytes > 0 {
                        color_bytes -= 1;
                    } else if c == '\u{1b}' {
                        color_bytes = 3;
                    } else if let Some(glyph) = glyph {
                        let advance = (glyph.u_size as f32 * self.scale[0]).trunc()
                            + self.space_x + font.kerning as f32;
                        if let Some(previous) = previous.replace(advance) {
                            width += previous;
                        }
                    }
                }
                if let Some(previous) = previous {
                    width += previous - (self.space_x + font.kerning as f32);
                }
                [width, (height * self.scale[1]).trunc()]
            }
            None => [text.chars().count() as f32 * CHAR_WIDTH * self.scale[0], CHAR_HEIGHT * self.scale[1]],
        }
    }
}

#[test]
fn cached_text_metrics_follow_font_and_canvas_style() {
    fn font(width: i32) -> Arc<Font> {
        let glyph = p2_assets::FontCharacter { start_u: 0, start_v: 0, u_size: width, v_size: 10, texture: 0 };
        Arc::new(Font { characters: vec![glyph; 128], textures: vec![], kerning: 1, remap: vec![], is_remapped: false })
    }
    let mut canvas = Canvas::default();
    for (id, width, scale, spacing) in [(1, 3, [1., 1.], 0.), (2, 5, [1., 1.], 0.), (2, 5, [1.5, 1.], 0.), (2, 5, [1.5, 2.], 2.)] {
        let data = font(width);
        let style = CanvasFont { font: Some((ObjectId::from_index(id), &data)), scale, space_x: spacing };
        for text in ["1", "300", "Бой💥", "nine text", "xyz\u{1b}ABCzz", &"a".repeat(97)] {
            let args = [Value::Str(Arc::from(text))];
            let expected = style.size(text).map(f32::to_bits);
            for _ in 0..2 {
                let size = Canvas::text_size020(&mut canvas.text_metrics020, &style, &args);
                assert_eq!(size.map(f32::to_bits), expected);
            }
            if text == "300" {
                assert!(canvas.text_metrics020.iter().flatten().any(|entry| entry.text.as_ref() == text));
            }
        }
    }
    assert!(canvas.text_metrics020.iter().flatten().all(|entry| (3..=96).contains(&entry.text.len())));
}

fn glyph_advances<'a>(font: Option<&'a Font>, text: &'a str, scale: f32, space_x: f32) -> impl Iterator<Item = (char, f32)> + 'a {
    let spacing = font.map_or(0.0, |font| space_x + font.kerning as f32);
    let mut chars = text.chars();
    let mut glyphs = std::iter::from_fn(move || {
        loop {
            let c = chars.next()?;
            let Some(font) = font else { return Some((c, (CHAR_WIDTH * scale).trunc())) };
            if c == '\u{1b}' {
                chars.nth(2);
            } else if let Some(g) = font.glyph(c) {
                return Some((c, (g.u_size as f32 * scale).trunc() + space_x + font.kerning as f32));
            }
        }
    })
    .peekable();
    std::iter::from_fn(move || {
        let (c, advance) = glyphs.next()?;
        Some((c, if glyphs.peek().is_some() { advance } else { advance - spacing }))
    })
}

fn inset_hud_items(items: &mut [CanvasItem], inset: f32, narrowed: f32) {
    for item in items {
        match item {
            CanvasItem::Tile { position, size, uv, .. } if size[0] > 0.0 && position[0] <= 0.0 && position[0] + size[0] >= narrowed => {
                let per_pixel = uv[2] / size[0];
                uv[0] -= inset * per_pixel;
                uv[2] += 2.0 * inset * per_pixel;
                size[0] += 2.0 * inset;
            }
            CanvasItem::Tile { position, .. } | CanvasItem::Text { position, .. } => position[0] += inset,
            CanvasItem::Actor { .. } => {}
        }
    }
}

enum TileCut {
    Start { cut: f32, size: f32 },
    End { keep: f32, size: f32 },
}

fn clip_tile(at: [f32; 2], size: [f32; 2], mut uv: [f32; 4], clip: [f32; 2]) -> Option<([f32; 2], [f32; 2], [f32; 4])> {
    let (at, size) = clip_tile_geometry(at, size, clip, |axis, cut| match cut {
        TileCut::Start { cut, size } => {
            let texels = uv[axis + 2] * cut / size;
            uv[axis] += texels;
            uv[axis + 2] -= texels;
        }
        TileCut::End { keep, size } => uv[axis + 2] *= keep / size,
    })?;
    Some((at, size, uv))
}

#[inline]
fn clip_tile_geometry(mut at: [f32; 2], mut size: [f32; 2], clip: [f32; 2], mut on_cut: impl FnMut(usize, TileCut)) -> Option<([f32; 2], [f32; 2])> {
    for axis in 0..2 {
        if size[axis] <= 0.0 {
            return None;
        }
        if at[axis] < 0.0 {
            let cut = (-at[axis]).min(size[axis]);
            on_cut(axis, TileCut::Start { cut, size: size[axis] });
            size[axis] -= cut;
            at[axis] = 0.0;
        }
        if at[axis] + size[axis] > clip[axis] {
            let keep = (clip[axis] - at[axis]).max(0.0);
            // This also rejects NaNs, as did the denominator check in clip_tile.
            let size_before = size.get(axis).copied().filter(|&s| s > 0.0)?;
            on_cut(axis, TileCut::End { keep, size: size_before });
            size[axis] = keep;
        }
    }
    (size[0] > 0.0 && size[1] > 0.0).then_some((at, size))
}

fn clip_text(mut x: f32, glyphs: &[(char, f32)], clip: f32) -> (String, Option<f32>) {
    let (mut kept, mut start) = (String::new(), None);
    for &(c, width) in glyphs {
        if x + width > 0.0 && x < clip {
            start.get_or_insert(x);
            kept.push(c);
        }
        x += width;
    }
    (kept, start)
}

pub fn call_slots(items: &[CanvasItem]) -> Vec<usize> {
    let mut slots: Vec<usize> = Vec::new();
    let mut previous = None;
    for item in items {
        if let CanvasItem::Actor { clear_z, fov, .. } = *item {
            let slot = match slots.last() {
                Some(&last) if previous == Some(fov) && !clear_z => last,
                Some(&last) => last + 1,
                None => 0,
            };
            slots.push(slot);
            previous = Some(fov);
        } else {
            previous = None;
        }
    }
    slots
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlotPlan {
    pub fov: f32,
    pub clear_z: bool,
}

pub fn slot_plans(items: &[CanvasItem]) -> Vec<SlotPlan> {
    let calls = items.iter().filter_map(|item| match *item {
        CanvasItem::Actor { clear_z, fov, .. } => Some(SlotPlan { fov, clear_z }),
        _ => None,
    });
    let mut plans = Vec::new();
    for (plan, slot) in calls.zip(call_slots(items)) {
        if slot == plans.len() {
            plans.push(plan);
        }
    }
    plans
}

#[cfg(test)]
mod slot_tests {
    use super::{CanvasItem, SlotPlan, call_slots, slot_plans};
    use crate::ObjectId;

    #[test]
    fn back_to_back_calls_share_a_slot() {
        let call = |clear_z: bool, fov: f32| CanvasItem::Actor { actor: ObjectId::from_index(1), clear_z, fov, location: [0.0; 3].into(), rotation: [0; 3].into(), scale: [1.0; 3].into() };
        let text = CanvasItem::Text { text: String::new(), position: [0.0; 2], scale: [1.0; 2], color: [0; 4], font: None };
        let items = [call(false, 0.0), call(false, 0.0), call(false, 0.0), text, call(false, 0.0), call(true, 0.0), call(false, 60.0)];
        assert_eq!(call_slots(&items), [0, 0, 0, 1, 2, 3]);
    }

    #[test]
    fn each_slot_takes_the_fov_and_clear_z_of_its_first_call() {
        let call = |clear_z: bool, fov: f32| CanvasItem::Actor { actor: ObjectId::from_index(1), clear_z, fov, location: [0.0; 3].into(), rotation: [0; 3].into(), scale: [1.0; 3].into() };
        let text = || CanvasItem::Text { text: String::new(), position: [0.0; 2], scale: [1.0; 2], color: [0; 4], font: None };
        let plan = |fov: f32, clear_z: bool| SlotPlan { fov, clear_z };
        let cases = [
            (vec![call(true, 85.0)], vec![plan(85.0, true)]),
            (vec![call(true, 80.0), call(true, 85.0)], vec![plan(80.0, true), plan(85.0, true)]),
            (vec![call(true, 85.0), call(false, 85.0)], vec![plan(85.0, true)]),
            (vec![call(true, 85.0), call(false, 60.0)], vec![plan(85.0, true), plan(60.0, false)]),
            (vec![call(true, 85.0), text(), call(false, 85.0)], vec![plan(85.0, true), plan(85.0, false)]),
        ];
        for (items, plans) in cases {
            assert_eq!(slot_plans(&items), plans, "{items:?}");
        }
    }
}

#[cfg(test)]
mod clip_tests {
    use super::{CanvasItem, clip_text, clip_tile, clip_tile_geometry, inset_hud_items};

    #[test]
    fn only_a_tile_across_the_narrowed_canvas_fills_the_window() {
        let tile = |position: [f32; 2], size: [f32; 2], uv: [f32; 4]| CanvasItem::Tile { material: "t".into(), position, size, uv, color: [255; 4], style: 1 };
        let text = |position: [f32; 2]| CanvasItem::Text { text: "a".to_owned(), position, scale: [1.0; 2], color: [255; 4], font: None };
        let mut items = vec![tile([0.0, 0.0], [100.0, 50.0], [0.0, 0.0, 200.0, 100.0]), tile([0.0, 0.0], [20.0, 20.0], [0.0, 0.0, 20.0, 20.0]), tile([80.0, 0.0], [20.0, 20.0], [0.0, 0.0, 20.0, 20.0]), text([5.0, 5.0])];
        inset_hud_items(&mut items, 10.0, 100.0);
        assert_eq!(items, vec![tile([0.0, 0.0], [120.0, 50.0], [-20.0, 0.0, 240.0, 100.0]), tile([10.0, 0.0], [20.0, 20.0], [0.0, 0.0, 20.0, 20.0]), tile([90.0, 0.0], [20.0, 20.0], [0.0, 0.0, 20.0, 20.0]), text([15.0, 5.0])]);
    }

    #[test]
    fn clipped_tiles_are_cut_to_the_clip_box() {
        assert_eq!(clip_tile([90.0, 0.0], [20.0, 10.0], [0.0, 0.0, 64.0, 32.0], [100.0, 5.0]), Some(([90.0, 0.0], [10.0, 5.0], [0.0, 0.0, 32.0, 16.0])));
        assert_eq!(clip_tile([-5.0, 0.0], [20.0, 10.0], [0.0, 0.0, 64.0, 32.0], [100.0, 100.0]), Some(([0.0, 0.0], [15.0, 10.0], [16.0, 0.0, 48.0, 32.0])));
        assert_eq!(clip_tile([120.0, 0.0], [20.0, 10.0], [0.0, 0.0, 64.0, 32.0], [100.0, 100.0]), None);
    }

    #[test]
    fn viewmodel_tile_cursor_matches_visually_clipped_tile() {
        fn reference(mut at: [f32; 2], mut size: [f32; 2], mut uv: [f32; 4], clip: [f32; 2]) -> Option<([f32; 2], [f32; 2], [f32; 4])> {
            for axis in 0..2 {
                if size[axis] <= 0.0 {
                    return None;
                }
                if at[axis] < 0.0 {
                    let cut = (-at[axis]).min(size[axis]);
                    let texels = uv[axis + 2] * cut / size[axis];
                    uv[axis] += texels;
                    uv[axis + 2] -= texels;
                    size[axis] -= cut;
                    at[axis] = 0.0;
                }
                if at[axis] + size[axis] > clip[axis] {
                    let keep = (clip[axis] - at[axis]).max(0.0);
                    uv[axis + 2] *= keep / size.get(axis).copied().filter(|&s| s > 0.0)?;
                    size[axis] = keep;
                }
            }
            (size[0] > 0.0 && size[1] > 0.0).then_some((at, size, uv))
        }
        let values = [f32::NEG_INFINITY, -16.0, -0.0, 0.0, 8.0, 32.0, f32::INFINITY, f32::NAN];
        let uv = [9.0, -3.0, 77.0, -42.0];
        for x in values {
            for w in values {
                for clip_x in values {
                    for (y, h, clip_y) in [(0.0, 16.0, 12.0), (-1.0, 9.0, 5.0), (5.0, 4.0, 2.0), (0.0, 0.0, 9.0)] {
                        let at = [x, y];
                        let size = [w, h];
                        let clip = [clip_x, clip_y];
                        let bits = |at: [f32; 2], size: [f32; 2]| [at.map(f32::to_bits), size.map(f32::to_bits)];
                        let full = clip_tile(at, size, uv, clip);
                        let expected = reference(at, size, uv, clip);
                        let full_bits = |(at, size, uv): ([f32; 2], [f32; 2], [f32; 4])| {
                            (bits(at, size), uv.map(|v| if v.is_nan() { f32::NAN.to_bits() } else { v.to_bits() }))
                        };
                        assert_eq!(full.map(full_bits), expected.map(full_bits), "at={at:?}, size={size:?}, clip={clip:?}");
                        let view = clip_tile_geometry(at, size, clip, |_, _| {}).map(|(at, size)| bits(at, size));
                        assert_eq!(view, expected.map(|(at, size, _)| bits(at, size)), "at={at:?}, size={size:?}, clip={clip:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn clipped_text_keeps_the_glyphs_overlapping_the_box() {
        let glyphs = [('a', 10.0), ('b', 10.0), ('c', 10.0)];
        assert_eq!(clip_text(-5.0, &glyphs, 25.0), ("abc".to_owned(), Some(-5.0)));
        assert_eq!(clip_text(-15.0, &glyphs, 4.0), ("b".to_owned(), Some(-5.0)));
        assert_eq!(clip_text(30.0, &glyphs, 25.0), (String::new(), None));
    }
}
